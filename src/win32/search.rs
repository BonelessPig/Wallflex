//! The little box over the TV to type a search in. The widgets are
//! behind the desktop icons, where nothing can be typed, so this is an
//! ordinary window: it closes once something else is clicked.

use std::cell::RefCell;

use windows::Win32::Foundation::{
    COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW,
    CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect, HBRUSH,
    HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, SetFocus, VK_ESCAPE, VK_MENU,
    VK_RETURN, keybd_event,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL,
    GetClientRect, GetWindowTextLengthW, GetWindowTextW, IDC_ARROW,
    LoadCursorW, MSG, PostMessageW, RegisterClassExW, SW_SHOW, SendMessageW,
    SetForegroundWindow, ShowWindow, WA_INACTIVE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_ACTIVATE, WM_CLOSE, WM_CTLCOLOREDIT, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONUP, WM_PAINT, WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::struct_size;
use crate::canvas::mix;
use crate::color::Rgb;
use crate::geometry::Rect;

/// The box's window class.
const CLASS: PCWSTR = w!("WallflexSearch");
/// Smallest and largest video width the box is sized to, in pixels.
const SIZED_TO: (i32, i32) = (500, 1_000);
/// Sizes below are in thousandths of that width.
const THOUSAND: i32 = 1_000;
/// The box's width and height.
const BOX: (i32, i32) = (720, 200);
/// The gap below it, to the bottom of the screen.
const GAP: i32 = 45;
/// The room round what's in it.
const PAD: i32 = 32;
/// The heading's top and height.
const HEADING: (i32, i32) = (24, 40);
/// The text's frame: top and height; the button matches it.
const FIELD: (i32, i32) = (88, 78);
/// The button's width.
const BUTTON: i32 = 120;
/// The room between the frame and its text.
const INSET: i32 = 18;
/// The text's height, typed and in the heading.
const TEXT: (i32, i32) = (34, 27);
/// How much taller than its letters the typed text's control is, in
/// eighths.
const LINE: i32 = 10;
/// Eighths in a whole.
const EIGHTHS: i32 = 8;
/// Semi-bold.
const FONT_WEIGHT: i32 = 500;
/// Most characters: enough for any link.
const TEXT_MAX: usize = 1_000;
/// Limits how much can be typed (`EM_LIMITTEXT`).
const EM_LIMITTEXT: u32 = 0x00C5;
/// The box's background, the field's, and its text's colour.
const COLORS: (Rgb, Rgb, Rgb) = (
    Rgb {
        r: 0x1c,
        g: 0x1f,
        b: 0x26,
    },
    Rgb {
        r: 0x0e,
        g: 0x10,
        b: 0x14,
    },
    Rgb {
        r: 0xf2,
        g: 0xf2,
        b: 0xf2,
    },
);

/// The open box. UI thread only.
struct Search {
    /// Its window.
    hwnd: HWND,
    /// The control that's typed in.
    edit: HWND,
    /// Who to tell, and with which message.
    notify: (HWND, u32),
    /// The highlights' colour.
    accent: Rgb,
    /// Pixels per thousandth, times a thousand.
    scale: i32,
    /// The typed text's font and the heading's.
    fonts: (HFONT, HFONT),
    /// The field's background, which Windows asks for by handle.
    field: HBRUSH,
}

impl Drop for Search {
    fn drop(&mut self) {
        // SAFETY: made by `open`, and nothing draws with them any more:
        // the window is being destroyed. If it fails they leak.
        unsafe {
            let _ = DeleteObject(self.fonts.0.into());
            let _ = DeleteObject(self.fonts.1.into());
            let _ = DeleteObject(self.field.into());
        }
    }
}

thread_local! {
    /// The box, while it's open.
    static OPEN: RefCell<Option<Search>> = const { RefCell::new(None) };
    /// What was asked for last, until it's taken.
    static ASKED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// `size` thousandths, in pixels.
fn px(size: i32, scale: i32) -> i32 {
    size.saturating_mul(scale) / THOUSAND
}

/// Opens the box over the lower part of `video` (desktop pixels),
/// instead of any open one. When something is asked for, it posts
/// `notify`'s message, for [`take`].
///
/// # Errors
///
/// The Win32 error that stopped it.
pub fn open(
    video: Rect,
    accent: Rgb,
    notify: (HWND, u32),
) -> windows::core::Result<()> {
    close();
    let scale = video.width().clamp(SIZED_TO.0, SIZED_TO.1);
    let size = (px(BOX.0, scale), px(BOX.1, scale));
    let left = video.center().x.saturating_sub(size.0 / 2);
    let top = video
        .bottom
        .saturating_sub(px(GAP, scale))
        .saturating_sub(size.1);
    let hwnd = create(CLASS, (left, top, size.0, size.1), None)?;
    let line = px(TEXT.0.saturating_mul(LINE), scale) / EIGHTHS;
    let field = px(FIELD.1, scale);
    let place = (
        px(PAD.saturating_add(INSET), scale),
        px(FIELD.0, scale).saturating_add(field.saturating_sub(line) / 2),
        px(field_width().saturating_sub(INSET.saturating_mul(2)), scale),
        line,
    );
    let edit = create(w!("EDIT"), place, Some(hwnd)).inspect_err(|_| {
        // SAFETY: our own window, made just now.
        let _ = unsafe { DestroyWindow(hwnd) };
    })?;
    let search = Search {
        hwnd,
        edit,
        notify,
        accent,
        scale,
        fonts: (font(px(TEXT.0, scale)), font(px(TEXT.1, scale))),
        // SAFETY: plain call; deleted with the box.
        field: unsafe { CreateSolidBrush(colorref(COLORS.1)) },
    };
    let typed = search.fonts.0;
    let round = DWMWCP_ROUND;
    OPEN.with(|open| *open.borrow_mut() = Some(search));
    // SAFETY: our own windows, a font that outlives them, and an
    // attribute of the size given. If a call fails, the box only looks
    // plainer.
    unsafe {
        let font = WPARAM(typed.0.expose_provenance());
        SendMessageW(edit, WM_SETFONT, Some(font), Some(LPARAM(0)));
        let most = Some(WPARAM(TEXT_MAX));
        SendMessageW(edit, EM_LIMITTEXT, most, Some(LPARAM(0)));
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            u32::try_from(size_of_val(&round)).unwrap_or(0),
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    take_focus(hwnd);
    // SAFETY: our own control. If it fails, it has to be clicked first.
    let _ = unsafe { SetFocus(Some(edit)) };
    Ok(())
}

/// Brings `hwnd`, one of our own windows, to the front. If Windows
/// refuses, it has to be clicked first.
pub(super) fn take_focus(hwnd: HWND) {
    // SAFETY: plain values and our own window. Windows only lets the
    // program that got the last input take the focus; tapping Alt lifts
    // that.
    unsafe {
        let alt = u8::try_from(VK_MENU.0).unwrap_or_default();
        keybd_event(alt, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(alt, 0, KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// The field's width, in thousandths.
fn field_width() -> i32 {
    // Pad, field, half a pad, button, pad.
    let rest = PAD.saturating_mul(5) / 2;
    BOX.0.saturating_sub(rest).saturating_sub(BUTTON)
}

/// Creates the box (no `parent`) or the control in it.
fn create(
    class: PCWSTR,
    (x, y, width, height): (i32, i32, i32, i32),
    parent: Option<HWND>,
) -> windows::core::Result<HWND> {
    let (extra, style) = if parent.is_some() {
        let scrolls = u32::try_from(ES_AUTOHSCROLL).unwrap_or(0);
        let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(scrolls);
        (WINDOW_EX_STYLE(0), style)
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

/// The widgets' font, `height` pixels tall. Null (the system's own) if
/// it can't be made.
pub(super) fn font(height: i32) -> HFONT {
    // SAFETY: plain values and a constant face name.
    unsafe {
        CreateFontW(
            height.saturating_neg(),
            0,
            0,
            0,
            FONT_WEIGHT,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Bahnschrift"),
        )
    }
}

/// Closes the box if it's open.
pub fn close() {
    let hwnd = with_open(|search| search.hwnd);
    if let Some(hwnd) = hwnd {
        // SAFETY: our own window, on its own thread.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

/// What was asked for, once.
pub fn take() -> Option<String> {
    ASKED.with(|asked| asked.try_borrow_mut().ok()?.take())
}

/// Handles Enter and Esc typed in the box. Returns whether `msg` was
/// one of them.
pub fn is_key(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN
        || with_open(|search| search.edit) != Some(msg.hwnd)
    {
        return false;
    }
    let key = u16::try_from(msg.wParam.0).unwrap_or(0);
    if key == VK_RETURN.0 {
        submit();
    } else if key == VK_ESCAPE.0 {
        close();
    } else {
        return false;
    }
    true
}

/// Runs `f` on the box if it's open.
fn with_open<T>(f: impl FnOnce(&Search) -> T) -> Option<T> {
    OPEN.with(|open| open.try_borrow().ok()?.as_ref().map(f))
}

/// Passes on what was typed and closes the box. Does nothing while it's
/// empty.
fn submit() {
    let Some((edit, (notify, message))) =
        with_open(|search| (search.edit, search.notify))
    else {
        return;
    };
    // SAFETY: our own control; the buffer has room for the text and the
    // null after it.
    let text = unsafe {
        let units = GetWindowTextLengthW(edit).saturating_add(1);
        let mut buffer = vec![0_u16; usize::try_from(units).unwrap_or(0)];
        let read = usize::try_from(GetWindowTextW(edit, &mut buffer));
        let text = buffer.get(..read.unwrap_or(0)).unwrap_or_default();
        String::from_utf16_lossy(text)
    };
    if text.trim().is_empty() {
        return;
    }
    ASKED.with(|asked| {
        if let Ok(mut asked) = asked.try_borrow_mut() {
            *asked = Some(text);
        }
    });
    close();
    // SAFETY: plain values. If the controller is gone, so is the TV.
    let _ =
        unsafe { PostMessageW(Some(notify), message, WPARAM(0), LPARAM(0)) };
}

/// A colour as GDI wants it.
pub(super) fn colorref(color: Rgb) -> COLORREF {
    COLORREF(color.to_colorref())
}

impl Search {
    /// The frame round the text, and the button, in client pixels.
    fn parts(&self) -> (RECT, RECT) {
        let at = |left: i32, width: i32| RECT {
            left: px(left, self.scale),
            top: px(FIELD.0, self.scale),
            right: px(left.saturating_add(width), self.scale),
            bottom: px(FIELD.0.saturating_add(FIELD.1), self.scale),
        };
        let button = BOX.0.saturating_sub(PAD).saturating_sub(BUTTON);
        (at(PAD, field_width()), at(button, BUTTON))
    }

    /// Draws everything but the typed text.
    fn paint(&self, dc: HDC) {
        let mut whole = RECT::default();
        let (field, button) = self.parts();
        let heading = RECT {
            top: px(HEADING.0, self.scale),
            bottom: px(HEADING.0.saturating_add(HEADING.1), self.scale),
            right: button.right,
            ..field
        };
        let edge = mix(self.accent, COLORS.0, 0.5);
        // SAFETY: our own window, a DC that's being painted, rectangles
        // and text that outlive the calls, and brushes deleted after
        // their use. A failure only leaves something undrawn.
        unsafe {
            if GetClientRect(self.hwnd, &raw mut whole).is_err() {
                return;
            }
            for (area, color, filled) in [
                (whole, COLORS.0, true),
                (whole, edge, false),
                (field, COLORS.1, true),
                (field, self.accent, false),
                (button, self.accent, true),
            ] {
                let brush = CreateSolidBrush(colorref(color));
                if filled {
                    FillRect(dc, &raw const area, brush);
                } else {
                    FrameRect(dc, &raw const area, brush);
                }
                let _ = DeleteObject(brush.into());
            }
            SetBkMode(dc, TRANSPARENT);
            let before = SelectObject(dc, self.fonts.1.into());
            for (area, color, align, text) in [
                (heading, COLORS.2, DT_LEFT, "Search YouTube or paste a link"),
                (button, COLORS.1, DT_CENTER, "Go"),
            ] {
                let mut area = area;
                let mut text: Vec<u16> = text.encode_utf16().collect();
                SetTextColor(dc, colorref(color));
                let format = align | DT_SINGLELINE | DT_VCENTER;
                DrawTextW(dc, &mut text, &raw mut area, format);
            }
            SelectObject(dc, before);
        }
    }
}

/// The box's message handler.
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
                with_open(|search| search.paint(dc));
                let _ = EndPaint(hwnd, &raw const paint);
            }
        }
        WM_CTLCOLOREDIT => {
            let dc = HDC(std::ptr::with_exposed_provenance_mut(wparam.0));
            // SAFETY: Windows passes the control's live DC.
            unsafe {
                SetTextColor(dc, colorref(COLORS.2));
                SetBkColor(dc, colorref(COLORS.1));
            }
            let brush = with_open(|search| search.field.0.expose_provenance());
            return LRESULT(brush.unwrap_or(0).cast_signed());
        }
        WM_LBUTTONUP => {
            let at = lparam.0.cast_unsigned();
            let across = i32::try_from(at & LOW).unwrap_or(0);
            let down = i32::try_from((at >> 16) & LOW).unwrap_or(0);
            let on_button = with_open(|search| {
                let button = search.parts().1;
                (button.left..button.right).contains(&across)
                    && (button.top..button.bottom).contains(&down)
            });
            if on_button == Some(true) {
                submit();
            }
        }
        WM_SETFOCUS => {
            if let Some(edit) = with_open(|search| search.edit) {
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
        WM_CLOSE => {
            // SAFETY: our own window, on its own thread.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        WM_DESTROY => {
            // Out of the cell first: nothing may run while it's borrowed.
            let gone = OPEN.with(|open| {
                let mut open = open.try_borrow_mut().ok()?;
                open.take_if(|search| search.hwnd == hwnd)
            });
            drop(gone);
        }
        // SAFETY: passes the message on unchanged.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}
