//! The channel guide's window: small, see-through and over the TV, so
//! what's on plays on underneath. It's an ordinary window like the search
//! box, since the widgets are behind the desktop's icons and can't cover
//! the video. It closes once a channel is picked or something else is
//! clicked.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN,
    VK_ESCAPE, VK_NEXT, VK_PRIOR, VK_RETURN, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IDC_ARROW, KillTimer,
    LoadCursorW, PostMessageW, RegisterClassExW, SW_SHOWNA, SetTimer,
    ShowWindow, ULW_ALPHA, UPDATELAYEREDWINDOWINFO,
    UpdateLayeredWindowIndirect, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
    WM_DESTROY, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::paint::{Sheet, round_px};
use super::{images, monitors, search, struct_size};
use crate::color::Rgb;
use crate::geometry::{Point, Rect};
use crate::image::Image;
use crate::log;
use crate::widgets::{Guide, GuideSpot, VIDEO_UNITS};

/// The guide's window class.
const CLASS: PCWSTR = w!("WallflexGuide");
/// Fewest pixels to a unit: small enough for the smallest TVs, big enough
/// to read.
const SCALE_MIN: f64 = 0.55;
/// How long it takes to open or close.
const MOVES: Duration = Duration::from_millis(220);
/// Time between frames meanwhile: every tick of the system's clock.
const FRAME_MS: u32 = 15;
/// The frames' timer.
const FRAMES: usize = 1;
/// The half of a packed parameter that holds one number.
const LOW: usize = 0xFFFF;

/// Who hears which channel was picked.
#[derive(Clone, Copy, Debug)]
pub struct Notify {
    /// The window that's told.
    pub window: HWND,
    /// The message: the channel comes in its first parameter, the TV in
    /// its second.
    pub message: u32,
    /// The TV it's for.
    pub tv: usize,
}

/// The open guide. UI thread only.
struct Open {
    /// Its window.
    hwnd: HWND,
    /// What it shows.
    guide: Guide,
    /// Its pixels.
    sheet: Sheet,
    /// The paper it's on, if it is.
    paper: Option<Image>,
    /// Pixels to a unit.
    scale: f64,
    /// Where it is once open, in desktop pixels.
    place: Rect,
    /// Who to tell.
    notify: Notify,
    /// How far open it is, from 0 to 1.
    shown: f64,
    /// Whether it's closing.
    closing: bool,
    /// When the last frame was, while it opens or closes.
    moved: Option<Instant>,
    /// Whether it slides, rather than being there at once.
    slides: bool,
}

thread_local! {
    /// The guide, while it's open.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Opens `guide` over the TV whose video is at `video` (desktop pixels),
/// instead of any open one. It `slides` in, or is there at once. `skin` is
/// the colour of the hand holding it, unless it's as drawn.
///
/// # Errors
///
/// What stopped it.
pub fn open(
    guide: Guide,
    video: Rect,
    notify: Notify,
    (slides, skin): (bool, Option<Rgb>),
) -> Result<(), String> {
    if let Some(hwnd) = with_open(|open| open.hwnd) {
        destroy(hwnd);
    }
    let scale = (f64::from(video.width()) / VIDEO_UNITS).max(SCALE_MIN);
    let place = place(&guide, video, scale);
    let paper = if guide.is_paper() {
        let size = |pixels: i32| u32::try_from(pixels).unwrap_or(1);
        let size = (size(place.width()), size(place.height()));
        Some(images::load_paper(size, skin)?)
    } else {
        None
    };
    let sheet = Sheet::new(place.width(), place.height())
        .ok_or("no memory for its pixels")?;
    let hwnd = create(place).map_err(|e| e.to_string())?;
    let mut open = Open {
        hwnd,
        guide,
        sheet,
        paper,
        scale,
        place,
        notify,
        shown: 0.0,
        closing: false,
        moved: None,
        slides,
    };
    open.draw();
    open.start();
    OPEN.with(|cell| *cell.borrow_mut() = Some(open));
    // SAFETY: our own window; the result is whether it was visible.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNA) };
    search::take_focus(hwnd);
    Ok(())
}

/// Where `guide` goes for a TV whose video is at `video`: over its right
/// side, moved as needed to be all on one monitor.
fn place(guide: &Guide, video: Rect, scale: f64) -> Rect {
    let px = |units: f64| round_px(units * scale);
    let ((wide, tall), (right, down)) = (guide.size(), guide.place());
    let left = video.right.saturating_add(px(right));
    let top = video.top.saturating_add(px(down));
    let rect = Rect {
        left,
        top,
        right: left.saturating_add(px(wide).max(1)),
        bottom: top.saturating_add(px(tall).max(1)),
    };
    let middle = video.center();
    let on = monitors::list()
        .into_iter()
        .map(|monitor| monitor.rect)
        .find(|rect| rect.contains(middle.x, middle.y));
    on.map_or(rect, |monitor| kept_in(rect, monitor))
}

/// `rect` moved to be inside `bounds`, or to start where they do if it's
/// too big.
fn kept_in(rect: Rect, bounds: Rect) -> Rect {
    let by = |from: i32, to: i32, low: i32, high: i32| {
        let back = high.saturating_sub(to).min(0);
        back.max(low.saturating_sub(from))
    };
    rect.moved_by(Point {
        x: by(rect.left, rect.right, bounds.left, bounds.right),
        y: by(rect.top, rect.bottom, bounds.top, bounds.bottom),
    })
}

/// Creates the guide's window, still hidden.
fn create(place: Rect) -> windows::core::Result<HWND> {
    // SAFETY: constant names, and a class that's fully initialised with
    // our own procedure. Registering it again fails harmlessly.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: struct_size::<WNDCLASSEXW>(),
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&raw const class);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("Channel guide"),
            WS_POPUP,
            place.left,
            place.top,
            place.width(),
            place.height(),
            None,
            None,
            Some(instance),
            None,
        )
    }
}

/// Whether the guide is open, and not on its way out.
pub fn is_open() -> bool {
    with_open(|open| !open.closing) == Some(true)
}

/// Closes the guide if it's open.
pub fn close() {
    with_open(Open::leave);
}

/// Runs `f` on the guide if it's open.
fn with_open<T>(f: impl FnOnce(&mut Open) -> T) -> Option<T> {
    OPEN.with(|open| open.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Destroys the guide's window at once.
fn destroy(hwnd: HWND) {
    // SAFETY: our own window, on its own thread. It may be gone already.
    let _ = unsafe { DestroyWindow(hwnd) };
}

impl Open {
    /// Draws the guide's pixels.
    fn draw(&mut self) {
        let Self {
            guide,
            sheet,
            paper,
            scale,
            ..
        } = self;
        sheet.draw(|canvas| guide.draw(canvas, *scale, paper.as_ref()));
    }

    /// Shows its pixels, as far open as it is.
    fn show(&self) {
        // Fast at first, then settling.
        let left = 1.0 - self.shown;
        let open = 1.0 - left * left * left;
        let down = round_px(self.guide.slide() * self.scale * (1.0 - open));
        let at = POINT {
            x: self.place.left,
            y: self.place.top.saturating_add(down),
        };
        let size = SIZE {
            cx: self.place.width(),
            cy: self.place.height(),
        };
        let origin = POINT::default();
        let solid = round_px(open * f64::from(u8::MAX));
        let blend = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or_default(),
            BlendFlags: 0,
            SourceConstantAlpha: u8::try_from(solid).unwrap_or(u8::MAX),
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or_default(),
        };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: struct_size::<UPDATELAYEREDWINDOWINFO>(),
            pptDst: &raw const at,
            psize: &raw const size,
            hdcSrc: self.sheet.dc(),
            pptSrc: &raw const origin,
            pblend: &raw const blend,
            dwFlags: ULW_ALPHA,
            ..Default::default()
        };
        // SAFETY: every pointer in `info` points to a local that outlives
        // the call, and the sheet's DC is as big as the window. A refused
        // update leaves the last frame up.
        let _ =
            unsafe { UpdateLayeredWindowIndirect(self.hwnd, &raw const info) };
    }

    /// Starts it opening or closing, on a timer.
    fn start(&mut self) {
        self.moved = Some(Instant::now());
        // SAFETY: our own window, which gets the timer's messages.
        let timer =
            unsafe { SetTimer(Some(self.hwnd), FRAMES, FRAME_MS, None) };
        if timer == 0 || !self.slides {
            // At once, on the next frame or right now.
            self.slides = false;
            self.advance();
        } else {
            self.show();
        }
    }

    /// Starts closing it.
    fn leave(&mut self) {
        if !self.closing {
            self.closing = true;
            self.start();
        }
    }

    /// Moves its opening or closing along to now.
    fn advance(&mut self) {
        let Some(last) = self.moved else {
            return;
        };
        let now = Instant::now();
        let by = if self.slides {
            now.duration_since(last).as_secs_f64() / MOVES.as_secs_f64()
        } else {
            1.0
        };
        self.moved = Some(now);
        self.shown = if self.closing {
            (self.shown - by).max(0.0)
        } else {
            (self.shown + by).min(1.0)
        };
        self.show();
        if self.closing && self.shown <= 0.0 {
            self.moved = None;
            post(self.hwnd, WM_CLOSE, 0, 0);
        } else if !self.closing && self.shown >= 1.0 {
            self.moved = None;
        }
    }

    /// What's at a mouse message's point.
    fn spot_at(&self, at: LPARAM) -> Option<GuideSpot> {
        let packed = at.0.cast_unsigned();
        let unit = |value: usize| {
            let pixels = u16::try_from(value & LOW).unwrap_or(0);
            f64::from(pixels.cast_signed()) / self.scale
        };
        self.guide.spot_at((unit(packed), unit(packed >> 16)))
    }

    /// Redraws it once what it shows changed.
    fn refresh(&mut self) {
        self.draw();
        self.show();
    }

    /// Notes what's under the pointer, `None` once it has left.
    fn point_at(&mut self, spot: Option<GuideSpot>) {
        if self.guide.mark(spot) {
            self.refresh();
        }
        if spot.is_some() {
            let mut track = TRACKMOUSEEVENT {
                cbSize: struct_size::<TRACKMOUSEEVENT>(),
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                ..Default::default()
            };
            // SAFETY: a filled-in request about our own window. If it
            // fails the row stays lit after the pointer leaves.
            let _ = unsafe { TrackMouseEvent(&raw mut track) };
        }
    }

    /// Acts on a click on `spot`, or Enter.
    fn pick(&mut self, spot: Option<GuideSpot>) {
        match spot {
            Some(GuideSpot::Channel(at)) => {
                let Notify {
                    window,
                    message,
                    tv,
                } = self.notify;
                post(window, message, at, tv);
                self.leave();
            }
            Some(GuideSpot::Back) => self.turn_page(false),
            Some(GuideSpot::Next) => self.turn_page(true),
            None => {}
        }
    }

    /// Turns to the next page, or the one before.
    fn turn_page(&mut self, on: bool) {
        if self.guide.turn_page(on) {
            self.refresh();
        }
    }

    /// Handles a key.
    fn press(&mut self, key: VIRTUAL_KEY) {
        match key {
            VK_ESCAPE => self.leave(),
            VK_RETURN => self.pick(self.guide.marked()),
            VK_UP | VK_DOWN => {
                self.guide.step(key == VK_DOWN);
                self.refresh();
            }
            VK_PRIOR | VK_NEXT => self.turn_page(key == VK_NEXT),
            _ => {}
        }
    }
}

/// Posts a message. If the window is gone, there's nothing left to tell.
fn post(window: HWND, message: u32, first: usize, second: usize) {
    let (first, second) = (WPARAM(first), LPARAM(second.cast_signed()));
    // SAFETY: plain values.
    let posted = unsafe { PostMessageW(Some(window), message, first, second) };
    if let Err(error) = posted {
        log!("the channel guide can't pass on a message: {error}");
    }
}

/// The guide's message handler. While it's closing, only its frames count.
extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let act = |f: &dyn Fn(&mut Open)| {
        with_open(|open| {
            if open.hwnd == hwnd && !open.closing {
                f(open);
            }
        });
    };
    match msg {
        WM_TIMER => {
            let moves = with_open(|open| {
                open.advance();
                open.moved.is_some()
            });
            if moves != Some(true) {
                // SAFETY: our own window's timer; it may be gone.
                let _ = unsafe { KillTimer(Some(hwnd), FRAMES) };
            }
        }
        WM_MOUSEMOVE => act(&|open| open.point_at(open.spot_at(lparam))),
        WM_MOUSELEAVE => act(&|open| open.point_at(None)),
        WM_LBUTTONUP => act(&|open| open.pick(open.spot_at(lparam))),
        WM_MOUSEWHEEL => {
            // Turned towards the person: a negative number in the upper
            // half.
            let turned = u16::try_from((wparam.0 >> 16) & LOW).unwrap_or(0);
            act(&|open| open.turn_page(turned.cast_signed() < 0));
        }
        WM_KEYDOWN => {
            let key = VIRTUAL_KEY(u16::try_from(wparam.0).unwrap_or(0));
            act(&|open| open.press(key));
        }
        // Something else was clicked.
        WM_ACTIVATE if u32::try_from(wparam.0 & LOW) == Ok(WA_INACTIVE) => {
            act(&|open| open.leave());
        }
        WM_CLOSE => destroy(hwnd),
        WM_DESTROY => {
            // Out of the cell first: nothing may run while it's borrowed.
            let gone = OPEN.with(|open| {
                let mut open = open.try_borrow_mut().ok()?;
                open.take_if(|open| open.hwnd == hwnd)
            });
            drop(gone);
        }
        // SAFETY: passes the message on unchanged.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::{Rect, kept_in};

    #[test]
    fn stays_on_the_monitor() {
        let area = |left, top, right, bottom| Rect {
            left,
            top,
            right,
            bottom,
        };
        let monitor = area(-1920, 0, 0, 1080);
        let inside = area(-500, 100, -100, 700);
        assert_eq!(kept_in(inside, monitor), inside);
        let past = area(-300, 600, 100, 1200);
        assert_eq!(kept_in(past, monitor), area(-400, 480, 0, 1080));
        let above = area(-2000, -50, -1600, 550);
        assert_eq!(kept_in(above, monitor), area(-1920, 0, -1520, 600));
        let tall = area(-500, 100, -100, 1300);
        assert_eq!(kept_in(tall, monitor).top, 0);
    }
}
