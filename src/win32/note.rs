//! The sticky note that opens over the desktop when a book on the shelf
//! is clicked. Nothing can be typed behind the desktop icons, so it's an
//! ordinary window: it saves its text and closes once something else is
//! clicked, or on Esc.

use std::cell::RefCell;
use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FillRect, HBRUSH, HDC, HFONT,
    InvalidateRect, PAINTSTRUCT, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VK_A, VK_CONTROL, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_WANTRETURN, GetClientRect, GetWindowTextLengthW,
    GetWindowTextW, IDC_ARROW, LoadCursorW, MSG, PostMessageW,
    RegisterClassExW, SW_SHOW, SendMessageW, SetWindowTextW, ShowWindow,
    WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_CLOSE,
    WM_CTLCOLOREDIT, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONUP, WM_PAINT,
    WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::search::{colorref, font, take_focus};
use super::struct_size;
use crate::color::Rgb;
use crate::geometry::Rect;
use crate::log;

/// The note's window class.
const CLASS: PCWSTR = w!("WallflexNote");
/// Sizes below are in thousandths of the monitor's height.
const THOUSAND: i32 = 1_000;
/// The least height, in pixels, that's sized to, so it can be read.
const HEIGHT_MIN: i32 = 1_000;
/// The note's width and height.
const NOTE: (i32, i32) = (270, 260);
/// The height of the strip along its top.
const STRIP: i32 = 30;
/// The room round the text.
const PAD: i32 = 14;
/// The text's height, typed and in the strip.
const TEXT: (i32, i32) = (17, 13);
/// The width of the strip's end that closes it.
const CLOSE: i32 = 40;
/// Most characters.
const TEXT_MAX: usize = 60_000;
/// Limits how much can be typed (`EM_LIMITTEXT`).
const EM_LIMITTEXT: u32 = 0x00C5;
/// Selects text (`EM_SETSEL`).
const EM_SETSEL: u32 = 0x00B1;

/// A colour.
const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

/// Its colours: the paper, the strip and the ink.
type Colors = (Rgb, Rgb, Rgb);
/// Yellow paper.
const PAPER: Colors = (
    rgb(0xfb, 0xef, 0xa8),
    rgb(0xf1, 0xdc, 0x78),
    rgb(0x2e, 0x29, 0x1a),
);
/// Dark glass.
const GLASS: Colors = (
    rgb(0x10, 0x18, 0x2b),
    rgb(0x1b, 0x3a, 0x52),
    rgb(0xd8, 0xfb, 0xff),
);

/// What to open.
pub struct Note {
    /// The text file.
    pub path: PathBuf,
    /// What the strip says.
    pub heading: String,
    /// Whether it's dark glass, not paper.
    pub glass: bool,
}

/// The open note. UI thread only.
struct Open {
    /// Its window.
    hwnd: HWND,
    /// The control that's typed in.
    edit: HWND,
    /// Who to tell once it has been written, and with which message.
    notify: (HWND, u32),
    /// What it is.
    note: Note,
    /// What the file says.
    saved: String,
    /// Whether the text couldn't be written.
    failed: bool,
    /// The monitor's height in pixels.
    scale: i32,
    /// The typed text's font and the strip's.
    fonts: (HFONT, HFONT),
    /// The paper, which Windows asks for by handle.
    paper: HBRUSH,
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: made by `open`, and nothing draws with them any more:
        // the window is being destroyed. If it fails they leak.
        unsafe {
            let _ = DeleteObject(self.fonts.0.into());
            let _ = DeleteObject(self.fonts.1.into());
            let _ = DeleteObject(self.paper.into());
        }
    }
}

thread_local! {
    /// The note, while it's open.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Runs `f` on the note if it's open.
fn with_open<T>(f: impl FnOnce(&mut Open) -> T) -> Option<T> {
    OPEN.with(|open| open.try_borrow_mut().ok()?.as_mut().map(f))
}

/// `size` thousandths of `scale`, in pixels.
fn px(size: i32, scale: i32) -> i32 {
    size.saturating_mul(scale) / THOUSAND
}

/// Opens `note` by `at`, inside `work` on a monitor `height` pixels tall,
/// instead of any open one. Whenever it has been written, it posts
/// `notify`'s message.
///
/// # Errors
///
/// Why it can't be opened, ready to log.
pub fn open(
    note: Note,
    at: (i32, i32),
    (work, height): (Rect, i32),
    notify: (HWND, u32),
) -> Result<(), String> {
    close();
    if with_open(|_| ()).is_some() {
        return Err("the open note can't be saved".to_owned());
    }
    let saved = crate::notes::read(&note.path)?;
    let scale = height.max(HEIGHT_MIN);
    let size = (px(NOTE.0, scale), px(NOTE.1, scale));
    // Over what was clicked, as far as there's room.
    let fit = |at: i32, size: i32, from: i32, to: i32| {
        let most = to.saturating_sub(size).max(from);
        at.saturating_sub(size / 2).clamp(from, most)
    };
    let left = fit(at.0, size.0, work.left, work.right);
    let top = fit(at.1, size.1, work.top, work.bottom);
    let place = (left, top, size.0, size.1);
    let hwnd = create(CLASS, place, None).map_err(|e| e.to_string())?;
    let (pad, strip) = (px(PAD, scale), px(STRIP, scale));
    let inside = (
        pad,
        strip.saturating_add(pad),
        size.0.saturating_sub(pad.saturating_mul(2)),
        size.1
            .saturating_sub(strip)
            .saturating_sub(pad.saturating_mul(2)),
    );
    let edit = create(w!("EDIT"), inside, Some(hwnd)).map_err(|error| {
        // SAFETY: our own window, made just now.
        let _ = unsafe { DestroyWindow(hwnd) };
        error.to_string()
    })?;
    let paper = colors(&note).0;
    let fonts = (font(px(TEXT.0, scale)), font(px(TEXT.1, scale)));
    let typed = fonts.0;
    // The control only breaks lines at both characters.
    let text = saved.replace("\r\n", "\n").replace('\n', "\r\n");
    let open = Open {
        hwnd,
        edit,
        notify,
        note,
        saved: text.clone(),
        failed: false,
        scale,
        fonts,
        // SAFETY: plain call; deleted with the note.
        paper: unsafe { CreateSolidBrush(colorref(paper)) },
    };
    OPEN.with(|cell| *cell.borrow_mut() = Some(open));
    show(hwnd, edit, typed, &text);
    Ok(())
}

/// Fills in the note's `text` in the font `typed`, and shows it.
fn show(hwnd: HWND, edit: HWND, typed: HFONT, text: &str) {
    let round = DWMWCP_ROUNDSMALL;
    // SAFETY: our own windows, a font that outlives them, and an
    // attribute of the size given. If a call fails, the note only looks
    // plainer; without its text, it would be saved as it is only once
    // it's changed.
    unsafe {
        let font = WPARAM(typed.0.expose_provenance());
        SendMessageW(edit, WM_SETFONT, Some(font), Some(LPARAM(0)));
        let most = Some(WPARAM(TEXT_MAX));
        SendMessageW(edit, EM_LIMITTEXT, most, Some(LPARAM(0)));
        let _ = SetWindowTextW(edit, &HSTRING::from(text));
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            u32::try_from(size_of_val(&round)).unwrap_or(0),
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    // What the control made of it is what counts as unchanged.
    let shown = read_text(edit);
    with_open(|open| open.saved = shown);
    take_focus(hwnd);
    // SAFETY: our own control. If it fails, it has to be clicked first.
    let _ = unsafe { SetFocus(Some(edit)) };
}

/// The colours `note` has.
fn colors(note: &Note) -> Colors {
    if note.glass { GLASS } else { PAPER }
}

/// Creates the note's window (no `parent`) or the control in it.
fn create(
    class: PCWSTR,
    (x, y, width, height): (i32, i32, i32, i32),
    parent: Option<HWND>,
) -> windows::core::Result<HWND> {
    let (extra, style) = if parent.is_some() {
        let lines = ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
        let lines = WINDOW_STYLE(u32::try_from(lines).unwrap_or(0));
        (WINDOW_EX_STYLE(0), WS_CHILD | WS_VISIBLE | lines)
    } else {
        // Not on the taskbar.
        (WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WS_POPUP | WS_CLIPCHILDREN)
    };
    // SAFETY: constant names, and a class that's fully initialised with
    // our own procedure. Registering it again fails harmlessly.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        if parent.is_none() {
            let own = WNDCLASSEXW {
                cbSize: struct_size::<WNDCLASSEXW>(),
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&raw const own);
        }
        CreateWindowExW(
            extra,
            class,
            w!(""),
            style,
            x,
            y,
            width,
            height,
            parent,
            None,
            Some(instance),
            None,
        )
    }
}

/// What's typed in the control `edit`.
fn read_text(edit: HWND) -> String {
    // SAFETY: our own control; the buffer has room for the text and the
    // null after it.
    unsafe {
        let units = GetWindowTextLengthW(edit).saturating_add(1);
        let mut buffer = vec![0_u16; usize::try_from(units).unwrap_or(0)];
        let read = usize::try_from(GetWindowTextW(edit, &mut buffer));
        let text = buffer.get(..read.unwrap_or(0)).unwrap_or_default();
        String::from_utf16_lossy(text)
    }
}

/// Writes the note if it was changed. Returns false if it can't be, which
/// the strip then says.
fn save() -> bool {
    let Some(edit) = with_open(|open| open.edit) else {
        return true;
    };
    let text = read_text(edit);
    let result = with_open(|open| {
        if open.saved == text {
            return Ok(None);
        }
        let written = crate::notes::write(&open.note.path, &text);
        open.failed = written.is_err();
        written.map(|()| {
            open.saved = text;
            Some(open.notify)
        })
    });
    match result {
        Some(Err(error)) => {
            log!("{error}");
            if let Some(hwnd) = with_open(|open| open.hwnd) {
                // SAFETY: our own window; failure skips one repaint.
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            false
        }
        Some(Ok(Some((hwnd, message)))) => {
            // SAFETY: plain values. If the controller is gone, so are the
            // books.
            let _ = unsafe {
                PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0))
            };
            true
        }
        _ => true,
    }
}

/// Saves the note and closes it, if one's open. It stays open if it can't
/// be saved, so that nothing's lost.
pub fn close() {
    let Some(hwnd) = with_open(|open| open.hwnd) else {
        return;
    };
    if save() {
        // SAFETY: our own window, on its own thread.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

/// Handles Esc and Ctrl+A typed in the note. Returns whether `msg` was one
/// of them.
pub fn is_key(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN
        || with_open(|open| open.edit) != Some(msg.hwnd)
    {
        return false;
    }
    let key = u16::try_from(msg.wParam.0).unwrap_or(0);
    // SAFETY: only reads the keyboard's state.
    let control = unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0;
    if key == VK_ESCAPE.0 {
        close();
    } else if key == VK_A.0 && control {
        let (from, to) = (Some(WPARAM(0)), Some(LPARAM(-1)));
        // SAFETY: our own control; plain values.
        unsafe { SendMessageW(msg.hwnd, EM_SETSEL, from, to) };
    } else {
        return false;
    }
    true
}

impl Open {
    /// Draws everything but the typed text.
    fn paint(&self, dc: HDC) {
        let (paper, strip, ink) = colors(&self.note);
        let mut whole = RECT::default();
        // SAFETY: our own window, and a rectangle to fill in.
        if unsafe { GetClientRect(self.hwnd, &raw mut whole) }.is_err() {
            return;
        }
        let top = RECT {
            bottom: px(STRIP, self.scale),
            ..whole
        };
        let pad = px(PAD, self.scale);
        let words = RECT {
            left: top.left.saturating_add(pad),
            right: top.right.saturating_sub(pad),
            ..top
        };
        let heading = if self.failed {
            "Can't be saved: copy your text"
        } else {
            &self.note.heading
        };
        // SAFETY: a DC that's being painted, rectangles and text that
        // outlive the calls, and brushes deleted after their use. A
        // failure only leaves something undrawn.
        unsafe {
            for (area, color) in [(whole, paper), (top, strip)] {
                let brush = CreateSolidBrush(colorref(color));
                FillRect(dc, &raw const area, brush);
                let _ = DeleteObject(brush.into());
            }
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, colorref(ink));
            let before = SelectObject(dc, self.fonts.1.into());
            for (align, text) in [(DT_LEFT, heading), (DT_RIGHT, "\u{d7}")] {
                let mut area = words;
                let mut text: Vec<u16> = text.encode_utf16().collect();
                let format = align | DT_SINGLELINE | DT_VCENTER;
                DrawTextW(dc, &mut text, &raw mut area, format);
            }
            SelectObject(dc, before);
        }
    }

    /// Whether client pixel (`x`, `y`) is on the strip's close mark.
    fn closes(&self, x: i32, y: i32) -> bool {
        let from = NOTE.0.saturating_sub(CLOSE);
        x >= px(from, self.scale) && y < px(STRIP, self.scale)
    }
}

/// The note's message handler.
extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    /// The half of a packed parameter that holds one number.
    const LOW: usize = 0xFFFF;
    match msg {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: our own window; `paint` is valid for both calls,
            // which are paired.
            unsafe {
                let dc = BeginPaint(hwnd, &raw mut paint);
                with_open(|open| open.paint(dc));
                let _ = EndPaint(hwnd, &raw const paint);
            }
        }
        WM_CTLCOLOREDIT => {
            let dc = HDC(std::ptr::with_exposed_provenance_mut(wparam.0));
            let brush = with_open(|open| {
                let (paper, _, ink) = colors(&open.note);
                // SAFETY: Windows passes the control's live DC.
                unsafe {
                    SetTextColor(dc, colorref(ink));
                    SetBkColor(dc, colorref(paper));
                }
                open.paper.0.expose_provenance()
            });
            if let Some(brush) = brush {
                return LRESULT(brush.cast_signed());
            }
            // SAFETY: passes the message on unchanged.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        WM_LBUTTONUP => {
            let at = lparam.0.cast_unsigned();
            let across = i32::try_from(at & LOW).unwrap_or(0);
            let down = i32::try_from((at >> 16) & LOW).unwrap_or(0);
            if with_open(|open| open.closes(across, down)) == Some(true) {
                close();
            }
        }
        WM_SETFOCUS => {
            if let Some(edit) = with_open(|open| open.edit) {
                // SAFETY: our own control.
                let _ = unsafe { SetFocus(Some(edit)) };
            }
        }
        // Something else was clicked. Posted, since the window is still
        // in the middle of losing the focus.
        WM_ACTIVATE if u32::try_from(wparam.0 & LOW) == Ok(WA_INACTIVE) => {
            // SAFETY: our own window; plain values.
            let _ = unsafe {
                PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))
            };
        }
        WM_CLOSE => close(),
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
