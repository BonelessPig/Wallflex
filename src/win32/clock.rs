//! The PC's local time, for the clock widget, and what its region
//! measures in.

use windows::Win32::Globalization::{
    GetLocaleInfoEx, LOCALE_IMEASURE, LOCALE_ITIME,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::PCWSTR;

use crate::weather::Units;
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
    // 0 for 12 hours, 1 for 24.
    region_digit(LOCALE_ITIME) == Some(b'0')
}

/// What Windows' region measures in.
pub fn units() -> Units {
    // 0 for metric, 1 for the US.
    if region_digit(LOCALE_IMEASURE) == Some(b'1') {
        Units::Fahrenheit
    } else {
        Units::Celsius
    }
}

/// One of the user's region settings that's a single digit.
fn region_digit(setting: u32) -> Option<u8> {
    let mut answer = [0_u16; 2];
    // SAFETY: a null name means the user's own settings, and Windows
    // writes no more than the buffer it's given the length of.
    let length =
        unsafe { GetLocaleInfoEx(PCWSTR::null(), setting, Some(&mut answer)) };
    // One digit and the end.
    let digit = answer.first().filter(|_| length > 0)?;
    u8::try_from(*digit).ok()
}
