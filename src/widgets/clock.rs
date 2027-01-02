//! The clock widget: the PC's time, in one of several looks, retro
//! (walnut, a sunburst, a flip clock) or futuristic (a hologram, planets
//! in orbit, glowing segments), from the 2000s (see-through plastic)
//! Art Deco, or a ship's wheel, a sheriff's star or a lifebuoy.

mod deco;
mod digital;
mod dock;
mod glow;
mod jelly;
mod rustic;
mod walnut;

use super::Pen;
use super::gel::Gel;
use crate::canvas::{Area, Paint};
use crate::color::{Rgb, rgb};

/// Hours in a turn of the hour hand.
const HOURS: u8 = 12;
/// Minutes in an hour, and seconds in a minute.
const SIXTY: f64 = 60.0;

/// How a clock looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A wall clock in walnut and brass.
    #[default]
    Walnut,
    /// A wall clock with walnut and brass rays.
    Sunburst,
    /// An orange flip clock.
    Flip,
    /// A glowing see-through dial.
    Hologram,
    /// Planets for hands.
    Orbit,
    /// Glowing digits made of segments.
    Segments,
    /// A clock with speakers and a pocket player standing in it.
    Dock,
    /// The one that goes with this look.
    Gel(Gel),
}

impl Look {
    /// Those of no other widget's look, the usual one first.
    const ONLY_CLOCKS: [Self; 7] = [
        Self::Walnut,
        Self::Sunburst,
        Self::Flip,
        Self::Hologram,
        Self::Orbit,
        Self::Segments,
        Self::Dock,
    ];

    /// The built-in ones, the usual one first.
    pub fn built_in() -> Vec<Self> {
        let gels = Gel::BUILT_IN.into_iter().map(Self::Gel);
        Self::ONLY_CLOCKS.into_iter().chain(gels).collect()
    }

    /// Every one, with what the config calls it and what the settings app
    /// does, the usual one first.
    pub fn all() -> Vec<((&'static str, &'static str), Self)> {
        let gels = Gel::all().into_iter();
        let gels = gels.map(|gel| (gel.names(), Self::of(gel)));
        let clocks = Self::ONLY_CLOCKS.into_iter();
        clocks
            .map(|look| (look.names(), look))
            .chain(gels)
            .collect()
    }

    /// The one that goes with `gel`: its own, or the one a style someone
    /// made asks for.
    fn of(gel: Gel) -> Self {
        let other = match gel {
            Gel::Own(own) => own.look("clock"),
            _ => None,
        };
        let known = |look: &Self| Some(look.names().0) == other;
        let found = Self::built_in().into_iter().find(known);
        found.unwrap_or(Self::Gel(gel))
    }

    /// What the config calls it, and what the settings app does.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Walnut => ("walnut", "Walnut and brass (retro)"),
            Self::Sunburst => ("sunburst", "Sunburst (retro)"),
            Self::Flip => ("flip", "Flip clock (retro)"),
            Self::Hologram => ("hologram", "Hologram (futuristic)"),
            Self::Orbit => ("orbit", "Orbiting planets (futuristic)"),
            Self::Segments => ("segments", "Neon segments (futuristic)"),
            Self::Dock => ("dock", "Player dock (2000s)"),
            Self::Gel(gel) => gel.names(),
        }
    }

    /// The one the config calls `style`, if there is one.
    pub fn named(style: Option<&str>) -> Option<Self> {
        match style {
            None | Some(crate::skin::NONE) => Some(Self::default()),
            Some(style) => {
                let all = Self::all().into_iter();
                all.map(|(names, look)| (names.0, look))
                    .find_map(|(name, look)| (name == style).then_some(look))
            }
        }
    }
}

/// A time of day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time {
    /// The hour, 0 to 23.
    pub hour: u8,
    /// The minute, 0 to 59.
    pub minute: u8,
    /// The second, 0 to 59.
    pub second: u8,
    /// Digits count to 12, not 24.
    pub twelve: bool,
}

impl Time {
    /// Where the hour, minute and second hands point, as shares of a turn
    /// from the top.
    fn turns(self) -> [f64; 3] {
        let second = f64::from(self.second) / SIXTY;
        let minute = (f64::from(self.minute) + second) / SIXTY;
        let hour = (f64::from(self.hour) + minute) / f64::from(HOURS);
        [hour.fract(), minute, second]
    }

    /// The hour and the minute, in digits.
    fn digits(self) -> (String, String) {
        let hour = if self.twelve {
            match self.hour % HOURS {
                0 => HOURS,
                hour => hour,
            }
            .to_string()
        } else {
            format!("{:02}", self.hour)
        };
        (hour, format!("{:02}", self.minute))
    }

    /// The hour and the minute, as `5:48`.
    fn text(self) -> String {
        let (hour, minute) = self.digits();
        format!("{hour}:{minute}")
    }

    /// Which half of the day it is, if the digits don't say.
    fn half_day(self) -> Option<&'static str> {
        let half = if self.hour < HOURS { "AM" } else { "PM" };
        self.twelve.then_some(half)
    }
}

/// The size of a clock in design units.
pub fn size(look: Look) -> (f64, f64) {
    match look {
        Look::Walnut => walnut::WALNUT_SIZE,
        Look::Sunburst => walnut::SUNBURST_SIZE,
        Look::Flip => digital::FLIP_SIZE,
        Look::Hologram => glow::HOLOGRAM_SIZE,
        Look::Orbit => glow::ORBIT_SIZE,
        Look::Segments | Look::Gel(Gel::Brat) => digital::SEGMENTS_SIZE,
        Look::Gel(Gel::Jelly) => jelly::SIZE,
        Look::Dock => dock::SIZE,
        Look::Gel(Gel::Deco) => deco::SIZE,
        Look::Gel(_) => rustic::SIZE,
    }
}

/// What to redraw on a clock when the time goes from `from` to `to`.
pub fn changed(look: Look, from: Time, to: Time) -> Option<Area> {
    let (x1, y1) = size(look);
    let all = Area {
        x0: 0.0,
        y0: 0.0,
        x1,
        y1,
    };
    let ticked = Time {
        second: to.second,
        ..from
    };
    match look {
        // Only the seconds moved on, and these don't show them, or only
        // in one place.
        Look::Flip if ticked == to => None,
        Look::Segments | Look::Gel(Gel::Brat) if ticked == to => {
            Some(digital::SECONDS)
        }
        Look::Dock if ticked == to => Some(dock::SECONDS),
        _ => Some(all),
    }
}

/// Draws a clock at `time`.
pub fn draw(pen: &mut Pen<'_, '_>, look: Look, time: Time) {
    match look {
        Look::Walnut => walnut::draw_walnut(pen, time),
        Look::Sunburst => walnut::draw_sunburst(pen, time),
        Look::Flip => digital::draw_flip(pen, time),
        Look::Hologram => glow::draw_hologram(pen, time),
        Look::Orbit => glow::draw_orbit(pen, time),
        Look::Segments => digital::draw_segments(pen, time, &digital::NEON),
        Look::Gel(Gel::Brat) => {
            digital::draw_segments(pen, time, &digital::LCD);
        }
        Look::Gel(Gel::Jelly) => jelly::draw(pen, time),
        Look::Dock => dock::draw(pen, time),
        Look::Gel(Gel::Deco) => deco::draw(pen, time),
        Look::Gel(gel) => {
            if let Some(boards) = gel.boards() {
                let boards = pen.colors.on(boards);
                rustic::draw(pen, time, &boards);
            }
        }
    }
}

/// A hand: how far it reaches past the middle, then towards its time, as
/// shares of the dial's radius, its width and its colour.
type Hand = (f64, f64, f64, Rgb);

/// Draws the hour, minute and second `hands` on a dial with this middle
/// and radius.
fn hands(
    pen: &mut Pen<'_, '_>,
    (middle, radius): ((f64, f64), f64),
    time: Time,
    hands: [Hand; 3],
) {
    for (turn, (tail, reach, width, color)) in
        time.turns().into_iter().zip(hands)
    {
        if reach > 0.0 {
            let ends = [-tail, reach].map(|s| point(middle, radius * s, turn));
            pen.line_width(&ends, width, Paint { color, alpha: 1.0 });
        }
    }
}

/// A solid dot.
fn dot(pen: &mut Pen<'_, '_>, at: (f64, f64), radius: f64, color: Rgb) {
    pen.circle(at, radius, color, 1.0);
}

/// The point `reach` from `middle`, `turn` of the way round from the top.
fn point(middle: (f64, f64), reach: f64, turn: f64) -> (f64, f64) {
    let (across, up) = (turn * std::f64::consts::TAU).sin_cos();
    (middle.0 + across * reach, middle.1 - up * reach)
}

#[cfg(test)]
mod tests {
    use super::{Look, Time, point, size};
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::widgets::{Dashboard, Widget};

    /// A time.
    fn at(hour: u8, minute: u8, second: u8) -> Time {
        Time {
            hour,
            minute,
            second,
            twelve: true,
        }
    }

    #[test]
    fn hands_point_at_the_time() {
        let near = |a: Time, b: [f64; 3]| {
            a.turns().iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
        };
        assert!(near(at(0, 0, 0), [0.0, 0.0, 0.0]));
        assert!(near(at(15, 0, 0), [0.25, 0.0, 0.0]), "3 pm");
        assert!(near(at(6, 30, 0), [6.5 / 12.0, 0.5, 0.0]));
        assert!(near(at(12, 0, 30), [0.5 / 720.0, 0.5 / 60.0, 0.5]));
    }

    #[test]
    fn redraws_only_what_changed() {
        let changed = |look, from, to| super::changed(look, from, to);
        let (now, next) = (at(5, 48, 10), at(5, 48, 11));
        let (last, minute) = (at(5, 48, 59), at(5, 49, 0));
        assert_eq!(changed(Look::Flip, now, next), None);
        assert!(changed(Look::Flip, last, minute).is_some());
        let bar = changed(Look::Segments, now, next).unwrap();
        assert!(bar.y1 - bar.y0 < 5.0);
        let track = changed(Look::Dock, now, next).unwrap();
        assert!(track.y1 - track.y0 < 8.0);
        let all = changed(Look::Segments, last, minute).unwrap();
        assert_eq!((all.x1, all.y1), size(Look::Segments));
        assert!(changed(Look::Walnut, now, next).is_some());
    }

    #[test]
    fn digits_count_to_12_or_24() {
        let both = |hour| {
            let time = at(hour, 5, 0);
            let full = Time {
                twelve: false,
                ..time
            };
            (time.text(), time.half_day(), full.text(), full.half_day())
        };
        let expect = |twelve: &str, half, full: &str| {
            (twelve.to_owned(), Some(half), full.to_owned(), None)
        };
        assert_eq!(both(0), expect("12:05", "AM", "00:05"));
        assert_eq!(both(9), expect("9:05", "AM", "09:05"));
        assert_eq!(both(12), expect("12:05", "PM", "12:05"));
        assert_eq!(both(17), expect("5:05", "PM", "17:05"));
    }

    #[test]
    fn turns_go_clockwise_from_the_top() {
        let near = |a: (f64, f64), b: (f64, f64)| {
            (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
        };
        assert!(near(point((5.0, 5.0), 2.0, 0.0), (5.0, 3.0)));
        assert!(near(point((5.0, 5.0), 2.0, 0.25), (7.0, 5.0)));
    }

    #[test]
    fn looks_go_by_name() {
        assert_eq!(Look::named(None), Some(Look::Walnut));
        assert_eq!(Look::named(Some("none")), Some(Look::Walnut));
        assert_eq!(Look::named(Some("cuckoo")), None);
        for look in Look::built_in() {
            assert_eq!(Look::named(Some(look.names().0)), Some(look));
        }
    }

    #[test]
    fn every_look_shows_the_seconds_or_minutes_pass() {
        for look in Look::built_in() {
            let (wide, tall) = size(look);
            let side = 220;
            assert!(wide <= 220.0 && tall <= 220.0);
            let mut dashboard = Dashboard::default();
            let mut render = |time| {
                dashboard.set_time(time);
                let mut pixels = vec![0_u32; side * side];
                let mut canvas = Canvas::new(side, side, &mut pixels).unwrap();
                let widget = Widget::Clock(look);
                let labels =
                    dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK).labels;
                (pixels, labels)
            };
            assert!(render(at(5, 48, 10)) != render(at(5, 49, 40)), "{look:?}");
        }
    }
}
