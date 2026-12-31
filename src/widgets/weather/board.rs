//! The forecast laid out for a screen: the TVs' weather channel, the
//! panel's weather page and the pane of glass.

use super::super::{Align, Gel, Glass, Pen};
use super::icons::{self, Colors};
use crate::canvas::{Area, Paint, mix};
use crate::color::{Rgb, rgb};
use crate::weather::{Forecast, Units, Weather, degrees, whole};

/// The size it's laid out at, in units; it's then scaled to fit.
pub const SIZE: (f64, f64) = (400.0, 225.0);
/// How much of a TV's screen it may take, clear of the rounded edges.
const TV_SHARE: f64 = 0.86;

/// The colours of a board.
#[derive(Clone, Copy)]
pub struct Style {
    /// What's behind it, top and bottom, if it has its own.
    ground: Option<(Rgb, Rgb)>,
    /// Most of the text.
    ink: Rgb,
    /// Labels and lesser figures.
    quiet: Rgb,
    /// The place and the days.
    title: Rgb,
    /// The lines.
    rule: Rgb,
    /// The icons.
    icons: Colors,
}

/// The TVs' weather channel, as those of the 1990s looked.
pub const CHANNEL: Style = Style {
    ground: Some((rgb(0x1B, 0x2C, 0x86), rgb(0x0A, 0x10, 0x3C))),
    ink: rgb(0xFF, 0xFF, 0xFF),
    quiet: rgb(0xB9, 0xC6, 0xF2),
    title: rgb(0xFF, 0xD8, 0x4A),
    rule: rgb(0xE8, 0x7A, 0x24),
    icons: Colors {
        sun: rgb(0xFF, 0xCB, 0x2E),
        moon: rgb(0xF4, 0xEC, 0xC8),
        cloud: rgb(0xE4, 0xE9, 0xF4),
        drops: rgb(0x6F, 0xC3, 0xFF),
        outline: None,
    },
};
/// The panel's page, in its white.
pub const PAGE: Style = Style {
    ground: None,
    ink: rgb(0xFF, 0xFF, 0xFF),
    quiet: rgb(0x9A, 0xA4, 0xA6),
    title: rgb(0xFF, 0xFF, 0xFF),
    rule: rgb(0x50, 0x5B, 0x5C),
    icons: CHANNEL.icons,
};
/// Light on glass: the pane, and what's on a hologram.
const GLOW: Style = Style {
    ground: None,
    ink: rgb(0xF2, 0xFE, 0xFF),
    quiet: rgb(0x9F, 0xD3, 0xE8),
    title: rgb(0x5F, 0xF4, 0xFF),
    rule: rgb(0x3E, 0x8F, 0xB4),
    icons: Colors {
        sun: rgb(0xFF, 0xE0, 0x8A),
        moon: rgb(0xD9, 0xF7, 0xFF),
        cloud: rgb(0x9A, 0xDF, 0xF5),
        drops: rgb(0x5F, 0xF4, 0xFF),
        outline: None,
    },
};

/// Candy colours on the jelly pane.
const JELLY: Style = Style {
    ground: None,
    ink: rgb(0xFF, 0xFF, 0xFF),
    quiet: rgb(0xB9, 0xD2, 0xFF),
    title: rgb(0xFF, 0xD2, 0x1F),
    rule: rgb(0xFF, 0x3F, 0x7C),
    icons: Colors {
        sun: rgb(0xFF, 0x9F, 0x1E),
        moon: rgb(0xFF, 0xF0, 0xA8),
        cloud: rgb(0xF4, 0xF9, 0xFF),
        drops: rgb(0x3F, 0xD0, 0xFF),
        outline: None,
    },
};
/// Lime and pink on the brat pane.
const BRAT: Style = Style {
    ground: None,
    ink: rgb(0xF1, 0xFF, 0xC8),
    quiet: rgb(0xA9, 0xC4, 0x6E),
    title: rgb(0x8A, 0xCE, 0x00),
    rule: rgb(0xFF, 0x4F, 0xB8),
    icons: Colors {
        sun: rgb(0x8A, 0xCE, 0x00),
        moon: rgb(0xE4, 0xFF, 0x8A),
        cloud: rgb(0xD8, 0xE0, 0xD0),
        drops: rgb(0xFF, 0x4F, 0xB8),
        outline: None,
    },
};

/// Brass and ivory on the Art Deco pane.
const DECO: Style = Style {
    ground: None,
    ink: rgb(0xF3, 0xE9, 0xD0),
    quiet: rgb(0xB4, 0xBF, 0xA6),
    title: rgb(0xF8, 0xE7, 0xB0),
    rule: rgb(0xD4, 0xA6, 0x46),
    icons: Colors {
        sun: rgb(0xE8, 0xB8, 0x4C),
        moon: rgb(0xF8, 0xE7, 0xB0),
        cloud: rgb(0xEC, 0xE6, 0xD6),
        drops: rgb(0x4F, 0xC4, 0xAE),
        outline: None,
    },
};
/// Lantern light on the pirate's pane.
const PIRATE: Style = Style {
    ground: None,
    ink: rgb(0xF4, 0xE8, 0xCC),
    quiet: rgb(0xBF, 0xA9, 0x7E),
    title: rgb(0xFF, 0xD9, 0x86),
    rule: rgb(0xB0, 0x2C, 0x2C),
    icons: Colors {
        sun: rgb(0xFF, 0xC0, 0x4A),
        moon: rgb(0xFF, 0xF0, 0xC4),
        cloud: rgb(0xD9, 0xD6, 0xCC),
        drops: rgb(0x6F, 0xB4, 0xC4),
        outline: None,
    },
};
/// Sunset on the western pane.
const WEST: Style = Style {
    ground: None,
    ink: rgb(0xFF, 0xF0, 0xD8),
    quiet: rgb(0xCD, 0xA8, 0x83),
    title: rgb(0xFF, 0xB8, 0x62),
    rule: rgb(0xD8, 0x5A, 0x32),
    icons: Colors {
        sun: rgb(0xFF, 0xA2, 0x3C),
        moon: rgb(0xFF, 0xE8, 0xB8),
        cloud: rgb(0xEB, 0xDC, 0xC8),
        drops: rgb(0x7F, 0xB6, 0xCC),
        outline: None,
    },
};
/// Sea and coral on the beach's pane.
const BEACH: Style = Style {
    ground: None,
    ink: rgb(0xFF, 0xFF, 0xFF),
    quiet: rgb(0xA9, 0xDC, 0xDC),
    title: rgb(0x4F, 0xE3, 0xD6),
    rule: rgb(0xFF, 0x6B, 0x57),
    icons: Colors {
        sun: rgb(0xFF, 0xD2, 0x4A),
        moon: rgb(0xFF, 0xF6, 0xBD),
        cloud: rgb(0xF6, 0xFC, 0xFF),
        drops: rgb(0x5F, 0xC8, 0xFF),
        outline: None,
    },
};

/// The colours on a pane of `glass`.
pub fn on(glass: Glass) -> Style {
    match glass {
        Glass::Hologram => GLOW,
        Glass::Gel(Gel::Jelly) => JELLY,
        Glass::Gel(Gel::Brat) => BRAT,
        Glass::Gel(Gel::Deco) => DECO,
        Glass::Gel(Gel::Pirate) => PIRATE,
        Glass::Gel(Gel::West) => WEST,
        Glass::Gel(Gel::Beach) => BEACH,
        Glass::Gel(Gel::Own(own)) => Style {
            title: own.boards.light,
            rule: own.boards.accent.0,
            ..on(Glass::Gel(own.like))
        },
    }
}

/// Where the big icon is, and its radius.
const ICON: ((f64, f64), f64) = ((62.0, 86.0), 42.0);
/// The temperature: left, baseline and size.
const TEMP: (f64, f64, f64) = (118.0, 102.0, 58.0);
/// The sky in words under it: baseline and size.
const WORDS: (f64, f64) = (122.0, 13.0);
/// The place and the time over it: baseline, and their sizes.
const HEAD: (f64, f64, f64) = (18.0, 15.0, 10.0);
/// The line under those.
const HEAD_RULE: f64 = 27.0;
/// The figures on the right: left and right, first baseline, how far
/// apart, and their size.
const FACTS: (f64, f64, f64, f64, f64) = (268.0, 388.0, 48.0, 17.0, 11.0);
/// The line over the days.
const DAYS_RULE: f64 = 138.0;
/// The days: baseline of the name, the icon's middle, the baselines of
/// the high and low, and of the chance of rain.
const DAYS: (f64, f64, f64, f64) = (154.0, 176.0, 204.0, 218.0);
/// The size of the days' names, highs and the rest.
const DAY_SIZES: (f64, f64, f64) = (11.0, 13.0, 9.5);
/// The days' icons' radius.
const DAY_ICON: f64 = 17.0;
/// The left and right edges of it all.
const EDGES: (f64, f64) = (12.0, 388.0);
/// Most letters of a place that fit beside the time.
const PLACE_MAX: usize = 26;

/// A pen that draws in the board's own units.
struct Board<'p, 'a, 'b> {
    /// Where it's drawn.
    pen: &'p mut Pen<'a, 'b>,
    /// Its top left.
    corner: (f64, f64),
    /// How much bigger than laid out.
    scale: f64,
    /// Its colours.
    style: &'p Style,
}

/// Draws the weather in the middle of `area`, as big as fits. Times have
/// AM and PM if `twelve`.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    area: Area,
    (weather, twelve): (&Weather, bool),
    style: &Style,
) {
    let (wide, tall) = (area.x1 - area.x0, area.y1 - area.y0);
    let scale = (wide / SIZE.0).min(tall / SIZE.1);
    let corner = (
        area.x0 + (wide - SIZE.0 * scale) / 2.0,
        area.y0 + (tall - SIZE.1 * scale) / 2.0,
    );
    let mut board = Board {
        pen,
        corner,
        scale,
        style,
    };
    match weather.forecast() {
        Some(forecast) => {
            board.head(&weather.place, &forecast.as_of.words(twelve));
            board.now(forecast);
            board.facts(forecast, weather.units, twelve);
            board.days(forecast);
        }
        None => board.excuse(weather.excuse()),
    }
}

/// Draws the weather channel on a TV's `screen`; on one that's a hologram
/// (`glows`), in light.
pub fn draw_channel(
    pen: &mut Pen<'_, '_>,
    screen: Area,
    weather: (&Weather, bool),
    glows: bool,
) {
    let style = if glows { &GLOW } else { &CHANNEL };
    if let Some((top, bottom)) = style.ground {
        pen.shaded_box(screen, 0.0, |down| mix(bottom, top, down));
    }
    let margin = (1.0 - TV_SHARE) / 2.0;
    let (wide, tall) = (screen.x1 - screen.x0, screen.y1 - screen.y0);
    let inside = Area {
        x0: screen.x0 + wide * margin,
        y0: screen.y0 + tall * margin,
        x1: screen.x1 - wide * margin,
        y1: screen.y1 - tall * margin,
    };
    draw(pen, inside, weather, style);
}

impl Board<'_, '_, '_> {
    /// Where a point of the board is, in the pen's units.
    fn at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (left, top) = self.corner;
        (left + x * self.scale, top + y * self.scale)
    }

    /// Text at a point of the board.
    fn text(
        &mut self,
        color: Rgb,
        at: (f64, f64),
        size: f64,
        align: Align,
        text: &str,
    ) {
        let (at, size) = (self.at(at), size * self.scale);
        self.pen.text_in(color, at, size, 1.0, align, text);
    }

    /// A line across it.
    fn rule(&mut self, y: f64) {
        let (x0, y0) = self.at((EDGES.0, y));
        let (x1, y1) = self.at((EDGES.1, y + 1.0));
        let color = self.style.rule;
        let paint = Paint { color, alpha: 1.0 };
        self.pen.fill(Area { x0, y0, x1, y1 }, paint);
    }

    /// An icon.
    fn icon(
        &mut self,
        sky: (crate::weather::Sky, bool),
        (middle, radius): ((f64, f64), f64),
    ) {
        let place = (self.at(middle), radius * self.scale);
        icons::draw(self.pen, sky, place, self.style.icons);
    }

    /// The place, and when it was so.
    fn head(&mut self, place: &str, time: &str) {
        let (y, big, small) = HEAD;
        let place = if place.is_empty() {
            "LOCAL WEATHER".to_owned()
        } else {
            place.to_uppercase().chars().take(PLACE_MAX).collect()
        };
        let Style { title, quiet, .. } = *self.style;
        self.text(title, (EDGES.0, y), big, Align::Left, &place);
        let time = format!("AS OF {time}");
        self.text(quiet, (EDGES.1, y), small, Align::Right, &time);
        self.rule(HEAD_RULE);
    }

    /// The weather now.
    fn now(&mut self, forecast: &Forecast) {
        self.icon((forecast.sky, forecast.night), ICON);
        let (x, y, size) = TEMP;
        let Style { ink, quiet, .. } = *self.style;
        self.text(ink, (x, y), size, Align::Left, &degrees(forecast.temp));
        let words = forecast.words.to_uppercase();
        self.text(quiet, (x, WORDS.0), WORDS.1, Align::Left, &words);
    }

    /// The figures on the right.
    fn facts(&mut self, forecast: &Forecast, units: Units, twelve: bool) {
        let today = &forecast.today;
        let high_low =
            format!("{} / {}", degrees(today.high), degrees(today.low));
        let wind = format!("{} {}", whole(forecast.wind), units.speed());
        let sunset = forecast.sunset.map(|sunset| sunset.words(twelve));
        let facts = [
            ("FEELS LIKE", Some(degrees(forecast.feels))),
            ("HIGH / LOW", Some(high_low)),
            ("WIND", Some(wind)),
            ("HUMIDITY", Some(format!("{}%", whole(forecast.humidity)))),
            ("RAIN", today.rain.map(|rain| format!("{}%", whole(rain)))),
            ("SUNSET", sunset),
        ];
        let (left, right, first, apart, size) = FACTS;
        let Style { ink, quiet, .. } = *self.style;
        let known = facts.into_iter().filter_map(|(k, v)| Some((k, v?)));
        for (row, (name, value)) in (0_u8..).zip(known) {
            let y = first + f64::from(row) * apart;
            self.text(quiet, (left, y), size, Align::Left, name);
            self.text(ink, (right, y), size, Align::Right, &value);
        }
    }

    /// The days to come.
    fn days(&mut self, forecast: &Forecast) {
        self.rule(DAYS_RULE);
        let count = super::super::count_to_f64(forecast.ahead.len());
        let wide = (EDGES.1 - EDGES.0) / count.max(1.0);
        let (name_y, icon_y, high_y, rain_y) = DAYS;
        let (name_size, high_size, small) = DAY_SIZES;
        let style = self.style;
        for (at, day) in (0_u8..).zip(&forecast.ahead) {
            let x = EDGES.0 + (f64::from(at) + 0.5) * wide;
            let name = day.date.short_weekday();
            let centre = Align::Center;
            self.text(style.title, (x, name_y), name_size, centre, name);
            self.icon((day.sky, false), ((x, icon_y), DAY_ICON));
            let gap = 3.0;
            let (high, low) = (degrees(day.high), degrees(day.low));
            let (left, right) = ((x - gap, high_y), (x + gap, high_y));
            self.text(style.ink, left, high_size, Align::Right, &high);
            self.text(style.quiet, right, high_size, Align::Left, &low);
            if let Some(rain) = day.rain {
                let rain = format!("{}% RAIN", whole(rain));
                self.text(style.quiet, (x, rain_y), small, centre, &rain);
            }
        }
    }

    /// Why there's no forecast.
    fn excuse(&mut self, (title, more): (&str, &str)) {
        let middle = SIZE.0 / 2.0;
        let y = SIZE.1 / 2.0;
        let Style { ink, quiet, .. } = *self.style;
        let centre = Align::Center;
        self.text(ink, (middle, y), HEAD.1, centre, title);
        self.text(quiet, (middle, y + HEAD.0), WORDS.1, centre, more);
    }
}
