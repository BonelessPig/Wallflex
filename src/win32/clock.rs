//! The PC's local time, for the clock widget.

use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_ITIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::PCWSTR;

use crate::widgets::Time;

/// The local time now.
pub fn now() -> Time {
    // SAFETY: GetLocalTime takes nothing and only returns a value.
    let now = unsafe { GetLocalTime() };
    let part = |value: u16| u8::try_from(value).unwrap_or(0);
    Time {
        hour: part(now.wHour),
        minute: part(now.wMinute),
        second: part(now.wSecond),
        twelve: counts_to_12(),
    }
}

/// Whether Windows is set to show times with AM and PM.
fn counts_to_12() -> bool {
    let mut answer = [0_u16; 2];
    // SAFETY: a null name means the user's own settings, and Windows
    // writes no more than the buffer it's given the length of.
    let length = unsafe {
        GetLocaleInfoEx(PCWSTR::null(), LOCALE_ITIME, Some(&mut answer))
    };
    // One digit and the end: 0 for 12 hours, 1 for 24.
    length > 0 && answer[0] == u16::from(b'0')
}
