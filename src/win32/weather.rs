//! Fetches the forecast, a thread at a time, each only as long as that
//! takes. Nothing runs in between: the sensor tick asks whether it's due.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
use windows::Foundation::TimeSpan;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::http;
use crate::log;
use crate::weather::{self, Place, Report, Settings, Units};

/// Stack size for the thread.
const THREAD_STACK: usize = 512 * 1024;
/// How long a forecast is good for.
const EVERY: Duration = Duration::from_secs(30 * 60);
/// How soon to try again after it failed.
const RETRY: Duration = Duration::from_secs(3 * 60);
/// The oldest position from Windows that will do, in its units of 100 ns:
/// an hour.
const POSITION_AGE: i64 = 36_000_000_000;
/// How long to wait for a position, likewise: 20 seconds.
const POSITION_WAIT: i64 = 200_000_000;
/// The answer to a good request.
const HTTP_OK: u32 = 200;

/// Where a thread leaves its answer.
type Answer = Arc<Mutex<Option<Report>>>;

/// Gets the forecast when it's due.
#[derive(Default)]
pub struct Fetcher {
    /// What it was last asked for.
    asked: Option<(Settings, Units)>,
    /// The thread's answer, while one is at it.
    answer: Option<Answer>,
    /// When to ask again; `None` for now.
    due: Option<Instant>,
}

impl Fetcher {
    /// Fetches the forecast for `settings`, measured in `units`, if it's
    /// time for a new one. `message` is posted to `notify` when it's here;
    /// collect it with [`Fetcher::take`]. Returns whether it's for
    /// somewhere else than before.
    pub fn keep_fresh(
        &mut self,
        (settings, units): (&Settings, Units),
        (notify, message): (HWND, u32),
    ) -> bool {
        let now = Instant::now();
        let wanted = (settings.clone(), units);
        let changed = self.asked.as_ref() != Some(&wanted);
        if changed {
            // An answer that's still on its way isn't wanted any more.
            self.answer = None;
            self.due = None;
            self.asked = Some(wanted);
        }
        let due = self.due.is_none_or(|due| now >= due);
        if self.answer.is_some() || !due {
            return changed;
        }
        self.due = now.checked_add(RETRY);
        let answer = Answer::default();
        let theirs = Arc::clone(&answer);
        let place = settings.place.clone();
        let notify = notify.0.expose_provenance();
        let started = thread::Builder::new()
            .name("weather".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let report = fetch(&place, units);
                if let Ok(mut slot) = theirs.lock() {
                    *slot = Some(report);
                }
                let hwnd = HWND(std::ptr::with_exposed_provenance_mut(notify));
                // SAFETY: posting to a window that's gone just fails.
                let _ = unsafe {
                    PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0))
                };
            });
        match started {
            Ok(_) => self.answer = Some(answer),
            Err(error) => log!("can't start the weather thread: {error}"),
        }
        changed
    }

    /// The answer, if it's here.
    pub fn take(&mut self) -> Option<Report> {
        let report = self.answer.as_ref()?.lock().ok()?.take()?;
        self.answer = None;
        let good = matches!(report, Report::Ready(_));
        let wait = if good { EVERY } else { RETRY };
        self.due = Instant::now().checked_add(wait);
        Some(report)
    }
}

/// Gets the forecast. What goes wrong is logged, without saying where the
/// PC is.
fn fetch(place: &Place, units: Units) -> Report {
    let spot = match place {
        Place::At(_, latitude, longitude) => (*latitude, *longitude),
        Place::Here => match position() {
            Ok(Some(spot)) => spot,
            Ok(None) => {
                log!("weather: Windows' location is off for desktop apps");
                return Report::NoLocation;
            }
            Err(error) => {
                log!("weather: no location: {}", error.message());
                return Report::NoLocation;
            }
        },
    };
    let path = weather::path(spot, units);
    let forecast = http::request("GET", weather::HOST, &path, "", &[])
        .and_then(|answer| match answer.status {
            HTTP_OK => weather::parse(&answer.body),
            status => Err(format!("the service answered {status}")),
        });
    match forecast {
        Ok(forecast) => Report::Ready(Box::new(forecast)),
        Err(error) => {
            log!("weather: {error}");
            Report::Offline
        }
    }
}

/// Where the PC is, by Windows' location service; `None` if it may not be
/// asked.
fn position() -> windows::core::Result<Option<(f64, f64)>> {
    // SAFETY: once per thread, before any WinRT call. It stays set up
    // until the thread ends, which is soon.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let access = Geolocator::RequestAccessAsync()?.join()?;
    if access != GeolocationAccessStatus::Allowed {
        return Ok(None);
    }
    let span = |ticks| TimeSpan { Duration: ticks };
    let found = Geolocator::new()?
        .GetGeopositionAsyncWithAgeAndTimeout(
            span(POSITION_AGE),
            span(POSITION_WAIT),
        )?
        .join()?;
    let point = found.Coordinate()?.Point()?.Position()?;
    Ok(Some((point.Latitude, point.Longitude)))
}
