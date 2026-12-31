//! The reader's Win32 side: one borderless window holding a `WebView2`
//! control, shown where the book icon was clicked.
//!
//! Only one copy runs. A second start (another click on the book icon)
//! hands its `--at` point to the first copy with `WM_COPYDATA` and
//! exits; the first then closes. Closing ends the process, so the
//! browser's memory goes back to Windows. A start while a closing copy
//! is still finishing waits for it to go, then opens.
//!
//! This module (and its children) may use `unsafe`, like Wallflex's
//! own `src/win32`; every block says why it's sound.
#![allow(unsafe_code)]

mod webview;
mod window;

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
    LRESULT, POINT, WPARAM,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
    GetMessageW, MB_ICONINFORMATION, MB_OK, MSG, MessageBoxW, PostMessageW,
    SW_SHOWNORMAL, SendMessageW, TranslateMessage, WM_COPYDATA,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::messages::Request;
use crate::settings;
use crate::view::View;
use window::Reader;

/// The names of a view's window class, which is also how a second copy
/// finds the first, and of the lock held while a copy runs. Debug builds
/// use their own, so a test copy never reaches (or toggles) the
/// installed reader.
fn names(view: View) -> (PCWSTR, PCWSTR) {
    if cfg!(debug_assertions) {
        match view {
            View::Guides => {
                (w!("WallflexReaderDev"), w!("Local\\WallflexReaderDev"))
            }
            View::Settings => (
                w!("WallflexSettingsViewDev"),
                w!("Local\\WallflexSettingsViewDev"),
            ),
        }
    } else {
        match view {
            View::Guides => (w!("WallflexReader"), w!("Local\\WallflexReader")),
            View::Settings => (
                w!("WallflexSettingsView"),
                w!("Local\\WallflexSettingsView"),
            ),
        }
    }
}
/// `WM_COPYDATA` tag for a point to open at (`X,Y` in UTF-8).
const COPY_AT: usize = 0x5752_4154;
/// `WM_COPYDATA` tag for a start without a point (the tray menu): show
/// the settings, never close them.
const COPY_SHOW: usize = 0x5752_5348;
/// `WM_COPYDATA` tag asking the running copy to exit.
const COPY_QUIT: usize = 0x5752_5155;
/// How many times a second copy looks for the first copy's window
/// (which may still be starting), or for a closing copy to finish.
const FIND_TRIES: u32 = 30;
/// The wait between those looks.
const FIND_WAIT: Duration = Duration::from_millis(100);
/// Where to get `WebView2` if it's missing.
const WEBVIEW2_URL: &str =
    "https://developer.microsoft.com/microsoft-edge/webview2/";

/// What the reader needs to start.
pub struct Launch {
    /// Where the book icon was clicked; the pointer if not given.
    pub at: Option<(i32, i32)>,
    /// What to show.
    pub view: View,
    /// The guides folder.
    pub folder: PathBuf,
    /// Where what this view remembers is.
    pub saved: PathBuf,
    /// Where `reader.json` is, which has the look both views share.
    pub look: PathBuf,
    /// Wallflex's settings file.
    pub config: PathBuf,
    /// Where `WebView2` keeps its data.
    pub data: PathBuf,
}

/// Something the page or the browser reports.
pub enum Event {
    /// A request from the page.
    Request(Request),
    /// A link to a guide was followed.
    Open(String),
    /// A web page link was followed: show this address in reader mode.
    OpenWeb(String),
    /// A web page's back link was followed.
    WebBack,
    /// A web page's save link was followed.
    WebSave,
    /// Esc was pressed.
    Escape,
    /// The page's zoom changed (Ctrl and the mouse wheel, or the app).
    Zoomed(f64),
}

thread_local! {
    /// The reader, once its window and browser exist. UI thread only.
    static READER: RefCell<Option<Reader>> = const { RefCell::new(None) };
}

/// Runs the reader until it exits, or hands `launch.at` to the copy
/// that's already running.
///
/// # Errors
///
/// What stopped it starting.
pub fn run(launch: &Launch) -> Result<(), String> {
    // The handle is kept until the process ends, which releases it.
    let Some(_mutex) = claim(launch.view, launch.at)? else {
        return Ok(());
    };
    // SAFETY: once per thread, before any COM use; balanced below.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|e| e.message())?;
    let result = start(launch);
    let apart = result.is_err()
        && launch.view == View::Settings
        && settings::open_apart(&launch.config);
    if let Err(error) = &result
        && !apart
    {
        let text = format!(
            "Wallflex's reader couldn't start: {error}\n\nIt needs \
             Microsoft Edge WebView2, which comes with Windows 11. If it's \
             missing, get it from {WEBVIEW2_URL}"
        );
        // SAFETY: the strings outlive the call.
        let _ = unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(text),
                w!("Wallflex"),
                MB_OK | MB_ICONINFORMATION,
            )
        };
    }
    if result.is_ok() {
        message_loop();
    }
    if let Some(reader) = READER.with(|r| r.borrow_mut().take()) {
        reader.close();
    }
    // SAFETY: balances `CoInitializeEx`, after every COM object is gone.
    unsafe { CoUninitialize() };
    result
}

/// Creates the window and browser and shows them at the launch point.
fn start(launch: &Launch) -> Result<(), String> {
    // SAFETY: plain call; `None` asks for this exe's module.
    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| e.message())?;
    let (class, _) = names(launch.view);
    let mut reader =
        Reader::create(module.into(), class, Some(window_proc), launch)?;
    reader.show(launch.at.unwrap_or_else(pointer));
    READER.with(|r| *r.borrow_mut() = Some(reader));
    Ok(())
}

/// Takes the view's one-copy lock, or hands `at` to the copy holding it
/// (`None`: handed over). A copy that's closing holds the lock a moment
/// after its window has gone; then this waits for it to finish.
fn claim(view: View, at: Option<(i32, i32)>) -> Result<Option<HANDLE>, String> {
    let (_, lock) = names(view);
    let tag = if view == View::Settings && at.is_none() {
        COPY_SHOW
    } else {
        COPY_AT
    };
    let (x, y) = at.unwrap_or_else(pointer);
    let text = format!("{x},{y}");
    for _ in 0..FIND_TRIES {
        // SAFETY: plain values; the name is a static string.
        let mutex = unsafe { CreateMutexW(None, false, lock) };
        // SAFETY: reads the calling thread's last error, set just above.
        let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let mutex = mutex.map_err(|e| e.message())?;
        if !already {
            return Ok(Some(mutex));
        }
        // SAFETY: our own handle, not used again. Holding it would keep
        // the lock alive after the other copy has gone; if it can't be
        // closed, this start just ends up handing over or giving up.
        let _ = unsafe { CloseHandle(mutex) };
        if send_point(view, tag, &text)? {
            return Ok(None);
        }
        std::thread::sleep(FIND_WAIT);
    }
    Err("the running reader didn't answer".to_owned())
}

/// Hands `text` (the point, `X,Y`), tagged `tag`, to the running copy's window. False
/// if there's no window (still starting, or already gone) or the copy
/// is ending and didn't take it.
fn send_point(view: View, tag: usize, text: &str) -> Result<bool, String> {
    let (class, _) = names(view);
    // SAFETY: the class name is a static string.
    let Ok(hwnd) = (unsafe { FindWindowW(class, PCWSTR::null()) }) else {
        return Ok(false);
    };
    let data = COPYDATASTRUCT {
        dwData: tag,
        cbData: u32::try_from(text.len()).map_err(|e| e.to_string())?,
        lpData: text.as_ptr().cast_mut().cast(),
    };
    let address = std::ptr::from_ref(&data).expose_provenance();
    // SAFETY: `data` and the text it points to outlive the call, which
    // returns once the window has read them.
    let taken = unsafe {
        SendMessageW(
            hwnd,
            WM_COPYDATA,
            Some(WPARAM(0)),
            Some(LPARAM(address.cast_signed())),
        )
    };
    Ok(taken.0 != 0)
}

/// Asks the running copies to exit. False if none is running.
pub fn quit() -> bool {
    // Both are asked, so no short circuit.
    View::ALL.map(quit_view).contains(&true)
}

/// Asks the copy showing `view` to exit. False if none is running.
fn quit_view(view: View) -> bool {
    let (class, _) = names(view);
    // SAFETY: the class name is a static string.
    let Ok(hwnd) = (unsafe { FindWindowW(class, PCWSTR::null()) }) else {
        return false;
    };
    let data = COPYDATASTRUCT {
        dwData: COPY_QUIT,
        cbData: 0,
        lpData: std::ptr::null_mut(),
    };
    let address = std::ptr::from_ref(&data).expose_provenance();
    // SAFETY: `data` outlives the call, which returns once the window
    // has handled it.
    unsafe {
        SendMessageW(
            hwnd,
            WM_COPYDATA,
            Some(WPARAM(0)),
            Some(LPARAM(address.cast_signed())),
        );
    }
    true
}

/// Tells the copy showing `view`, if one is running, that the look the
/// views share has changed.
fn tell_look(view: View) {
    let (class, _) = names(view);
    // SAFETY: the class name is a static string; posting plain values to
    // a window that may just have gone only fails, and then nobody needs
    // telling.
    unsafe {
        if let Ok(hwnd) = FindWindowW(class, PCWSTR::null()) {
            let _ =
                PostMessageW(Some(hwnd), window::WM_LOOK, WPARAM(0), LPARAM(0));
        }
    }
}

/// Where the pointer is, in desktop pixels; (0, 0) if unknown.
fn pointer() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: `point` is a valid place for the call to write. On failure
    // it stays (0, 0), which places the window on the main monitor.
    let _ = unsafe { GetCursorPos(&raw mut point) };
    (point.x, point.y)
}

/// Runs `f` on the reader, unless it's missing or already in use (a
/// message sent while it's busy is then dropped).
fn with_reader(f: impl FnOnce(&mut Reader)) {
    READER.with(|reader| {
        if let Ok(mut reader) = reader.try_borrow_mut()
            && let Some(reader) = reader.as_mut()
        {
            f(reader);
        }
    });
}

/// Passes on what the page or browser reported.
fn handle(event: Event) {
    with_reader(|reader| reader.on_event(event));
}

/// Opens a web or mail link in its usual app.
fn open_external(url: &str) {
    shell_open(&HSTRING::from(url));
}

/// Opens a link, file or folder the way Explorer would.
fn shell_open(target: &HSTRING) {
    // SAFETY: the strings outlive the call; the result only says whether
    // it worked, and there's nothing to do if it didn't.
    let _ = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
}

/// Pumps messages until `WM_QUIT`.
fn message_loop() {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid place for each call to use.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        // SAFETY: as above.
        unsafe {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
}

/// The window's message handler.
extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_COPYDATA {
        if copied_tag(lparam) == Some(COPY_SHOW) {
            let mut taken = true;
            with_reader(|reader| taken = reader.raise());
            return LRESULT(isize::from(taken));
        }
        if copied_tag(lparam) == Some(COPY_QUIT) {
            // Saves where the reader was, as any close does.
            with_reader(|reader| reader.quit(false));
            // SAFETY: our own window; WM_DESTROY then ends the loop.
            let _ = unsafe { DestroyWindow(hwnd) };
            return LRESULT(1);
        }
        if copied_point(lparam).is_some() {
            // Taken (1) unless the reader is ending; then the other copy
            // waits for it to go and opens instead.
            let mut taken = true;
            with_reader(|reader| taken = reader.clicked_again());
            return LRESULT(isize::from(taken));
        }
        return LRESULT(1);
    }
    if let Some(result) = window::handle_message(hwnd, msg, wparam, lparam) {
        return result;
    }
    // SAFETY: passes the message on unchanged.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// What the `WM_COPYDATA` in `lparam` is tagged.
fn copied_tag(lparam: LPARAM) -> Option<usize> {
    let data = std::ptr::with_exposed_provenance::<COPYDATASTRUCT>(
        lparam.0.cast_unsigned(),
    );
    // SAFETY: for WM_COPYDATA, lParam points to a COPYDATASTRUCT that's
    // valid while the message is handled.
    unsafe { data.as_ref() }.map(|d| d.dwData)
}

/// The point a second copy sent with `WM_COPYDATA`, if that's what it is.
fn copied_point(lparam: LPARAM) -> Option<(i32, i32)> {
    let data = std::ptr::with_exposed_provenance::<COPYDATASTRUCT>(
        lparam.0.cast_unsigned(),
    );
    // SAFETY: for WM_COPYDATA, lParam points to a COPYDATASTRUCT that's
    // valid while the message is handled.
    let data = unsafe { data.as_ref() }?;
    if data.dwData != COPY_AT || data.lpData.is_null() {
        return None;
    }
    let length = usize::try_from(data.cbData).ok()?;
    // SAFETY: the sender's buffer holds `cbData` bytes, copied into our
    // process by Windows and valid while the message is handled.
    let bytes =
        unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), length) };
    crate::args::parse_point(std::str::from_utf8(bytes).ok()?)
}
