//! An ordinary window on a website, for signing in (the player on the
//! desktop is behind the icons, so nothing can be typed there) or for
//! finding a page to make a channel of. It shares the player's browser
//! profile, so what's signed in here is signed in there.

use std::cell::RefCell;
use std::path::Path;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller,
};
use webview2_com::{SourceChangedEventHandler, take_pwstr};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, DEFAULT_GUI_FONT, GetStockObject, HBRUSH,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    ES_AUTOHSCROLL, ES_READONLY, GetClientRect, HMENU, IDC_ARROW, LoadCursorW,
    MoveWindow, PostQuitMessage, RegisterClassExW, SW_SHOWNORMAL, SendMessageW,
    SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_SETFONT, WM_SIZE, WNDCLASSEXW, WS_CHILD,
    WS_CLIPCHILDREN, WS_EX_CLIENTEDGE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{HSTRING, PWSTR, w};

use super::webview::{controller, describe, environment};

/// The window's size at 96 DPI.
const SIZE: (i32, i32) = (1280, 860);
/// Heights of the bar at the top, and the gap round what's in it, at
/// 96 DPI.
const BAR: (i32, i32) = (34, 5);
/// The copy button's width at 96 DPI.
const BUTTON_WIDTH: i32 = 150;
/// The DPI sizes are given at.
const BASE_DPI: i32 = 96;
/// The copy button's id.
const COPY: usize = 1;
/// The clipboard format for UTF-16 text (`CF_UNICODETEXT`).
const UNICODE_TEXT: u32 = 13;

/// The window's parts. UI thread only.
struct Browser {
    /// The page's address. The window has no other sign of whose page
    /// a password is being typed into.
    address: HWND,
    /// The button that copies it.
    copy: HWND,
    /// Sizes and closes the browser.
    controller: ICoreWebView2Controller,
    /// The browser.
    webview: ICoreWebView2,
}

thread_local! {
    /// The browser, once it exists.
    static BROWSER: RefCell<Option<Browser>> = const { RefCell::new(None) };
}

/// Opens `url` in a window and runs until it's closed.
///
/// # Errors
///
/// What stopped it opening.
pub fn run(url: &str, data: &Path) -> Result<(), String> {
    // SAFETY: once per thread, before any COM use; balanced below.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|e| e.message())?;
    let result = open(url, data);
    if result.is_ok() {
        super::message_loop();
    }
    if let Some(browser) = BROWSER.with(|b| b.borrow_mut().take()) {
        // SAFETY: COM call on a live interface; it's ending anyway.
        let _ = unsafe { browser.controller.Close() };
    }
    // SAFETY: balances `CoInitializeEx`, after every COM object is gone.
    unsafe { CoUninitialize() };
    result
}

/// Makes the window and its browser, and shows `url`.
fn open(url: &str, data: &Path) -> Result<(), String> {
    let hwnd = create_window().map_err(|e| e.message())?;
    let (address, copy) = create_bar(hwnd).map_err(|e| e.message())?;
    let environment = environment(data)?;
    let controller = controller(&environment, hwnd)?;
    let start = || {
        let mut token = 0_i64;
        // SAFETY: COM calls on live interfaces, on the thread that made
        // them; the string outlives its call and `token` is a valid
        // place to write.
        unsafe {
            let webview = controller.CoreWebView2()?;
            webview.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(|_, _| {
                    show_address();
                    Ok(())
                })),
                &raw mut token,
            )?;
            webview.Navigate(&HSTRING::from(url))?;
            Ok(webview)
        }
    };
    let webview = start().map_err(|e| describe(&e))?;
    BROWSER.with(|browser| {
        *browser.borrow_mut() = Some(Browser {
            address,
            copy,
            controller,
            webview,
        });
    });
    arrange(hwnd);
    show_address();
    Ok(())
}

/// Creates the window.
fn create_window() -> windows::core::Result<HWND> {
    let name = w!("WallflexPlayerWindow");
    // SAFETY: plain calls with constant names and a class that's fully
    // initialised; the DPI is only read once the window exists.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(u32::MAX),
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(std::ptr::with_exposed_provenance_mut(
                usize::try_from(COLOR_BTNFACE.0.saturating_add(1)).unwrap_or(0),
            )),
            lpszClassName: name,
            ..Default::default()
        };
        if RegisterClassExW(&raw const class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            name,
            w!("Wallflex: sign in or find a channel"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            SIZE.0,
            SIZE.1,
            None,
            None,
            Some(instance),
            None,
        )?;
        // It was already visible or not; either way it is now.
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        Ok(hwnd)
    }
}

/// Creates the address box and copy button in `parent`; [`arrange`]
/// places them.
fn create_bar(parent: HWND) -> windows::core::Result<(HWND, HWND)> {
    let style = |extra: i32| {
        WINDOW_STYLE(u32::try_from(extra).unwrap_or(0)) | WS_CHILD | WS_VISIBLE
    };
    // SAFETY: built-in window classes, constant text and our own window
    // as the parent; the stock font is never deleted.
    unsafe {
        let make = |extra, class, text, style, id: usize| {
            CreateWindowExW(
                extra,
                class,
                text,
                style,
                0,
                0,
                0,
                0,
                Some(parent),
                Some(HMENU(std::ptr::with_exposed_provenance_mut(id))),
                None,
                None,
            )
        };
        let address = make(
            WS_EX_CLIENTEDGE,
            w!("EDIT"),
            w!(""),
            style(ES_READONLY | ES_AUTOHSCROLL),
            0,
        )?;
        let copy = make(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Copy this page's link"),
            style(0),
            COPY,
        )?;
        let font = GetStockObject(DEFAULT_GUI_FONT);
        for control in [address, copy] {
            SendMessageW(
                control,
                WM_SETFONT,
                Some(WPARAM(font.0.expose_provenance())),
                Some(LPARAM(1)),
            );
        }
        Ok((address, copy))
    }
}

/// Fits the bar and the browser to the window.
fn arrange(hwnd: HWND) {
    let mut area = RECT::default();
    // SAFETY: `area` is a valid place to write; plain query.
    let dpi = unsafe {
        if GetClientRect(hwnd, &raw mut area).is_err() {
            return;
        }
        i32::try_from(GetDpiForWindow(hwnd)).unwrap_or(BASE_DPI)
    };
    let px = |size: i32| size.saturating_mul(dpi) / BASE_DPI;
    let (bar, gap) = (px(BAR.0), px(BAR.1));
    let button = px(BUTTON_WIDTH);
    let height = bar.saturating_sub(gap.saturating_mul(2));
    let left = area.right.saturating_sub(button).saturating_sub(gap);
    let width = left.saturating_sub(gap.saturating_mul(2)).max(0);
    with_browser(|browser| {
        // SAFETY: our own windows and a live interface. A failure only
        // leaves something the wrong size until the next resize.
        unsafe {
            let _ = MoveWindow(browser.address, gap, gap, width, height, true);
            let _ = MoveWindow(browser.copy, left, gap, button, height, true);
            let _ = browser.controller.SetBounds(RECT { top: bar, ..area });
        }
    });
}

/// Runs `f` on the browser, if it's there.
fn with_browser(f: impl FnOnce(&Browser)) {
    BROWSER.with(|browser| {
        if let Ok(browser) = browser.try_borrow()
            && let Some(browser) = browser.as_ref()
        {
            f(browser);
        }
    });
}

/// The page's address.
fn address_of(browser: &Browser) -> String {
    let mut uri = PWSTR::null();
    // SAFETY: COM call on a live interface; `uri` is a valid place to
    // write, and its string is ours to free, which `take_pwstr` does.
    if unsafe { browser.webview.Source(&raw mut uri) }.is_err() {
        return String::new();
    }
    take_pwstr(uri)
}

/// Shows the page's address in the bar.
fn show_address() {
    with_browser(|browser| {
        let text = HSTRING::from(address_of(browser));
        // SAFETY: our own window; the string outlives the call.
        let _ = unsafe { SetWindowTextW(browser.address, &text) };
    });
}

/// Puts `text` on the clipboard, for the window `owner`.
fn copy_text(owner: HWND, text: &str) -> windows::core::Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the memory is as big as `units`, which is copied into it
    // while it's locked. The clipboard owns it once `SetClipboardData`
    // succeeds; if that fails, a few bytes are lost.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(&*units))?;
        let start = GlobalLock(memory).cast::<u16>();
        if start.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        start.copy_from_nonoverlapping(units.as_ptr(), units.len());
        // Its "error" only says the lock count is 0.
        let _ = GlobalUnlock(memory);
        OpenClipboard(Some(owner))?;
        let copied = EmptyClipboard().and_then(|()| {
            SetClipboardData(UNICODE_TEXT, Some(HANDLE(memory.0)))
        });
        // Opened above; failing would mean it's already closed.
        let _ = CloseClipboard();
        copied.map(|_| ())
    }
}

/// The window's message handler.
extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SIZE => arrange(hwnd),
        // A button's notification: its id, with 0 (`BN_CLICKED`) above.
        WM_COMMAND if wparam.0 == COPY => {
            let mut address = String::new();
            with_browser(|browser| address = address_of(browser));
            // Another program may hold the clipboard; click again then.
            let _ = copy_text(hwnd, &address);
        }
        WM_CLOSE => {
            // SAFETY: our own window; WM_DESTROY then ends the loop.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        // SAFETY: plain value; ends the message loop.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: passes the message on unchanged.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}
