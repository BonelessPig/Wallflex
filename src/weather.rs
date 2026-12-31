//! The weather: where it's for, reading the forecast service's answer
//! (Open-Meteo, which needs no key), and what the sky's called. Fetching
//! it is `crate::win32::weather`'s.

use std::fmt::Write as _;

use serde::Deserialize;

/// The forecast service.
pub const HOST: &str = "api.open-meteo.com";
/// The days after today that are shown.
pub const DAYS_AHEAD: usize = 5;
/// Most letters shown of a place's name.
const NAME_MAX: usize = 40;
/// The months, for a date in words.
const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];
/// The days of the week, as [`Date::weekday`] numbers them.
const WEEKDAYS: [&str; 7] = [
    "SUNDAY",
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
];
/// How far each month moves the weekday on.
const MONTH_SHIFTS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];

/// What to measure in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    /// Fahrenheit and miles.
    Fahrenheit,
    /// Celsius and kilometres.
    Celsius,
}

impl Units {
    /// How the service calls the temperature's and the wind's units.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Fahrenheit => ("fahrenheit", "mph"),
            Self::Celsius => ("celsius", "kmh"),
        }
    }

    /// The wind's unit, as shown.
    pub fn speed(self) -> &'static str {
        match self {
            Self::Fahrenheit => "MPH",
            Self::Celsius => "KM/H",
        }
    }
}

/// Where the weather is for.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Place {
    /// Where the PC is, as Windows' own location service has it.
    #[default]
    Here,
    /// A chosen place: its name, latitude and longitude.
    At(String, f64, f64),
}

/// The config's `[weather]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Where it's for.
    pub place: Place,
    /// What to measure in; `None` goes by Windows' region.
    pub units: Option<Units>,
}

/// What the sky's doing, as drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    /// Clear, or nearly.
    Clear,
    /// Some clouds.
    Partly,
    /// Only clouds.
    Cloudy,
    /// Fog.
    Fog,
    /// Drizzle, rain or showers.
    Rain,
    /// Snow, or freezing rain.
    Snow,
    /// Thunder.
    Storm,
}

impl Sky {
    /// Reads the service's weather code (WMO 4677), with what to call it.
    fn of(code: u8) -> (Self, &'static str) {
        match code {
            0 => (Self::Clear, "Clear"),
            1 => (Self::Clear, "Mostly clear"),
            2 => (Self::Partly, "Partly cloudy"),
            45 | 48 => (Self::Fog, "Fog"),
            51..=55 => (Self::Rain, "Drizzle"),
            56 | 57 | 66 | 67 => (Self::Snow, "Freezing rain"),
            61 => (Self::Rain, "Light rain"),
            63 => (Self::Rain, "Rain"),
            65 => (Self::Rain, "Heavy rain"),
            71 => (Self::Snow, "Light snow"),
            73 | 77 => (Self::Snow, "Snow"),
            75 => (Self::Snow, "Heavy snow"),
            80..=82 => (Self::Rain, "Showers"),
            85 | 86 => (Self::Snow, "Snow showers"),
            95..=99 => (Self::Storm, "Thunderstorms"),
            // 3, and anything new.
            _ => (Self::Cloudy, "Cloudy"),
        }
    }

    /// The newspaper's headline for a day like this.
    pub fn headline(self) -> &'static str {
        match self {
            Self::Clear => "CLEAR SKIES TODAY",
            Self::Partly => "SUN AND CLOUD TODAY",
            Self::Cloudy => "GREY SKIES TODAY",
            Self::Fog => "FOG ROLLS IN",
            Self::Rain => "RAIN EXPECTED",
            Self::Snow => "SNOW ON THE WAY",
            Self::Storm => "STORMS AHEAD",
        }
    }
}

/// A day of the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    /// The year.
    year: i32,
    /// The month, from 1.
    month: usize,
    /// The day, from 1.
    day: i32,
}

impl Date {
    /// Reads `2026-12-31`, or the start of `2026-12-31T05:00`.
    fn parse(text: &str) -> Option<Self> {
        let date = text.split('T').next()?;
        let mut parts = date.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        let fits = (1..=12).contains(&month) && (1..=31).contains(&day);
        (fits && (1..=9_999).contains(&year)).then_some(Self {
            year,
            month,
            day,
        })
    }

    /// Its day of the week, in capitals (Sakamoto's method).
    pub fn weekday(self) -> &'static str {
        let shift = self
            .month
            .checked_sub(1)
            .and_then(|at| MONTH_SHIFTS.get(at))
            .copied()
            .unwrap_or(0);
        // January and February count with the year before.
        let year = self.year.saturating_sub(i32::from(self.month < 3));
        let leaps = [4, -100, 400]
            .into_iter()
            .filter_map(|every| year.checked_div(every));
        let days = leaps
            .chain([year, shift, self.day])
            .fold(0_i32, i32::saturating_add);
        usize::try_from(days.rem_euclid(7))
            .ok()
            .and_then(|at| WEEKDAYS.get(at))
            .copied()
            .unwrap_or_default()
    }

    /// Its day of the week in three letters.
    pub fn short_weekday(self) -> &'static str {
        self.weekday().get(..3).unwrap_or_default()
    }

    /// All of it: `THURSDAY, DECEMBER 31, 2026`.
    pub fn words(self) -> String {
        let month = self.month.checked_sub(1).and_then(|at| MONTHS.get(at));
        let month = month.copied().unwrap_or_default();
        format!("{}, {month} {}, {}", self.weekday(), self.day, self.year)
    }
}

/// A time of day: hour and minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock(u8, u8);

impl Clock {
    /// Reads the end of `2026-12-31T05:00`.
    fn parse(text: &str) -> Option<Self> {
        let (hour, minute) = text.split_once('T')?.1.split_once(':')?;
        let time = Self(hour.parse().ok()?, minute.parse().ok()?);
        (time.0 < 24 && time.1 < 60).then_some(time)
    }

    /// In words, with AM or PM if times are shown in `twelve` hours.
    pub fn words(self, twelve: bool) -> String {
        let Self(hour, minute) = self;
        if !twelve {
            return format!("{hour:02}:{minute:02}");
        }
        let half = if hour < 12 { "AM" } else { "PM" };
        let hour = match hour.checked_rem(12) {
            None | Some(0) => 12,
            Some(hour) => hour,
        };
        format!("{hour}:{minute:02} {half}")
    }
}

/// One day's forecast.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// Which day.
    pub date: Date,
    /// The sky.
    pub sky: Sky,
    /// The highest temperature.
    pub high: f64,
    /// The lowest.
    pub low: f64,
    /// The chance of rain or snow (%), if known.
    pub rain: Option<f64>,
}

/// The weather now, and the days to come.
#[derive(Clone, Debug, PartialEq)]
pub struct Forecast {
    /// The temperature.
    pub temp: f64,
    /// What it feels like.
    pub feels: f64,
    /// The humidity (%).
    pub humidity: f64,
    /// The wind's speed.
    pub wind: f64,
    /// The sky.
    pub sky: Sky,
    /// The sky in words.
    pub words: &'static str,
    /// Whether it's dark there.
    pub night: bool,
    /// When this was so, in the place's own time.
    pub as_of: Clock,
    /// When the sun sets today, where it does.
    pub sunset: Option<Clock>,
    /// Today.
    pub today: Day,
    /// The days after that.
    pub ahead: Vec<Day>,
}

/// What's known of the weather.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Report {
    /// Nothing yet.
    #[default]
    Waiting,
    /// Windows doesn't say where the PC is.
    NoLocation,
    /// The service couldn't be reached.
    Offline,
    /// This.
    Ready(Box<Forecast>),
}

/// What the widgets show.
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    /// The weather.
    pub report: Report,
    /// The place's name; empty for where the PC is.
    pub place: String,
    /// What it's measured in.
    pub units: Units,
}

impl Default for Weather {
    fn default() -> Self {
        Self {
            report: Report::Waiting,
            place: String::new(),
            units: Units::Celsius,
        }
    }
}

impl Weather {
    /// Takes a new report. Losing touch leaves an earlier forecast.
    pub fn take(&mut self, report: Report) {
        let known = matches!(self.report, Report::Ready(_));
        if !known || matches!(report, Report::Ready(_)) {
            self.report = report;
        }
    }

    /// The forecast, if there's one.
    pub fn forecast(&self) -> Option<&Forecast> {
        match &self.report {
            Report::Ready(forecast) => Some(forecast),
            _ => None,
        }
    }

    /// What to show while there's no forecast.
    pub fn excuse(&self) -> (&'static str, &'static str) {
        match self.report {
            Report::NoLocation => {
                ("WHERE ARE YOU?", "Choose a place in Settings")
            }
            Report::Offline => ("NO FORECAST", "Trying again in a moment"),
            _ => ("ONE MOMENT", "Fetching the forecast"),
        }
    }

    /// Sample weather, for previews.
    pub fn sample() -> Self {
        let date = |day| Date {
            year: 2026,
            month: 6,
            day,
        };
        let day = |on, sky, high, low, rain| Day {
            date: date(on),
            sky,
            high,
            low,
            rain: Some(rain),
        };
        Self {
            report: Report::Ready(Box::new(Forecast {
                temp: 72.0,
                feels: 74.0,
                humidity: 48.0,
                wind: 7.0,
                sky: Sky::Partly,
                words: "Partly cloudy",
                night: false,
                as_of: Clock(9, 30),
                sunset: Some(Clock(20, 31)),
                today: day(12, Sky::Partly, 78.0, 61.0, 10.0),
                ahead: vec![
                    day(13, Sky::Clear, 81.0, 63.0, 0.0),
                    day(14, Sky::Cloudy, 75.0, 60.0, 25.0),
                    day(15, Sky::Rain, 68.0, 57.0, 80.0),
                    day(16, Sky::Storm, 70.0, 58.0, 65.0),
                    day(17, Sky::Clear, 77.0, 59.0, 5.0),
                ],
            })),
            place: "Springfield".to_owned(),
            units: Units::Fahrenheit,
        }
    }
}

/// A temperature in words: `72°`.
pub fn degrees(value: f64) -> String {
    format!("{}\u{b0}", whole(value))
}

/// `value` rounded, never as `-0`.
pub fn whole(value: f64) -> String {
    format!("{:.0}", value.round() + 0.0)
}

/// Checks a place's name: something to show, in one line.
///
/// # Errors
///
/// What's wrong with it.
pub fn check_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    let bad = name.is_empty()
        || name.chars().count() > NAME_MAX
        || name.chars().any(char::is_control);
    if bad {
        return Err(format!(
            "place must be a name of up to {NAME_MAX} letters"
        ));
    }
    Ok(name.to_owned())
}

/// The address, without its host, that answers with the forecast for a
/// latitude and longitude. They're rounded to about a kilometre: the
/// service needn't know the house.
pub fn path((latitude, longitude): (f64, f64), units: Units) -> String {
    let (temperature, wind) = units.names();
    let mut path = String::from("/v1/forecast?timezone=auto");
    let days = DAYS_AHEAD.saturating_add(1);
    // Writing to a String can't fail.
    let _ = write!(
        path,
        "&latitude={latitude:.2}&longitude={longitude:.2}\
         &forecast_days={days}&temperature_unit={temperature}\
         &wind_speed_unit={wind}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,\
         weather_code,wind_speed_10m,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,\
         precipitation_probability_max,sunset"
    );
    path
}

/// The service's answer, the parts that are used.
#[derive(Deserialize)]
struct RawAnswer {
    /// The weather now.
    current: RawNow,
    /// The days, a list for each thing.
    daily: RawDays,
}

/// The weather now, as answered.
#[derive(Deserialize)]
struct RawNow {
    /// When, there.
    time: String,
    /// The temperature.
    temperature_2m: f64,
    /// What it feels like.
    apparent_temperature: f64,
    /// The humidity.
    relative_humidity_2m: f64,
    /// The sky.
    weather_code: u8,
    /// The wind.
    wind_speed_10m: f64,
    /// 1 by day.
    is_day: u8,
}

/// The days, as answered. The last ones may lack a value.
#[derive(Deserialize)]
struct RawDays {
    /// Which days.
    time: Vec<String>,
    /// Their skies.
    weather_code: Vec<Option<u8>>,
    /// Their highest temperatures.
    temperature_2m_max: Vec<Option<f64>>,
    /// Their lowest.
    temperature_2m_min: Vec<Option<f64>>,
    /// Their chances of rain.
    precipitation_probability_max: Vec<Option<f64>>,
    /// When the sun sets.
    sunset: Vec<Option<String>>,
}

impl RawDays {
    /// Day `at`, if it's all there.
    fn day(&self, at: usize) -> Option<Day> {
        let rain = &self.precipitation_probability_max;
        Some(Day {
            date: Date::parse(self.time.get(at)?)?,
            sky: Sky::of((*self.weather_code.get(at)?)?).0,
            high: (*self.temperature_2m_max.get(at)?)?,
            low: (*self.temperature_2m_min.get(at)?)?,
            rain: rain.get(at).copied().flatten(),
        })
    }
}

/// Reads the service's answer.
///
/// # Errors
///
/// What's wrong with it, for the log.
pub fn parse(body: &[u8]) -> Result<Forecast, String> {
    let raw: RawAnswer =
        serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let RawAnswer { current, daily } = raw;
    let today = daily.day(0).ok_or("there's nothing for today")?;
    let as_of = Clock::parse(&current.time).ok_or("there's no time")?;
    let (sky, words) = Sky::of(current.weather_code);
    let sunset = daily.sunset.first().and_then(Option::as_deref);
    Ok(Forecast {
        temp: current.temperature_2m,
        feels: current.apparent_temperature,
        humidity: current.relative_humidity_2m,
        wind: current.wind_speed_10m,
        sky,
        words,
        night: current.is_day == 0,
        as_of,
        sunset: sunset.and_then(Clock::parse),
        today,
        ahead: (1..=DAYS_AHEAD).filter_map(|at| daily.day(at)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Clock, Date, Report, Sky, Units, Weather, check_name, degrees, parse,
        path,
    };

    /// An answer as the service gives it, for two days, the second one
    /// without all its values.
    const ANSWER: &str = r#"{"latitude":51.51,"longitude":-0.13,
        "current":{"time":"2026-12-31T05:00","interval":900,
        "temperature_2m":39.4,"apparent_temperature":32.6,
        "relative_humidity_2m":82,"weather_code":2,"wind_speed_10m":7.8,
        "is_day":0},
        "daily":{"time":["2026-12-31","2027-01-01","2027-01-02"],
        "weather_code":[51,63,null],
        "temperature_2m_max":[44.4,41.4,null],
        "temperature_2m_min":[39.4,-0.2,null],
        "precipitation_probability_max":[26,null,null],
        "sunset":["2026-12-31T16:00","2027-01-01T16:01",null]}}"#;

    #[test]
    fn reads_an_answer() {
        let forecast = parse(ANSWER.as_bytes()).unwrap();
        assert_eq!(degrees(forecast.temp), "39\u{b0}");
        assert_eq!((forecast.sky, forecast.night), (Sky::Partly, true));
        assert_eq!(forecast.as_of, Clock(5, 0));
        assert_eq!(forecast.sunset, Some(Clock(16, 0)));
        assert_eq!(forecast.today.sky, Sky::Rain);
        assert_eq!(forecast.ahead.len(), 1, "the last one isn't known");
        assert_eq!(forecast.ahead[0].rain, None);
        assert_eq!(degrees(forecast.ahead[0].low), "0\u{b0}");
        for bad in ["", "{}", r#"{"error":true,"reason":"No"}"#] {
            assert!(parse(bad.as_bytes()).is_err());
        }
    }

    #[test]
    fn dates_and_times_in_words() {
        let words = |text| Date::parse(text).unwrap().words();
        assert_eq!(words("2026-12-31"), "THURSDAY, DECEMBER 31, 2026");
        assert_eq!(words("2024-02-29"), "THURSDAY, FEBRUARY 29, 2024");
        assert_eq!(words("2000-01-01T05:00"), "SATURDAY, JANUARY 1, 2000");
        for bad in ["", "2026-13-01", "2026-00-01", "2026-01", "x-1-1"] {
            assert_eq!(Date::parse(bad), None, "{bad}");
        }
        assert_eq!(Clock(0, 5).words(true), "12:05 AM");
        assert_eq!(Clock(12, 0).words(true), "12:00 PM");
        assert_eq!(Clock(16, 1).words(true), "4:01 PM");
        assert_eq!(Clock(16, 1).words(false), "16:01");
        assert_eq!(Clock::parse("2026-01-01T24:00"), None);
    }

    #[test]
    fn asks_only_roughly_where() {
        let path = path((51.507_351, -0.127_758), Units::Celsius);
        assert!(path.contains("latitude=51.51&longitude=-0.13&"));
        assert!(path.contains("temperature_unit=celsius&wind_speed_unit=kmh"));
        assert!(!path.contains(' '));
    }

    #[test]
    fn a_forecast_outlasts_a_bad_connection() {
        let mut weather = Weather::default();
        weather.take(Report::Offline);
        assert_eq!(weather.excuse().0, "NO FORECAST");
        weather.take(Weather::sample().report);
        weather.take(Report::Offline);
        assert!(weather.forecast().is_some());
    }

    #[test]
    fn checks_names() {
        assert_eq!(check_name(" Leeds ").unwrap(), "Leeds");
        assert!(check_name("").is_err());
        assert!(check_name("a\nb").is_err());
        assert!(check_name(&"a".repeat(41)).is_err());
    }
}
