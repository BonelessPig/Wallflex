//! What covers the desktop: which widgets other programs' windows hide,
//! and whether a game fills the screen.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use windows::Win32::Foundation::{
    CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, GA_ROOT, GWL_EXSTYLE,
    GetAncestor, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, PostMessageW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WS_EX_LAYERED, WindowFromPoint,
};
use windows::core::PWSTR;

use super::{class_name, struct_size, to_rect};
use crate::geometry::Rect;
use crate::log;
use crate::pace;

/// Explorer's desktop windows.
const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];
/// Room for a program's path.
const PATH_MAX: usize = 1_024;

/// The window to tell about others, as an address, and the message to
/// post to it. 0: nobody's watching.
static NOTIFY: (AtomicUsize, AtomicU32) =
    (AtomicUsize::new(0), AtomicU32::new(0));
/// A message is already on its way.
static PENDING: AtomicBool = AtomicBool::new(false);

/// Whether another program's window hides all of `area` (desktop
/// pixels): the one on top at its middle. A see-through one, such as an
/// overlay, doesn't count.
pub fn is_covered(area: Rect) -> bool {
    let middle = area.center();
    let point = POINT {
        x: middle.x,
        y: middle.y,
    };
    // SAFETY: a plain query about what's on screen at a point.
    let window = unsafe { WindowFromPoint(point) };
    app_window(window)
        .is_some_and(|(root, rect)| rect.covers(area) && !is_layered(root))
}

/// Whether the window in front fills a monitor and is a game's.
pub fn is_game_in_front() -> bool {
    // SAFETY: a plain query about the window in front.
    let front = unsafe { GetForegroundWindow() };
    let Some((window, rect)) = app_window(front) else {
        return false;
    };
    fills_monitor(window, rect) && pace::is_game(program(window).as_deref())
}

/// Whether `window`, at `rect`, covers all of the monitor it's on.
fn fills_monitor(window: HWND, rect: Rect) -> bool {
    let mut info = MONITORINFO {
        cbSize: struct_size::<MONITORINFO>(),
        ..Default::default()
    };
    // SAFETY: plain queries about a window's monitor; `info` is the size
    // it says.
    let known = unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &raw mut info)
    };
    known.as_bool() && rect.covers(to_rect(info.rcMonitor))
}

/// The app window that `window` belongs to and its rectangle (desktop
/// pixels), unless it's the desktop itself (or there isn't one).
fn app_window(window: HWND) -> Option<(HWND, Rect)> {
    if window.is_invalid() {
        return None;
    }
    // SAFETY: a plain query about a window handle.
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if root.is_invalid() || DESKTOP_CLASSES.contains(&class_name(root).as_str())
    {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: a window handle and a place to write.
    unsafe { GetWindowRect(root, &raw mut rect) }.ok()?;
    Some((root, to_rect(rect)))
}

/// Whether what's behind `window` may show through it.
fn is_layered(window: HWND) -> bool {
    // SAFETY: a plain query about a window handle; 0 if it's gone.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    let layered = isize::try_from(WS_EX_LAYERED.0).unwrap_or(0);
    style & layered != 0
}

/// The file name of the program `window` belongs to, if it says.
fn program(window: HWND) -> Option<String> {
    let mut id = 0_u32;
    // SAFETY: a window handle and a place to write.
    if unsafe { GetWindowThreadProcessId(window, Some(&raw mut id)) } == 0 {
        return None;
    }
    let mut path = [0_u16; PATH_MAX];
    let mut length = u32::try_from(path.len()).ok()?;
    // SAFETY: `path` has room for `length` characters, and the handle,
    // which only allows asking this, is closed after.
    let found = unsafe {
        let process =
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let found = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        );
        let _ = CloseHandle(process);
        found
    };
    found.ok()?;
    let path =
        String::from_utf16_lossy(path.get(..usize::try_from(length).ok()?)?);
    let name = Path::new(&path).file_name()?;
    Some(name.to_string_lossy().into_owned())
}

/// Tells when windows come to the front, are moved or are minimised, so
/// widgets that show again are drawn at once. Stops on drop.
pub struct Watch(HWINEVENTHOOK);

impl Watch {
    /// Posts `message` to `notify` for each (until [`seen`], only one).
    /// Call on a thread that pumps messages, which is where Windows calls
    /// back.
    pub fn start(notify: HWND, message: u32) -> Option<Self> {
        NOTIFY.1.store(message, Ordering::Release);
        NOTIFY
            .0
            .store(notify.0.expose_provenance(), Ordering::Release);
        // SAFETY: a plain function, called on this thread, for every
        // process but this one.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            // The check once a second still notices.
            log!("can't watch for windows");
            return None;
        }
        Some(Self(hook))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        NOTIFY.0.store(0, Ordering::Release);
        // SAFETY: the hook made in `start`, on the same thread.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

/// The message arrived; the next event posts another.
pub fn seen() {
    PENDING.store(false, Ordering::Release);
}

/// Windows calls this for each event.
unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let notify = NOTIFY.0.load(Ordering::Acquire);
    if notify == 0 || PENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    let hwnd = HWND(std::ptr::with_exposed_provenance_mut(notify));
    let message = NOTIFY.1.load(Ordering::Acquire);
    // SAFETY: plain values. If it fails, the check once a second will do.
    if unsafe { PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)) }
        .is_err()
    {
        seen();
    }
}
