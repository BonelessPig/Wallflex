//! Reading text from the clipboard.

use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

/// The clipboard format for UTF-16 text (`CF_UNICODETEXT`).
const UNICODE_TEXT: u32 = 13;
/// Bytes in a UTF-16 unit.
const UNIT_BYTES: usize = 2;
/// Longest text read, in UTF-16 units; links are far shorter.
const MAX_TEXT: usize = 4_096;

/// The clipboard's text (at most [`MAX_TEXT`] units of it), opened on
/// behalf of the window `owner`. `None` if it holds no text or another
/// program is using it.
pub fn text(owner: HWND) -> Option<String> {
    // SAFETY: plain call; closed below whenever it succeeds.
    unsafe { OpenClipboard(Some(owner)) }.ok()?;
    let text = read();
    // SAFETY: opened above. Failing would mean it's already closed.
    let _ = unsafe { CloseClipboard() };
    text
}

/// Reads the text from the open clipboard.
fn read() -> Option<String> {
    // SAFETY: the clipboard is open. The memory stays the clipboard's,
    // and is valid until it's closed.
    let memory = HGLOBAL(unsafe { GetClipboardData(UNICODE_TEXT) }.ok()?.0);
    // SAFETY: a live memory handle; unlocked below.
    let start = unsafe { GlobalLock(memory) }.cast::<u16>();
    if start.is_null() {
        return None;
    }
    // SAFETY: as above.
    let bytes = unsafe { GlobalSize(memory) };
    let units = (bytes / UNIT_BYTES).min(MAX_TEXT);
    // SAFETY: the locked block holds at least `units` UTF-16 units, is
    // aligned for them, and nothing changes it while it's locked.
    let text = unsafe { std::slice::from_raw_parts(start, units) };
    let end = text.iter().position(|&c| c == 0).unwrap_or(units);
    let text = text.get(..end).map(String::from_utf16_lossy);
    // SAFETY: locked above. Its "error" only says the lock count is 0.
    let _ = unsafe { GlobalUnlock(memory) };
    text
}
