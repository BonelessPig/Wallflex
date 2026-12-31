//! The reader's window: borderless, with rounded corners and the system
//! shadow, and no taskbar button. Floating, it sits in the corner of the
//! work area nearest the book icon and closes when it loses focus.
//! Pinned, it's an app bar docked full height to the nearer side, so
//! maximised windows leave room for it, and it stays until closed.
//! Either way it can be resized: the panel from any side or corner, the
//! pane from its inner side, by a thin strip left around the browser.
//! The panel can also be moved by dragging the page's menu dot, and then
//! stays where it was put.
//!
//! Closing ends the reader, so the browser's memory goes back to
//! Windows; `reader.json` keeps where it was, and the next start opens
//! there again.

use std::cell::Cell;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_COLOR;
use windows::Win32::Foundation::{
    COLORREF, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DC_BRUSH, DeleteObject,
    FillRect, GetMonitorInfoW, GetStockObject, HBRUSH, HDC, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, RGN_DIFF,
    SetDCBrushColor, SetWindowRgn,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::Shell::{
    ABE_LEFT, ABE_RIGHT, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    ABN_FULLSCREENAPP, ABN_POSCHANGED, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DestroyWindow, GA_ROOT, GetAncestor,
    GetClientRect, GetForegroundWindow, GetWindowRect,
    GetWindowThreadProcessId, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION,
    HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_BOTTOM,
    HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, IDC_ARROW, LoadCursorW, MINMAXINFO,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SW_HIDE, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow, SetTimer, SetWindowPos,
    ShowWindow, WA_INACTIVE, WINDOW_EX_STYLE, WM_ACTIVATE, WM_APP, WM_CLOSE,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE,
    WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCCALCSIZE,
    WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_SIZE, WM_TIMER, WNDCLASSW, WNDPROC,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_THICKFRAME, WindowFromPoint,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use super::webview::{Page, Site, WebView};
use super::{Event, Launch, with_reader};
use crate::claude::{self, Hole, Section};
use crate::convert;
use crate::messages::{self, Request};
use crate::place::{
    self, Edge, Grab, MARGIN, MIN_SIZE, PANE_WIDTH, RESIZE_BORDER, Rect,
    Resizable, SNAP_REACH, Scale, Vertical,
};
use crate::saved::Saved;
use crate::settings::SettingsApp;
use crate::view::View;
use crate::web;

/// The smallest and largest zoom remembered, on top of the usual size.
const MIN_ZOOM: f64 = 0.25;
/// See [`MIN_ZOOM`].
const MAX_ZOOM: f64 = 5.0;
/// Zoom changes smaller than this aren't worth saving.
const ZOOM_STEP: f64 = 0.001;
/// Ends the reader a moment after it closed on losing the focus.
const EXIT_TIMER: usize = 1;
/// How long that moment is, in milliseconds. A click on the book icon
/// takes the focus first, and then starts a second copy that hands its
/// point here: this copy must still be here to take it, or the second
/// would open the reader again at once.
const CLOSE_GRACE_MS: u32 = 800;
/// The app bar's notifications.
const WM_APPBAR: u32 = WM_APP + 1;
/// Posted when the window loses the focus.
const WM_DEACTIVATED: u32 = WM_APP + 2;
/// Posted when the window gets the focus.
const WM_ACTIVATED: u32 = WM_APP + 3;
/// Posted when a conversion has finished on its thread.
const WM_CONVERTED: u32 = WM_APP + 4;
/// Posted when the Claude view's control has been made.
pub(super) const WM_SITE_READY: u32 = WM_APP + 5;
/// Posted to end the reader once it has closed (not done inside a
/// browser event, which mustn't destroy the browser's window).
const WM_FINISH: u32 = WM_APP + 6;
/// Posted by the other view's copy when the look they share changed.
pub(super) const WM_LOOK: u32 = WM_APP + 7;
/// The low 16 bits of a message parameter.
const LOW_WORD: usize = 0xFFFF;
/// Bits in a word: where a message parameter's high word starts.
const WORD_BITS: u32 = 16;
/// DPI at 100% scaling.
const BASE_DPI: u32 = 96;
/// `DWMWA_COLOR_NONE`: no window border.
const NO_BORDER: COLORREF = COLORREF(0xFFFF_FFFE);
/// Where Windows keeps the app colour mode.
const THEME_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

/// `TaskbarCreated`, sent when Explorer restarts (app bars are lost).
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
/// Whether a conversion is running (only one at a time).
static CONVERTING: AtomicBool = AtomicBool::new(false);
/// Whether a web page is being fetched (only one at a time).
static FETCHING: AtomicBool = AtomicBool::new(false);
/// Answers from finished conversions and downloads, for the UI thread to pass on to
/// the page (the browser may only be used from that thread).
static ANSWERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// How the window may be resized, in pixels: kept apart from the
/// [`Reader`], since Windows asks while it's busy placing the window.
#[derive(Clone, Copy)]
struct Sizing {
    /// The sides that can be dragged.
    sides: Resizable,
    /// The width of the strip along them.
    border: i32,
    /// The smallest size (0: Windows' own).
    min: (i32, i32),
    /// The largest width (0: no limit).
    max_width: i32,
}

thread_local! {
    /// The window's [`Sizing`], updated whenever it's placed.
    static SIZING: Cell<Sizing> = const {
        Cell::new(Sizing {
            sides: Resizable::Not,
            border: 0,
            min: (0, 0),
            max_width: 0,
        })
    };
    /// The colour behind the browser (the reading style's background),
    /// showing in the resize strips.
    static BACKGROUND: Cell<COLORREF> = const { Cell::new(COLORREF(0)) };
}

/// How the reader is closing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Closing {
    /// It lost the focus, and waits a moment for the click that took it
    /// (see [`CLOSE_GRACE_MS`]).
    Lingering,
    /// It's ending as soon as it can.
    Ending,
}

/// How far the page has got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PageState {
    /// It hasn't said anything yet.
    Loading,
    /// It has said it's ready, so it can be asked things.
    Ready,
}

/// A monitor, as far as placing the window cares.
#[derive(Clone, Copy)]
struct Screen {
    /// The whole monitor.
    monitor: Rect,
    /// The part the taskbar (and app bars) leave free.
    work: Rect,
    /// Its scaling, in DPI.
    dpi: u32,
}

/// The window, its browser and what the reader remembers.
pub struct Reader {
    /// The window.
    hwnd: HWND,
    /// The browser filling it.
    view: WebView,
    /// What it shows.
    kind: View,
    /// The settings app behind the settings page, which ends with this.
    _app: Option<SettingsApp>,
    /// Whether the page is there to talk to.
    page: PageState,
    /// Where `reader.json` is, which has the look both views share.
    look_path: PathBuf,
    /// The guides folder.
    folder: PathBuf,
    /// Where what this view remembers is.
    saved_path: PathBuf,
    /// What's remembered.
    saved: Saved,
    /// Where the book icon was last clicked.
    at: (i32, i32),
    /// Whether the window is showing.
    shown: bool,
    /// Whether it's registered as an app bar.
    appbar: bool,
    /// How it's closing, once it is.
    closing: Option<Closing>,
    /// The page's zoom for this monitor, before the user's own.
    base_zoom: f64,
    /// How much bigger than given the window is on its monitor.
    scale: Scale,
    /// Where it was last placed.
    placed: Rect,
    /// Whether the user is resizing it.
    sizing: bool,
    /// The Claude view, while the page is on Claude.
    site: Option<Site>,
    /// Where the page wants it (left, top, right, bottom) and whether
    /// it wants it showing.
    site_spot: ([i32; 4], bool),
    /// Where the page's menu and panels are over it (see
    /// [`claude::Hole`]), measured from the page's corner.
    site_holes: Vec<Hole>,
    /// The child window the Claude view sits in, kept on top of the
    /// page's own browser (two browsers side by side in one window
    /// don't keep their order, and the page's covered Claude's).
    site_host: Option<HWND>,
    /// The script giving claude.ai the reading style, once the page has
    /// sent one.
    site_look: Option<String>,
    /// While the view is being made: the section to show once it is.
    site_wait: Option<Section>,
}

impl Reader {
    /// Creates the (hidden) window and its browser.
    ///
    /// # Errors
    ///
    /// Why the window or the browser couldn't be made.
    pub fn create(
        instance: HINSTANCE,
        class: PCWSTR,
        window_proc: WNDPROC,
        launch: &Launch,
    ) -> Result<Self, String> {
        let mut saved = Saved::load(&launch.saved);
        let app = match launch.view {
            View::Guides => None,
            View::Settings => {
                saved.wear(&Saved::load(&launch.look));
                Some(SettingsApp::start(&launch.config)?)
            }
        };
        let page = match &app {
            None => Page::Guides(&launch.folder),
            Some(app) => Page::Settings {
                url: app.page(&saved.style.theme, saved.corner.name()),
                origin: app.origin(),
            },
        };
        let ([r, g, b], dark) = saved.style.background(!light_theme());
        set_background([r, g, b]);
        let hwnd = create_window(instance, class, window_proc, launch.view)?;
        style_window(hwnd, dark);
        let background = COREWEBVIEW2_COLOR {
            A: 255,
            R: r,
            G: g,
            B: b,
        };
        let view = WebView::create(hwnd, &launch.data, &page, background)?;
        Ok(Self {
            hwnd,
            view,
            kind: launch.view,
            _app: app,
            page: PageState::Loading,
            look_path: launch.look.clone(),
            folder: launch.folder.clone(),
            saved_path: launch.saved.clone(),
            saved,
            at: (0, 0),
            shown: false,
            appbar: false,
            closing: None,
            base_zoom: 1.0,
            scale: Scale::new(BASE_DPI, 0),
            placed: Rect::default(),
            sizing: false,
            site: None,
            site_spot: ([0; 4], false),
            site_holes: Vec::new(),
            site_wait: None,
            site_host: None,
            site_look: None,
        })
    }

    /// Closes the browser, before the reader exits.
    pub fn close(self) {
        if let Some(site) = &self.site {
            site.close();
        }
        self.view.close();
    }

    /// Shows the window next to `at` and brings it to the front.
    pub fn show(&mut self, at: (i32, i32)) {
        self.at = at;
        self.place();
        self.view.set_visible(true);
        self.place_site();
        self.shown = true;
        bring_to_front(self.hwnd);
        self.send_list();
    }

    /// Closes the reader (`deactivated`: because it lost the focus):
    /// hides it at once, saves where it was, and ends it once the window
    /// can go (a moment later if it lost the focus; see
    /// [`CLOSE_GRACE_MS`]). Once shown, the reader is only hidden by
    /// closing, so a reader that isn't showing is already closing.
    pub fn quit(&mut self, deactivated: bool) {
        if !self.shown {
            return;
        }
        self.shown = false;
        self.remove_appbar();
        // SAFETY: plain values; the result only says if it was visible.
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        self.view.set_visible(false);
        if let Some(site) = &self.site {
            site.set_visible(false);
        }
        self.note_claude();
        self.remember();
        // SAFETY: plain values on our own window.
        let waiting = deactivated
            && unsafe {
                SetTimer(Some(self.hwnd), EXIT_TIMER, CLOSE_GRACE_MS, None)
            } != 0;
        self.closing = Some(if waiting {
            Closing::Lingering
        } else {
            Closing::Ending
        });
        if !waiting {
            // SAFETY: posting to our own window; plain values. If it
            // can't be posted the reader stays, hidden, until Wallflex
            // asks it to quit.
            let _ = unsafe {
                PostMessageW(Some(self.hwnd), WM_FINISH, WPARAM(0), LPARAM(0))
            };
        }
    }

    /// The book icon was clicked again: closes the reader. While it
    /// lingers, this is the click that closed it, and it stays closed.
    /// False if the click is for a new copy, since this one is ending.
    pub fn clicked_again(&mut self) -> bool {
        if self.closing == Some(Closing::Ending) {
            return false;
        }
        if self.kind == View::Settings && covered(self.hwnd) {
            // They stay open behind other windows; a click finds them.
            return self.raise();
        }
        self.ask_close();
        true
    }

    /// Brings the window to the front. False if it's ending.
    pub fn raise(&mut self) -> bool {
        if self.shown {
            bring_to_front(self.hwnd);
        }
        self.shown
    }

    /// Closes the reader, letting a settings page with unsaved changes
    /// ask about them first (it then asks to close itself).
    fn ask_close(&mut self) {
        if self.kind == View::Settings && self.page == PageState::Ready {
            bring_to_front(self.hwnd);
            self.view.post(&messages::closing());
        } else {
            self.quit(false);
        }
    }

    /// Shows the look now in [`Saved::style`] around the page.
    fn wear_look(&self) {
        let (rgb, dark) = self.saved.style.background(!light_theme());
        style_window(self.hwnd, dark);
        set_background(rgb);
        // SAFETY: our own window; plain values. If it fails the strips
        // keep the old colour until the next repaint.
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, true) };
    }

    /// Saves the look where both views find it, and tells the other.
    fn share_look(&self) {
        self.remember();
        if self.kind == View::Settings {
            let mut guides = Saved::load(&self.look_path);
            guides.wear(&self.saved);
            // Harmless to lose, as in `remember`.
            let _ = guides.save(&self.look_path);
        }
        super::tell_look(self.kind.other());
    }

    /// The other view changed the look: takes it over.
    fn adopt_look(&mut self) {
        self.saved.wear(&Saved::load(&self.look_path));
        self.wear_look();
        if self.page == PageState::Ready {
            self.send_list();
        }
    }

    /// Notes where Claude is, to open there next time: its address while
    /// its view is open, nothing once the page has left Claude (kept as
    /// it was while the view is still being made).
    fn note_claude(&mut self) {
        if let Some(site) = &self.site {
            self.saved.claude =
                site.source().filter(|url| claude::is_claude_host(url));
        } else if self.site_wait.is_none() {
            self.saved.claude = None;
        }
    }

    /// The floating panel's size, as on a 1080p monitor.
    fn panel_size(&self) -> (i32, i32) {
        self.saved.panel.unwrap_or_else(|| self.kind.panel_size())
    }

    /// Moves the window where it belongs: floating in the corner nearest
    /// the last click, or docked if pinned.
    fn place(&mut self) {
        let Some(screen) = screen_at(self.at) else {
            return;
        };
        let scale = Scale::new(screen.dpi, screen.monitor.height());
        self.scale = scale;
        self.base_zoom = scale.zoom(screen.dpi);
        self.view.set_zoom(self.base_zoom * self.saved.zoom);
        if let Some(site) = &self.site {
            site.set_zoom(self.base_zoom * self.saved.zoom);
        }
        let (rect, order) = if self.saved.pinned {
            let at = self.at;
            let edge = *self
                .saved
                .side
                .get_or_insert_with(|| place::edge_for(screen.monitor, at));
            let width = scale.apply(self.saved.pane.unwrap_or(PANE_WIDTH));
            SIZING.set(Sizing {
                sides: Resizable::inner(edge),
                border: scale.apply(RESIZE_BORDER),
                min: (scale.apply(MIN_SIZE.0), 0),
                max_width: screen.monitor.width() / 2,
            });
            (self.dock(screen, edge, width), HWND_TOPMOST)
        } else {
            let had_appbar = self.appbar;
            self.remove_appbar();
            // Without the app bar the work area is wider again.
            let screen = if had_appbar {
                screen_at(self.at).unwrap_or(screen)
            } else {
                screen
            };
            let (width, height) = self.panel_size();
            let size = (scale.apply(width), scale.apply(height));
            let margin = scale.apply(MARGIN);
            // Where it was dragged to, if that's on the clicked monitor.
            let spot = self.saved.spot.filter(|&spot| {
                screen_at(spot).is_some_and(|s| s.monitor == screen.monitor)
            });
            SIZING.set(Sizing {
                sides: Resizable::All,
                border: scale.apply(RESIZE_BORDER),
                min: (scale.apply(MIN_SIZE.0), scale.apply(MIN_SIZE.1)),
                max_width: 0,
            });
            let rect = match spot {
                Some(spot) => place::at_spot(screen.work, spot, size),
                None => place::floating(screen.work, self.at, size, margin),
            };
            (rect, HWND_NOTOPMOST)
        };
        // SAFETY: plain values on our own window. If it fails, the window
        // stays where it was.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(order),
                rect.left,
                rect.top,
                rect.width(),
                rect.height(),
                SWP_SHOWWINDOW,
            )
        };
        self.placed = window_rect(self.hwnd).unwrap_or(rect);
        self.fit();
    }

    /// The user finished moving or resizing the window: remembers its
    /// size (as on a 1080p monitor) and, for a panel that was moved (or
    /// resized after being moved), where it is. Then places it again, so
    /// a panel that wasn't moved goes back into its corner, a moved one
    /// is pulled back inside the work area, and the pane's app bar takes
    /// the new width.
    fn resized(&mut self) {
        self.sizing = false;
        let Some(now) = window_rect(self.hwnd) else {
            return;
        };
        if !self.shown || now == self.placed {
            return;
        }
        let width = self.scale.unapply(now.width());
        if self.saved.pinned {
            if now.width() == self.placed.width() {
                return;
            }
            self.saved.pane = Some(width);
        } else {
            let same_size = now.width() == self.placed.width()
                && now.height() == self.placed.height();
            if same_size && self.snap_to_side(now) {
                return;
            }
            if same_size || self.saved.spot.is_some() {
                self.saved.spot = Some((now.left, now.top));
                // It may have gone to another monitor: place it there.
                self.at = now.middle();
            }
            if !same_size {
                let height = self.scale.unapply(now.height());
                self.saved.panel = Some((width, height));
            }
        }
        self.remember();
        self.place();
    }

    /// A floating window was moved to `now`: if it was pushed against a
    /// side of its monitor, pins it to that side. Whether it did.
    fn snap_to_side(&mut self, now: Rect) -> bool {
        let Some(screen) = screen_at(now.middle()) else {
            return false;
        };
        let scale = Scale::new(screen.dpi, screen.monitor.height());
        let Some(edge) =
            place::snap_edge(screen.monitor, now, scale.apply(SNAP_REACH))
        else {
            return false;
        };
        self.saved.pinned = true;
        self.saved.side = Some(edge);
        self.at = now.middle();
        self.remember();
        self.place();
        bring_to_front(self.hwnd);
        self.view
            .post(&messages::pinned(self.saved.pinned, self.saved.side));
        true
    }

    /// Registers the window as an app bar against `edge` of `screen`,
    /// `width` wide, and returns where the window goes. Without an app
    /// bar it still docks, but windows may cover it.
    fn dock(&mut self, screen: Screen, edge: Edge, width: i32) -> Rect {
        let mut data = self.appbar_data();
        if !self.appbar {
            // SAFETY: `data` is a valid APPBARDATA for our window.
            self.appbar =
                unsafe { SHAppBarMessage(ABM_NEW, &raw mut data) } != 0;
        }
        let pane = place::docked(screen.monitor, edge, width);
        let height = Rect {
            top: screen.work.top,
            bottom: screen.work.bottom,
            ..pane
        };
        if !self.appbar {
            return height;
        }
        let width = pane.width();
        data.uEdge = match edge {
            Edge::Left => ABE_LEFT,
            Edge::Right => ABE_RIGHT,
        };
        data.rc = to_win32(pane);
        // SAFETY: as above. Windows moves `rc` out of other app bars'
        // way; the pane then keeps its width from the outer edge.
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &raw mut data);
            match edge {
                Edge::Left => {
                    data.rc.right = data.rc.left.saturating_add(width);
                }
                Edge::Right => {
                    data.rc.left = data.rc.right.saturating_sub(width);
                }
            }
            SHAppBarMessage(ABM_SETPOS, &raw mut data);
        }
        Rect {
            left: data.rc.left,
            right: data.rc.right,
            ..height
        }
    }

    /// Stops being an app bar, giving the space back.
    fn remove_appbar(&mut self) {
        if self.appbar {
            let mut data = self.appbar_data();
            // SAFETY: `data` is a valid APPBARDATA for our window.
            unsafe { SHAppBarMessage(ABM_REMOVE, &raw mut data) };
            self.appbar = false;
        }
    }

    /// The app bar details every call starts from.
    fn appbar_data(&self) -> APPBARDATA {
        APPBARDATA {
            cbSize: struct_size::<APPBARDATA>(),
            hWnd: self.hwnd,
            uCallbackMessage: WM_APPBAR,
            ..APPBARDATA::default()
        }
    }

    /// Handles an app bar notification.
    fn on_appbar(&mut self, wparam: WPARAM, lparam: LPARAM) {
        let code = u32::try_from(wparam.0).unwrap_or_default();
        if code == ABN_POSCHANGED
            && self.shown
            && self.saved.pinned
            && !self.sizing
        {
            self.place();
        } else if code == ABN_FULLSCREENAPP {
            // Step behind a full-screen app, and back in front after.
            let order = if lparam.0 == 0 {
                HWND_TOPMOST
            } else {
                HWND_BOTTOM
            };
            // SAFETY: plain values on our own window.
            let _ = unsafe {
                SetWindowPos(
                    self.hwnd,
                    Some(order),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
        }
    }

    /// Fits the browser to the window, less the resize strips.
    fn fit(&self) {
        let mut rect = RECT::default();
        // SAFETY: `rect` is a valid place for the call to write.
        if unsafe { GetClientRect(self.hwnd, &raw mut rect) }.is_ok() {
            let sizing = SIZING.get();
            let inner =
                place::inset(from_win32(rect), sizing.sides, sizing.border);
            self.view.fit(to_win32(inner));
        }
        self.place_site();
    }

    /// Puts the Claude view where the page asked, which is measured
    /// from the browser's corner, and shows it if the page wants it and
    /// the window is showing.
    fn place_site(&self) {
        let (Some(site), Some(host)) = (&self.site, self.site_host) else {
            return;
        };
        let mut client = RECT::default();
        // SAFETY: `client` is a valid place for the call to write.
        if unsafe { GetClientRect(self.hwnd, &raw mut client) }.is_err() {
            return;
        }
        let sizing = SIZING.get();
        let inner =
            place::inset(from_win32(client), sizing.sides, sizing.border);
        let ([left, top, right, bottom], wanted) = self.site_spot;
        let width = right.saturating_sub(left).max(0);
        let height = bottom.saturating_sub(top).max(0);
        let visible = self.shown && wanted;
        let show = if visible {
            SWP_SHOWWINDOW
        } else {
            SWP_HIDEWINDOW
        };
        // SAFETY: our own child window; plain values. If it fails the
        // view stays where it was until the next placing.
        let _ = unsafe {
            SetWindowPos(
                host,
                Some(HWND_TOP),
                inner.left.saturating_add(left),
                inner.top.saturating_add(top),
                width,
                height,
                SWP_NOACTIVATE | show,
            )
        };
        cut_holes(
            host,
            [width, height],
            &claude::local_holes(self.site_spot.0, &self.site_holes),
        );
        site.fit(RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        });
        site.set_visible(visible);
    }

    /// Opens a part of claude.ai, starting the view if needed. The
    /// browser makes it in its own time (it can't be waited for inside a
    /// page request), and [`Self::finish_site`] shows the part then.
    fn open_claude(&mut self, section: Section) {
        if let Some(site) = &self.site {
            site.navigate(section.url(self.saved.claude.as_deref()));
        } else if self.site_wait.is_some() {
            self.site_wait = Some(section);
        } else {
            let host = match self.site_host {
                Some(host) => host,
                None => match create_host(self.hwnd) {
                    Ok(host) => {
                        self.site_host = Some(host);
                        host
                    }
                    Err(error) => {
                        self.view.post(&messages::conversion_failed(&error));
                        return;
                    }
                },
            };
            match self.view.begin_site(host, self.hwnd) {
                Ok(()) => self.site_wait = Some(section),
                Err(error) => {
                    self.view.post(&messages::conversion_failed(&error));
                }
            }
        }
    }

    /// The Claude view's control is ready: sets it up and shows the
    /// part asked for.
    fn finish_site(&mut self) {
        let Some(section) = self.site_wait.take() else {
            // Left Claude meanwhile: the view isn't wanted.
            if let Ok(site) = WebView::finish_site() {
                site.close();
            }
            return;
        };
        match WebView::finish_site() {
            Ok(site) => {
                site.set_zoom(self.base_zoom * self.saved.zoom);
                if let Some(script) = &self.site_look {
                    site.restyle(script.clone());
                }
                site.navigate(section.url(self.saved.claude.as_deref()));
                self.site = Some(site);
                self.place_site();
            }
            Err(error) => {
                self.view.post(&messages::conversion_failed(&error));
            }
        }
    }

    /// Closes the Claude view, freeing its memory.
    fn close_claude(&mut self) {
        if let Some(site) = self.site.take() {
            site.close();
        }
        self.site_spot.1 = false;
        self.site_wait = None;
        if let Some(host) = self.site_host.take() {
            // SAFETY: our own child window, no longer used. If it can't
            // be destroyed it goes with the reader's window.
            let _ = unsafe { DestroyWindow(host) };
        }
    }

    /// Acts on what the page or browser reported.
    pub fn on_event(&mut self, event: Event) {
        match event {
            Event::Request(request) => self.on_request(request),
            Event::Open(name) => self.open(&name),
            Event::OpenWeb(url) => self.fetch_web(&url),
            Event::WebBack => self.view.post(&messages::back()),
            Event::WebSave => self.view.post(&messages::save()),
            // The page closes its guide list first, or asks to close.
            Event::Escape => self.view.post(&messages::escape()),
            // The settings page's own zoom, before it's been set.
            Event::Zoomed(_)
                if self.kind == View::Settings
                    && self.page == PageState::Loading => {}
            Event::Zoomed(zoom) => {
                let own = (zoom / self.base_zoom).clamp(MIN_ZOOM, MAX_ZOOM);
                if (own - self.saved.zoom).abs() > ZOOM_STEP {
                    self.saved.zoom = own;
                    self.remember();
                }
            }
        }
    }

    /// Answers the page.
    fn on_request(&mut self, request: Request) {
        if self.kind == View::Settings && !request.is_for_settings() {
            return;
        }
        match request {
            Request::Ready => {
                self.page = PageState::Ready;
                // Going to the settings page's address reset it.
                self.view.set_zoom(self.base_zoom * self.saved.zoom);
                self.send_list();
            }
            Request::List => self.send_list(),
            Request::Open(name) => self.open(&name),
            Request::Pin(edge) => {
                if self.saved.pinned && self.saved.side == Some(edge) {
                    self.saved.pinned = false;
                } else {
                    if self.saved.pinned {
                        // Changing sides: register again on the new one.
                        self.remove_appbar();
                    }
                    self.saved.pinned = true;
                    self.saved.side = Some(edge);
                }
                self.remember();
                self.place();
                bring_to_front(self.hwnd);
                self.view.post(&messages::pinned(
                    self.saved.pinned,
                    self.saved.side,
                ));
            }
            Request::Close => self.quit(false),
            Request::Place(url, scroll) => {
                // Saved when the reader closes, not on every scroll.
                self.saved.web =
                    url.filter(|url| web::normalize(url).is_some());
                self.saved.scroll = scroll;
            }
            Request::Move(at) => self.drag(at),
            Request::Style(style) => {
                self.saved.style = style.checked();
                self.share_look();
                self.wear_look();
            }
            Request::Corner(corner) => {
                self.saved.corner = corner;
                self.share_look();
            }
            Request::Convert(name) => self.convert(name),
            Request::Web(url) => self.fetch_web(&url),
            Request::Contents(on) => {
                self.saved.contents = on;
                self.remember();
            }
            Request::Rail(width) => {
                self.saved.rail = (width > 0).then_some(width);
                self.remember();
            }
            Request::Save(title, text) => {
                let answer = messages::saved(&self.folder, &title, &text);
                self.view.post(&answer);
            }
            Request::Claude(section) => self.open_claude(section),
            Request::ClaudeView(rect, show, holes) => {
                let appeared = show && !self.site_spot.1;
                self.site_spot = (rect, show);
                self.site_holes = holes;
                self.place_site();
                if let (true, Some(site)) = (appeared, &self.site) {
                    site.focus();
                }
            }
            Request::ClaudeOff => self.close_claude(),
            Request::ClaudeStyle(css, mode) => {
                if let Some(script) = claude::style_script(&css, mode) {
                    if let Some(site) = &self.site {
                        site.restyle(script.clone());
                    }
                    self.site_look = Some(script);
                }
            }
            Request::Folder if self.kind == View::Settings => {
                // The settings folder: everything Wallflex keeps.
                if let Some(folder) = self.saved_path.parent() {
                    super::shell_open(&HSTRING::from(folder.as_os_str()));
                }
            }
            Request::Folder => {
                // It's made at startup; this only matters if it was
                // deleted since, and Explorer says so if it's missing.
                let _ = std::fs::create_dir_all(&self.folder);
                super::shell_open(&HSTRING::from(self.folder.as_os_str()));
            }
        }
    }

    /// The menu dot is being dragged from `at` in the page. Floating,
    /// the window follows the pointer. Pinned, it first unpins and
    /// floats, put so the dot is under the pointer, then follows.
    fn drag(&mut self, at: (i32, i32)) {
        if !self.saved.pinned {
            start_move(self.hwnd, at);
            return;
        }
        let Some(before) = window_rect(self.hwnd) else {
            return;
        };
        let sizing = SIZING.get();
        let old = place::inset(before, sizing.sides, sizing.border);
        self.saved.pinned = false;
        self.remember();
        self.at = super::pointer();
        self.place();
        self.view
            .post(&messages::pinned(self.saved.pinned, self.saved.side));
        let Some(after) = window_rect(self.hwnd) else {
            return;
        };
        let sizing = SIZING.get();
        let new = place::inset(after, sizing.sides, sizing.border);
        // The dot keeps its corner, which is elsewhere in the new size.
        let at = (
            place::carry(at.0, old.width(), new.width()),
            place::carry(at.1, old.height(), new.height()),
        );
        let pointer = super::pointer();
        let left = pointer
            .0
            .saturating_sub(at.0)
            .saturating_sub(new.left.saturating_sub(after.left));
        let top = pointer
            .1
            .saturating_sub(at.1)
            .saturating_sub(new.top.saturating_sub(after.top));
        // SAFETY: plain values on our own window. If it fails the window
        // stays where it was placed, and the drag still starts.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                left,
                top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        start_move(self.hwnd, at);
    }

    /// Starts converting guide `name` on its own thread, so a big file
    /// doesn't freeze the window; the answer comes back through
    /// [`WM_CONVERTED`].
    fn convert(&self, name: String) {
        if CONVERTING.swap(true, Ordering::AcqRel) {
            let error = "Another guide is still being converted.";
            self.view.post(&messages::conversion_failed(error));
            return;
        }
        let folder = self.folder.clone();
        let dirs = convert::search_dirs(
            std::env::var_os("PATH").as_deref(),
            std::env::var_os("LOCALAPPDATA").as_deref(),
            std::env::var_os("ProgramFiles").as_deref(),
        );
        // A window handle can't cross threads; its address can.
        let target = self.hwnd.0.addr();
        let started = thread::Builder::new().name("convert".to_owned()).spawn(
            move || {
                let answer = messages::converted(&folder, &name, &dirs);
                finish_job(target, answer, &CONVERTING);
            },
        );
        if started.is_err() {
            CONVERTING.store(false, Ordering::Release);
            let error = "Can't start the conversion.";
            self.view.post(&messages::conversion_failed(error));
        }
    }

    /// Starts fetching a web page for reader mode on its own thread; the
    /// answer comes back through [`WM_CONVERTED`] like a conversion's.
    fn fetch_web(&self, input: &str) {
        let Some(url) = web::normalize(input) else {
            let error =
                Err("That isn't a web address the reader opens.".into());
            self.view.post(&messages::web(input, error));
            return;
        };
        if FETCHING.swap(true, Ordering::AcqRel) {
            let error = Err("Another page is still loading.".into());
            self.view.post(&messages::web(&url, error));
            return;
        }
        // A window handle can't cross threads; its address can.
        let target = self.hwnd.0.addr();
        let address = url.clone();
        let started =
            thread::Builder::new()
                .name("web".to_owned())
                .spawn(move || {
                    let root = std::env::var_os("SystemRoot");
                    let fetched = web::fetch(&address, root);
                    finish_job(
                        target,
                        messages::web(&address, fetched),
                        &FETCHING,
                    );
                });
        if started.is_err() {
            FETCHING.store(false, Ordering::Release);
            let error = Err("Can't start loading the page.".into());
            self.view.post(&messages::web(&url, error));
        }
    }

    /// Passes the page the answers of conversions that have finished.
    fn send_conversions(&self) {
        let answers = std::mem::take(
            &mut *ANSWERS.lock().unwrap_or_else(PoisonError::into_inner),
        );
        for answer in answers {
            self.view.post(&answer);
        }
    }

    /// Sends the page the guides, or the settings page its look.
    fn send_list(&self) {
        self.view.post(&match self.kind {
            View::Guides => messages::list(&self.folder, &self.saved),
            View::Settings => messages::view(&self.saved),
        });
    }

    /// Shows guide `name`, remembering it if it worked.
    fn open(&mut self, name: &str) {
        let (answer, ok) = messages::show(&self.folder, name);
        self.view.post(&answer);
        if ok && self.saved.last.as_deref() != Some(name) {
            self.saved.last = Some(name.to_owned());
            self.remember();
        }
    }

    /// Saves what's remembered.
    fn remember(&self) {
        // Losing the pin or the last guide is harmless; the reader works
        // the same without them.
        let _ = self.saved.save(&self.saved_path);
    }
}

/// Called on a background job's thread when it is done: leaves `answer`
/// for the UI thread, frees the job's `busy` flag and wakes the window
/// at address `target`.
fn finish_job(target: usize, answer: String, busy: &AtomicBool) {
    ANSWERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(answer);
    busy.store(false, Ordering::Release);
    let hwnd = HWND(ptr::with_exposed_provenance_mut(target));
    // SAFETY: posting to a window that may be gone is allowed; it then
    // fails and the answer has nowhere to go anyway.
    let _ =
        unsafe { PostMessageW(Some(hwnd), WM_CONVERTED, WPARAM(0), LPARAM(0)) };
}

/// The window lost the focus (noted a moment ago): a floating reader
/// closes, unless the focus has come back since (showing the window can
/// take it away and back).
fn on_deactivated(hwnd: HWND) {
    // SAFETY: plain call.
    let focused = unsafe { GetForegroundWindow() } == hwnd;
    with_reader(|reader| {
        if !focused && !reader.saved.pinned && reader.kind.closes_on_blur() {
            reader.quit(true);
        }
    });
}

/// Handles the window's own messages; `None` passes one to the default
/// handler. Changes the reader only through [`with_reader`], since some
/// arrive while it's busy (moving the window sends `WM_SIZE`).
pub fn handle_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    match msg {
        // No frame: the client area is the whole window.
        WM_NCCALCSIZE if wparam.0 != 0 => Some(LRESULT(0)),
        // The strips around the browser resize the window.
        WM_NCHITTEST => Some(hit_test(hwnd, lparam)),
        WM_GETMINMAXINFO => {
            limit_size(lparam);
            Some(LRESULT(0))
        }
        WM_ENTERSIZEMOVE => {
            with_reader(|reader| reader.sizing = true);
            Some(LRESULT(0))
        }
        WM_EXITSIZEMOVE => {
            with_reader(Reader::resized);
            Some(LRESULT(0))
        }
        WM_ERASEBKGND => {
            paint_background(hwnd, wparam);
            Some(LRESULT(1))
        }
        WM_ACTIVATE => {
            let inactive = wparam.0 & LOW_WORD
                == usize::try_from(WA_INACTIVE).unwrap_or_default();
            let note = if inactive {
                WM_DEACTIVATED
            } else {
                WM_ACTIVATED
            };
            // SAFETY: posting to our own window; plain values. A lost
            // note only skips hiding or focusing once.
            let _ =
                unsafe { PostMessageW(Some(hwnd), note, WPARAM(0), LPARAM(0)) };
            None
        }
        WM_DEACTIVATED => {
            on_deactivated(hwnd);
            Some(LRESULT(0))
        }
        WM_ACTIVATED => {
            // Focusing the page while hidden would activate the window.
            with_reader(|reader| {
                if reader.shown {
                    match &reader.site {
                        Some(site) if reader.site_spot.1 => site.focus(),
                        _ => reader.view.focus(),
                    }
                }
            });
            Some(LRESULT(0))
        }
        WM_SIZE => {
            with_reader(|reader| reader.fit());
            Some(LRESULT(0))
        }
        _ if msg == WM_FINISH
            || (msg == WM_TIMER && wparam.0 == EXIT_TIMER) =>
        {
            // SAFETY: our own window; WM_DESTROY then ends the loop.
            let _ = unsafe { DestroyWindow(hwnd) };
            Some(LRESULT(0))
        }
        WM_LOOK => {
            with_reader(Reader::adopt_look);
            Some(LRESULT(0))
        }
        WM_CLOSE => {
            with_reader(Reader::ask_close);
            Some(LRESULT(0))
        }
        WM_APPBAR => {
            with_reader(|reader| reader.on_appbar(wparam, lparam));
            Some(LRESULT(0))
        }
        WM_SITE_READY => {
            with_reader(Reader::finish_site);
            Some(LRESULT(0))
        }
        WM_CONVERTED => {
            with_reader(|reader| reader.send_conversions());
            Some(LRESULT(0))
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            // Dragged onto another monitor: placed there once dropped.
            with_reader(|reader| {
                if reader.shown && !reader.sizing {
                    reader.place();
                }
            });
            Some(LRESULT(0))
        }
        WM_DESTROY => {
            with_reader(Reader::remove_appbar);
            // SAFETY: plain value; ends the message loop.
            unsafe { PostQuitMessage(0) };
            Some(LRESULT(0))
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            // Explorer restarted and forgot the app bar.
            with_reader(|reader| {
                reader.appbar = false;
                if reader.shown {
                    reader.place();
                }
            });
            Some(LRESULT(0))
        }
        _ => None,
    }
}

/// Registers the window class and creates the hidden window. Its
/// background is painted on `WM_ERASEBKGND`, from [`BACKGROUND`].
fn create_window(
    instance: HINSTANCE,
    class: PCWSTR,
    window_proc: WNDPROC,
    view: View,
) -> Result<HWND, String> {
    let window_class = WNDCLASSW {
        lpfnWndProc: window_proc,
        hInstance: instance,
        // SAFETY: loads a stock cursor.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        lpszClassName: class,
        ..WNDCLASSW::default()
    };
    // SAFETY: the class's strings are static.
    if unsafe { RegisterClassW(&raw const window_class) } == 0 {
        return Err("can't register the window class".to_owned());
    }
    // SAFETY: as above.
    TASKBAR_CREATED.store(
        unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        Ordering::Relaxed,
    );
    let title = match view {
        View::Guides => w!("Guides"),
        View::Settings => w!("Settings"),
    };
    // SAFETY: the class was just registered; plain values otherwise.
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            title,
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
    }
    .map_err(|e| e.message())
}

/// Sets the colour behind the browser to `rgb`.
fn set_background([r, g, b]: [u8; 3]) {
    BACKGROUND.set(COLORREF(u32::from_le_bytes([r, g, b, 0])));
}

/// Cuts `holes` (measured from its corner) out of the Claude view's
/// window, so the page underneath shows there and takes the clicks; no
/// holes gives it back its whole rectangle. `size` is the window's width
/// and height: GDI refuses a region much larger than the screen (one of
/// `i32::MAX` fails, and then nothing was cut).
fn cut_holes(host: HWND, [width, height]: [i32; 2], holes: &[Hole]) {
    if holes.is_empty() {
        // SAFETY: our own child window; no region means the whole
        // window. If it fails, the old holes stay until the next call.
        let _ = unsafe { SetWindowRgn(host, None, true) };
        return;
    }
    // SAFETY: GDI regions we make and free here, except `shape`, which
    // Windows owns once `SetWindowRgn` takes it.
    unsafe {
        let shape = CreateRectRgn(0, 0, width, height);
        if shape.is_invalid() {
            return;
        }
        for &[left, top, right, bottom, round] in holes {
            // The region's right and bottom edges are outside it.
            let hole = CreateRoundRectRgn(
                left,
                top,
                right.saturating_add(1),
                bottom.saturating_add(1),
                round,
                round,
            );
            // A hole that fails to cut only leaves the view whole there.
            let _ = CombineRgn(Some(shape), Some(shape), Some(hole), RGN_DIFF);
            // Freeing can only fail for a bad handle, which leaks nothing.
            let _ = DeleteObject(hole.into());
        }
        if SetWindowRgn(host, Some(shape), true) == 0 {
            // Still ours when it wasn't taken; as above.
            let _ = DeleteObject(shape.into());
        }
    }
}

/// Makes the (hidden) child window the Claude view sits in.
fn create_host(parent: HWND) -> Result<HWND, String> {
    // SAFETY: a system class and plain values; `parent` is our window.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            PCWSTR::null(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            None,
            None,
        )
    }
    .map_err(|error| error.message())
}

/// Fills the window with [`BACKGROUND`], for `WM_ERASEBKGND` (whose
/// `wparam` is the device context).
fn paint_background(hwnd: HWND, wparam: WPARAM) {
    let hdc = HDC(std::ptr::with_exposed_provenance_mut(wparam.0));
    let mut rect = RECT::default();
    // SAFETY: Windows hands us a valid DC for our window, and `rect` is a
    // valid place to write. The stock DC brush needs no freeing. If a
    // call fails, the strips just aren't painted this time.
    unsafe {
        if GetClientRect(hwnd, &raw mut rect).is_ok() {
            let _ = SetDCBrushColor(hdc, BACKGROUND.get());
            let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
            let _ = FillRect(hdc, &raw const rect, brush);
        }
    }
}

/// What's under the point in `lparam` (screen coordinates): a resize
/// strip, or the page.
fn hit_test(hwnd: HWND, lparam: LPARAM) -> LRESULT {
    let sizing = SIZING.get();
    let grabbed = window_rect(hwnd).map(|window| {
        place::grab(window, sizing.sides, sizing.border, point(lparam))
    });
    let Grab { across, down } = grabbed.unwrap_or_default();
    let code = match (across, down) {
        (Some(Edge::Left), Some(Vertical::Top)) => HTTOPLEFT,
        (Some(Edge::Right), Some(Vertical::Top)) => HTTOPRIGHT,
        (Some(Edge::Left), Some(Vertical::Bottom)) => HTBOTTOMLEFT,
        (Some(Edge::Right), Some(Vertical::Bottom)) => HTBOTTOMRIGHT,
        (Some(Edge::Left), None) => HTLEFT,
        (Some(Edge::Right), None) => HTRIGHT,
        (None, Some(Vertical::Top)) => HTTOP,
        (None, Some(Vertical::Bottom)) => HTBOTTOM,
        (None, None) => HTCLIENT,
    };
    LRESULT(isize::try_from(code).unwrap_or_default())
}

/// Moves the window with the mouse, as dragging a title bar would, from
/// the point `at` in the browser (device pixels) where the drag began:
/// the window follows the pointer from there, so what was pressed stays
/// under it. The button is down in the browser, which holds the mouse,
/// so it lets go and the window gets the press instead. Posted, since
/// moving runs its own message loop and the reader is busy until this
/// returns.
fn start_move(hwnd: HWND, at: (i32, i32)) {
    let Some(window) = window_rect(hwnd) else {
        return;
    };
    let sizing = SIZING.get();
    let browser = place::inset(window, sizing.sides, sizing.border);
    let pressed = POINT {
        x: browser.left.saturating_add(at.0),
        y: browser.top.saturating_add(at.1),
    };
    let caption = usize::try_from(HTCAPTION).unwrap_or_default();
    // SAFETY: plain values on our own window. If either fails, the
    // window just doesn't move this time.
    unsafe {
        let _ = ReleaseCapture();
        let _ = PostMessageW(
            Some(hwnd),
            WM_NCLBUTTONDOWN,
            WPARAM(caption),
            pack_point(pressed),
        );
    }
}

/// `at` packed into a mouse message's `lparam`, as 16-bit halves.
fn pack_point(at: POINT) -> LPARAM {
    let half = |value: i32| {
        let low = i16::try_from(value).unwrap_or_default().cast_unsigned();
        u32::from(low)
    };
    let packed = half(at.x) | half(at.y).checked_shl(WORD_BITS).unwrap_or(0);
    LPARAM(isize::try_from(packed).unwrap_or_default())
}

/// The signed point packed into a mouse message's `lparam`.
fn point(lparam: LPARAM) -> (i32, i32) {
    let word = |shift: u32| {
        let bits = lparam.0.cast_unsigned().checked_shr(shift).unwrap_or(0);
        let low = u16::try_from(bits & LOW_WORD).unwrap_or_default();
        i32::from(low.cast_signed())
    };
    (word(0), word(WORD_BITS))
}

/// Applies [`SIZING`]'s limits to the `MINMAXINFO` in `lparam`.
fn limit_size(lparam: LPARAM) {
    let sizing = SIZING.get();
    let info = std::ptr::with_exposed_provenance_mut::<MINMAXINFO>(
        lparam.0.cast_unsigned(),
    );
    // SAFETY: for WM_GETMINMAXINFO, lParam points to a MINMAXINFO that's
    // ours to change until we return.
    let Some(info) = (unsafe { info.as_mut() }) else {
        return;
    };
    if sizing.min.0 > 0 {
        info.ptMinTrackSize.x = sizing.min.0;
    }
    if sizing.min.1 > 0 {
        info.ptMinTrackSize.y = sizing.min.1;
    }
    if sizing.max_width > 0 {
        info.ptMaxTrackSize.x = sizing.max_width;
    }
}

/// The window's rectangle on the desktop.
fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid place for the call to write.
    unsafe { GetWindowRect(hwnd, &raw mut rect) }
        .is_ok()
        .then(|| from_win32(rect))
}

/// Rounded corners, no border line, and the dark frame in dark mode.
/// The frame (`WS_THICKFRAME`) is what gives the window its shadow.
fn style_window(hwnd: HWND, dark: bool) {
    set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
    set_attribute(hwnd, DWMWA_BORDER_COLOR, &NO_BORDER);
    set_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(dark));
}

/// Sets a window attribute; older Windows versions without it skip it.
fn set_attribute<T>(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: &T) {
    // SAFETY: `value` is the type the attribute takes and outlives the
    // call, which copies it.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute,
            std::ptr::from_ref(value).cast(),
            struct_size::<T>(),
        )
    };
}

/// Whether apps are in light mode (the default if it can't be read).
fn light_theme() -> bool {
    let mut value = 1_u32;
    let mut size = struct_size::<u32>();
    // SAFETY: `value` and `size` are valid places for the call to write,
    // and `size` says how big `value` is.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            THEME_KEY,
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast()),
            Some(&raw mut size),
        )
    };
    status != ERROR_SUCCESS || value != 0
}

/// The monitor nearest `at`.
fn screen_at((x, y): (i32, i32)) -> Option<Screen> {
    // SAFETY: plain values; it always returns a monitor.
    let monitor =
        unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: struct_size::<MONITORINFO>(),
        ..MONITORINFO::default()
    };
    // SAFETY: `info` is a valid MONITORINFO with its size set.
    if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        return None;
    }
    let (mut dpi, mut dpi_y) = (BASE_DPI, BASE_DPI);
    // SAFETY: both are valid places for the call to write. On failure
    // they stay at 100%.
    let _ = unsafe {
        GetDpiForMonitor(
            monitor,
            MDT_EFFECTIVE_DPI,
            &raw mut dpi,
            &raw mut dpi_y,
        )
    };
    Some(Screen {
        monitor: from_win32(info.rcMonitor),
        work: from_win32(info.rcWork),
        dpi,
    })
}

/// Whether other windows hide `hwnd`: none of the middles of its
/// quarters, nor its own middle, is it.
fn covered(hwnd: HWND) -> bool {
    let Some(rect) = window_rect(hwnd) else {
        return false;
    };
    let (x, y) = rect.middle();
    let (dx, dy) = (rect.width() / 4, rect.height() / 4);
    let across = [x.saturating_sub(dx), x, x.saturating_add(dx)];
    let down = [y.saturating_sub(dy), y, y.saturating_add(dy)];
    !across.iter().zip(down).any(|(&x, y)| shows_at(hwnd, x, y))
        && !across
            .iter()
            .rev()
            .zip(down)
            .any(|(&x, y)| shows_at(hwnd, x, y))
}

/// Whether `hwnd` is the window seen at this point of the desktop.
fn shows_at(hwnd: HWND, x: i32, y: i32) -> bool {
    // SAFETY: plain values; no window there gives a null one.
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == hwnd }
}

/// Brings the window to the front with the keyboard focus. A program
/// may only take the focus in some cases; when it can't, it borrows the
/// focused window's input queue for a moment, as Windows allows.
fn bring_to_front(hwnd: HWND) {
    // SAFETY: plain values throughout; each call fails harmlessly, at
    // worst leaving the window behind the focused one.
    unsafe {
        if SetForegroundWindow(hwnd).as_bool() {
            return;
        }
        let theirs = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let ours = GetCurrentThreadId();
        if theirs != 0
            && theirs != ours
            && AttachThreadInput(ours, theirs, true).as_bool()
        {
            let _ = SetForegroundWindow(hwnd);
            let _ = BringWindowToTop(hwnd);
            let _ = AttachThreadInput(ours, theirs, false);
        }
    }
}

/// A Win32 rectangle as ours.
fn from_win32(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// Ours as a Win32 rectangle.
fn to_win32(rect: Rect) -> RECT {
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// The size of `T` as Win32 wants it.
fn struct_size<T>() -> u32 {
    // Win32 structs are far smaller than 4 GB; the fallback never runs.
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}
