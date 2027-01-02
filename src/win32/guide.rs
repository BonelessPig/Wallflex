//! The window of the channel guide, or of a TV's remote: small, see-through
//! and over the TV, so what's on plays on underneath. It's an ordinary window like the search
//! box, since the widgets are behind the desktop's icons and can't cover
//! the video. It closes once a channel is picked (the
//! remote stays) or something else is clicked.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_0, VK_9,
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IDC_ARROW, KillTimer,
    LoadCursorW, PostMessageW, RegisterClassExW, SW_SHOWNA, SetTimer,
    ShowWindow, ULW_ALPHA, UPDATELAYEREDWINDOWINFO,
    UpdateLayeredWindowIndirect, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
    WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::paint::{Sheet, round_px};
use super::{images, monitors, search, struct_size};
use crate::color::Rgb;
use crate::dye::Dye;
use crate::geometry::{Point, Rect};
use crate::image::Image;
use crate::log;
use crate::widgets::{
    self, Guide, GuideSpot, Knob, Remote, RemoteKey, Turn, VIDEO_UNITS,
};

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
/// The remote's first parameter for a pressed button.
const PRESSED: usize = 0;
/// And for being put back.
pub const PUT_BACK: usize = 1;
/// The half of a packed parameter that holds one number.
const LOW: usize = 0xFFFF;

/// How long after a click elsewhere closed it, that click may still be on
/// its way: on what opens it, it was to put it away.
const LEFT_JUST_NOW: Duration = Duration::from_millis(400);

/// What the window shows.
pub enum InHand {
    /// The channel guide.
    Guide(Guide),
    /// A TV's remote.
    Remote(Remote),
}

/// What there is to click on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    /// Something on the guide.
    Guide(GuideSpot),
    /// A button of the remote.
    Key(RemoteKey),
}

impl InHand {
    /// Its size, in units of which the video is [`VIDEO_UNITS`] wide.
    fn size(&self) -> (f64, f64) {
        match self {
            Self::Guide(guide) => guide.size(),
            Self::Remote(_) => widgets::REMOTE_SIZE,
        }
    }

    /// Where it goes, as [`Guide::place`].
    fn place(&self) -> (f64, f64) {
        match self {
            Self::Guide(guide) => guide.place(),
            Self::Remote(_) => widgets::REMOTE_PLACE,
        }
    }

    /// How far it slides up as it opens.
    fn slide(&self) -> f64 {
        match self {
            Self::Guide(guide) => guide.slide(),
            Self::Remote(_) => widgets::REMOTE_SLIDE,
        }
    }

    /// Its picture with a hand, and which parts of that are skin, unless
    /// it's all drawn.
    fn picture(&self) -> Option<(&'static [u8], &'static [u8])> {
        match self {
            Self::Guide(guide) => guide
                .is_paper()
                .then_some((widgets::GUIDE_PAPER, widgets::GUIDE_SKIN)),
            Self::Remote(remote) => {
                Some((remote.picture(), widgets::REMOTE_SKIN))
            }
        }
    }

    /// What recolours that picture, if anything does.
    fn dye(&self) -> Option<Dye> {
        match self {
            Self::Guide(_) => None,
            Self::Remote(remote) => remote.dye(),
        }
    }

    /// What there is to click at this point.
    fn spot_at(&self, point: (f64, f64)) -> Option<Spot> {
        match self {
            Self::Guide(guide) => guide.spot_at(point).map(Spot::Guide),
            Self::Remote(_) => Remote::key_at(point).map(Spot::Key),
        }
    }

    /// Marks what's under the pointer. Returns whether that's new.
    fn mark(&mut self, spot: Option<Spot>) -> bool {
        match self {
            Self::Guide(guide) => guide.mark(match spot {
                Some(Spot::Guide(spot)) => Some(spot),
                _ => None,
            }),
            Self::Remote(remote) => remote.mark(match spot {
                Some(Spot::Key(key)) => Some(key),
                _ => None,
            }),
        }
    }
}

/// Who hears which channel was picked.
#[derive(Clone, Copy, Debug)]
pub struct Notify {
    /// The window that's told.
    pub window: HWND,
    /// The message: the TV comes in its second parameter. The channel
    /// that was picked is in its first; for the remote that's 1 once it
    /// has been put back, else a button was pressed: see [`take_key`].
    pub message: u32,
    /// The TV it's for.
    pub tv: usize,
}

/// The open guide. UI thread only.
struct Open {
    /// Its window.
    hwnd: HWND,
    /// What it shows.
    held: InHand,
    /// Its pixels.
    sheet: Sheet,
    /// The picture of it in a hand, if there is one.
    picture: Option<Image>,
    /// The remote's buttons that were pressed and not yet heard of.
    pressed: VecDeque<RemoteKey>,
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
    /// When a click somewhere else last closed it.
    static LEFT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Opens `held` over the TV whose video is at `video` (desktop pixels),
/// instead of any open one. It `slides` in, or is there at once. `skin` is
/// the colour of the hand holding it, unless it's as drawn.
///
/// # Errors
///
/// What stopped it.
pub fn open(
    held: InHand,
    video: Rect,
    notify: Notify,
    (slides, skin): (bool, Option<Rgb>),
) -> Result<(), String> {
    if let Some(hwnd) = with_open(|open| open.hwnd) {
        destroy(hwnd);
    }
    let scale = (f64::from(video.width()) / VIDEO_UNITS).max(SCALE_MIN);
    let place = place(&held, video, scale);
    let picture = if let Some(picture) = held.picture() {
        let size = |pixels: i32| u32::try_from(pixels).unwrap_or(1);
        let size = (size(place.width()), size(place.height()));
        Some(images::load_held(picture, size, skin, held.dye().as_ref())?)
    } else {
        None
    };
    let sheet = Sheet::new(place.width(), place.height())
        .ok_or("no memory for its pixels")?;
    let hwnd = create(place).map_err(|e| e.to_string())?;
    let mut open = Open {
        hwnd,
        held,
        sheet,
        picture,
        pressed: VecDeque::new(),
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

/// Where `held` goes for a TV whose video is at `video`: over its right
/// side, moved as needed to be all on one monitor.
fn place(held: &InHand, video: Rect, scale: f64) -> Rect {
    let px = |units: f64| round_px(units * scale);
    let ((wide, tall), (right, down)) = (held.size(), held.place());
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

/// Whether the channel guide is open, and not on its way out.
pub fn is_guide_open() -> bool {
    with_open(|open| !open.closing && matches!(open.held, InHand::Guide(_)))
        == Some(true)
}

/// Whether the remote is out, and not on its way back.
pub fn is_remote_out() -> bool {
    with_open(|open| !open.closing && matches!(open.held, InHand::Remote(_)))
        == Some(true)
}

/// Whether a click somewhere else has only just closed it: the click that's
/// being handled now, then.
pub fn was_just_left() -> bool {
    LEFT.take().is_some_and(|at| at.elapsed() < LEFT_JUST_NOW)
}

/// Closes the channel guide if it's open. The remote stays out.
pub fn close_guide() {
    if is_guide_open() {
        close();
    }
}

/// Closes whatever is open.
pub fn close() {
    with_open(Open::leave);
}

/// The next button of the remote that was pressed, if any.
pub fn take_key() -> Option<RemoteKey> {
    with_open(|open| open.pressed.pop_front())?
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
            held,
            sheet,
            picture,
            scale,
            ..
        } = self;
        let picture = picture.as_ref();
        sheet.draw(|canvas| match held {
            InHand::Guide(guide) => guide.draw(canvas, *scale, picture),
            InHand::Remote(remote) => remote.draw(canvas, *scale, picture),
        });
    }

    /// Shows its pixels, as far open as it is.
    fn show(&self) {
        // Fast at first, then settling.
        let left = 1.0 - self.shown;
        let open = 1.0 - left * left * left;
        let down = round_px(self.held.slide() * self.scale * (1.0 - open));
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
    fn spot_at(&self, at: LPARAM) -> Option<Spot> {
        let packed = at.0.cast_unsigned();
        let unit = |value: usize| {
            let pixels = u16::try_from(value & LOW).unwrap_or(0);
            f64::from(pixels.cast_signed()) / self.scale
        };
        self.held.spot_at((unit(packed), unit(packed >> 16)))
    }

    /// Redraws it once what it shows changed.
    fn refresh(&mut self) {
        self.draw();
        self.show();
    }

    /// Notes what's under the pointer, `None` once it has left.
    fn point_at(&mut self, spot: Option<Spot>) {
        if self.held.mark(spot) {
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

    /// The mouse button went down on `spot`: a button of the remote goes
    /// in.
    fn hold(&mut self, spot: Option<Spot>) {
        if let (InHand::Remote(remote), Some(Spot::Key(key))) =
            (&mut self.held, spot)
        {
            remote.hold(Some(key));
            self.refresh();
        }
    }

    /// The mouse button came up on `spot`: that's a click, on the remote
    /// if it's the button that went in.
    fn let_go(&mut self, spot: Option<Spot>) {
        let InHand::Remote(remote) = &mut self.held else {
            self.pick(spot);
            return;
        };
        let Some(key) = remote.hold(None) else {
            return;
        };
        self.refresh();
        if spot == Some(Spot::Key(key)) {
            self.pick(spot);
        }
    }

    /// Acts on a click on `spot`, or Enter.
    fn pick(&mut self, spot: Option<Spot>) {
        let Notify {
            window,
            message,
            tv,
        } = self.notify;
        match spot {
            Some(Spot::Guide(GuideSpot::Channel(at))) => {
                post(window, message, at, tv);
                self.leave();
            }
            Some(Spot::Guide(GuideSpot::Back)) => self.turn_page(false),
            Some(Spot::Guide(GuideSpot::Next)) => self.turn_page(true),
            Some(Spot::Key(key)) => {
                self.pressed.push_back(key);
                post(window, message, PRESSED, tv);
            }
            None => {}
        }
    }

    /// Turns to the guide's next page, or the one before.
    fn turn_page(&mut self, on: bool) {
        if let InHand::Guide(guide) = &mut self.held
            && guide.turn_page(on)
        {
            self.refresh();
        }
    }

    /// The wheel was turned, towards the person if `on`: the guide's pages,
    /// or the volume.
    fn roll(&mut self, on: bool) {
        match self.held {
            InHand::Guide(_) => self.turn_page(on),
            InHand::Remote(_) => {
                let turn = if on { Turn::Down } else { Turn::Up };
                let key = RemoteKey::Turn(Knob::Volume, turn);
                self.pick(Some(Spot::Key(key)));
            }
        }
    }

    /// Handles a key.
    fn press(&mut self, key: VIRTUAL_KEY) {
        if key == VK_ESCAPE {
            self.leave();
            return;
        }
        match &mut self.held {
            InHand::Guide(guide) => match key {
                VK_RETURN => {
                    let marked = guide.marked().map(Spot::Guide);
                    self.pick(marked);
                }
                VK_UP | VK_DOWN => {
                    guide.step(key == VK_DOWN);
                    self.refresh();
                }
                VK_PRIOR | VK_NEXT => self.turn_page(key == VK_NEXT),
                _ => {}
            },
            InHand::Remote(_) => {
                if let Some(key) = remote_key(key) {
                    self.pick(Some(Spot::Key(key)));
                }
            }
        }
    }
}

/// The remote's button that a key on the keyboard stands for.
fn remote_key(key: VIRTUAL_KEY) -> Option<RemoteKey> {
    let turn = |knob, turn| Some(RemoteKey::Turn(knob, turn));
    match key {
        VK_UP | VK_PRIOR => turn(Knob::Channel, Turn::Up),
        VK_DOWN | VK_NEXT => turn(Knob::Channel, Turn::Down),
        VK_LEFT => turn(Knob::Volume, Turn::Down),
        VK_RIGHT => turn(Knob::Volume, Turn::Up),
        VK_RETURN => Some(RemoteKey::Guide),
        VIRTUAL_KEY(code) if (VK_0.0..=VK_9.0).contains(&code) => {
            let digit = u8::try_from(code.checked_sub(VK_0.0)?).ok()?;
            Some(RemoteKey::Digit(digit))
        }
        _ => None,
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
        WM_LBUTTONDOWN => act(&|open| open.hold(open.spot_at(lparam))),
        WM_LBUTTONUP => act(&|open| open.let_go(open.spot_at(lparam))),
        WM_MOUSEWHEEL => {
            // Turned towards the person: a negative number in the upper
            // half.
            let turned = u16::try_from((wparam.0 >> 16) & LOW).unwrap_or(0);
            act(&|open| open.roll(turned.cast_signed() < 0));
        }
        WM_KEYDOWN => {
            let key = VIRTUAL_KEY(u16::try_from(wparam.0).unwrap_or(0));
            act(&|open| open.press(key));
        }
        // Something else was clicked.
        WM_ACTIVATE if u32::try_from(wparam.0 & LOW) == Ok(WA_INACTIVE) => {
            act(&|open| {
                LEFT.set(Some(Instant::now()));
                open.leave();
            });
        }
        WM_CLOSE => destroy(hwnd),
        WM_DESTROY => {
            // Out of the cell first: nothing may run while it's borrowed.
            let gone = OPEN.with(|open| {
                let mut open = open.try_borrow_mut().ok()?;
                open.take_if(|open| open.hwnd == hwnd)
            });
            if let Some(Open {
                held: InHand::Remote(_),
                notify,
                ..
            }) = &gone
            {
                post(notify.window, notify.message, PUT_BACK, notify.tv);
            }
            drop(gone);
        }
        // SAFETY: passes the message on unchanged.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::{
        Knob, Rect, RemoteKey, Turn, VK_0, VK_9, VK_ESCAPE, VK_LEFT, kept_in,
        remote_key,
    };

    #[test]
    fn the_keyboard_works_the_remote() {
        assert_eq!(remote_key(VK_0), Some(RemoteKey::Digit(0)));
        assert_eq!(remote_key(VK_9), Some(RemoteKey::Digit(9)));
        let quieter = RemoteKey::Turn(Knob::Volume, Turn::Down);
        assert_eq!(remote_key(VK_LEFT), Some(quieter));
        assert_eq!(remote_key(VK_ESCAPE), None);
    }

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
