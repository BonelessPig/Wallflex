//! The futuristic clocks with a round face: a hologram, and planets in
//! orbit.

use super::{Time, dot, hands, point, rgb};
use crate::canvas::Paint;
use crate::color::Rgb;
use crate::widgets::clock::Hand;
use crate::widgets::{Align, INK, Pen};

/// The hologram's width and height.
pub const HOLOGRAM_SIZE: (f64, f64) = (176.0, 176.0);
/// The middle of it.
const CENTRE: (f64, f64) = (88.0, 88.0);
/// Its light.
const CYAN: Rgb = rgb(0x5F, 0xE6, 0xFF);
/// The dark behind it, from the outside in: radius and opacity.
const DARK: [(f64, f64); 4] =
    [(86.0, 0.16), (83.0, 0.22), (80.0, 0.4), (76.0, 0.5)];
/// The colour of that dark.
const NIGHT: Rgb = rgb(0x05, 0x26, 0x42);
/// Its rings: radius, width and opacity.
const RINGS: [(f64, f64, f64); 5] = [
    (80.0, 5.0, 0.12),
    (80.0, 1.4, 0.9),
    (62.0, 0.8, 0.35),
    (38.0, 0.8, 0.25),
    (70.0, 6.0, 0.08),
];
/// How many ticks there are, and where a plain and an hour's one start
/// and all end.
const TICKS: (u8, f64, f64, f64) = (60, 74.0, 70.0, 77.0);
/// Ticks from one hour to the next.
const PER_HOUR: u8 = 5;
/// The ring the seconds sweep: radius, width and opacity.
const SWEEP: (f64, f64, f64) = (66.0, 3.0, 0.75);
/// The glow round the hands, then the hands themselves.
const HANDS: [[Hand; 3]; 2] = [
    [
        (0.0, 0.5, 10.0, CYAN),
        (0.0, 0.76, 8.0, CYAN),
        (0.0, 0.0, 1.0, CYAN),
    ],
    [
        (0.0, 0.5, 3.6, INK),
        (0.0, 0.76, 2.2, INK),
        (0.0, 0.0, 1.0, CYAN),
    ],
];

/// Draws the hologram.
pub fn draw_hologram(pen: &mut Pen<'_, '_>, time: Time) {
    for (radius, alpha) in DARK {
        pen.circle(CENTRE, radius, NIGHT, alpha);
    }
    for (radius, width, alpha) in RINGS {
        pen.ring(CENTRE, radius, width, CYAN, alpha);
    }
    let (ticks, start, hour_start, end) = TICKS;
    let color = CYAN;
    for tick in 0..ticks {
        let turn = f64::from(tick) / f64::from(ticks);
        let (start, width, alpha) = if tick.is_multiple_of(PER_HOUR) {
            (hour_start, 2.0, 1.0)
        } else {
            (start, 0.8, 0.5)
        };
        let ends = [start, end].map(|r| point(CENTRE, r, turn));
        pen.line_width(&ends, width, Paint { color, alpha });
    }
    let [.., second] = time.turns();
    let (radius, width, alpha) = SWEEP;
    pen.arc_width(CENTRE, (radius, width), second, Paint { color, alpha });
    dot(pen, point(CENTRE, radius, second), width, INK);
    let [glow, bright] = HANDS;
    let glow = glow.map(|(tail, reach, width, color)| {
        // Mixed with the dark, since hands are solid.
        (tail, reach, width, crate::canvas::mix(color, NIGHT, 0.3))
    });
    hands(pen, (CENTRE, radius), time, glow);
    hands(pen, (CENTRE, radius), time, bright);
    pen.circle(CENTRE, 6.0, CYAN, 0.4);
    dot(pen, CENTRE, 3.4, INK);
}

/// The orbit clock's width and height.
pub const ORBIT_SIZE: (f64, f64) = (176.0, 176.0);
/// Its space: radius and opacity, from the outside in.
const SPACE: [(f64, f64); 3] = [(86.0, 0.35), (84.0, 0.6), (82.0, 0.8)];
/// The colour of space.
const VOID: Rgb = rgb(0x0B, 0x0A, 0x1E);
/// The stars: across, down and radius.
const STARS: [(f64, f64, f64); 9] = [
    (52.0, 34.0, 0.8),
    (128.0, 44.0, 0.6),
    (142.0, 108.0, 0.9),
    (40.0, 120.0, 0.7),
    (100.0, 148.0, 0.6),
    (72.0, 62.0, 0.5),
    (118.0, 124.0, 0.6),
    (30.0, 82.0, 0.6),
    (96.0, 28.0, 0.5),
];
/// The planets, for the hour, the minute and the second: their orbit's
/// radius, their own and their colour.
const PLANETS: [(f64, f64, Rgb); 3] = [
    (42.0, 7.0, rgb(0xFF, 0xA9, 0x4D)),
    (59.0, 5.2, rgb(0x5B, 0xC8, 0xFF)),
    (74.0, 3.2, rgb(0xE9, 0xE4, 0xFF)),
];
/// An orbit's line: width and opacity, then its trail's.
const ORBIT: (f64, f64, f64, f64) = (0.8, 0.22, 2.4, 0.75);
/// The time in the middle: its size and how high its digits are.
const MIDDLE: (f64, f64) = (24.0, 17.0);

/// Draws the planets in orbit. Each one's trail starts at the top.
pub fn draw_orbit(pen: &mut Pen<'_, '_>, time: Time) {
    for (radius, alpha) in SPACE {
        pen.circle(CENTRE, radius, VOID, alpha);
    }
    for (x, y, radius) in STARS {
        pen.circle((x, y), radius, INK, 0.7);
    }
    let (thin, faint, trail, strong) = ORBIT;
    for ((orbit, size, color), turn) in PLANETS.into_iter().zip(time.turns()) {
        pen.ring(CENTRE, orbit, thin, INK, faint);
        let alpha = strong;
        pen.arc_width(CENTRE, (orbit, trail), turn, Paint { color, alpha });
        let (x, y) = point(CENTRE, orbit, turn);
        pen.circle((x, y), size * 1.8, color, 0.22);
        dot(pen, (x, y), size, color);
        // Lit from the top left.
        let lit = (x - size * 0.3, y - size * 0.3);
        pen.circle(lit, size * 0.4, INK, 0.5);
    }
    let (size, tall) = MIDDLE;
    let at = (CENTRE.0, CENTRE.1 + tall / 2.0);
    pen.text_in(INK, at, size, 0.95, Align::Center, &time.text());
}
