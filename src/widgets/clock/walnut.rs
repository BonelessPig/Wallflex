//! The clocks with hands on a dial: walnut and brass, and a sunburst.

use super::{Hand, dot, hands, point};
use crate::canvas::Paint;
use crate::color::Rgb;
use crate::widgets::Pen;
use crate::widgets::clock::{Time, rgb};

/// The walnut clock's width and height, its shadow included.
pub const WALNUT_SIZE: (f64, f64) = (130.0, 134.0);
/// The middle of the clock.
const CENTRE: (f64, f64) = (64.0, 61.0);
/// The case's radius.
const RADIUS: f64 = 57.0;
/// The shadow's middle, its circles' radii and each one's opacity.
const SHADOW: ((f64, f64), [f64; 6], f64) =
    ((67.0, 69.0), [62.0, 60.5, 59.0, 57.5, 56.0, 54.0], 0.1);
/// The case, brass rim and face from the outside in: how far each is
/// shifted down, its radius as a share of the case's, and its colour. The
/// shifts make the light come from above.
const LAYERS: [(f64, f64, Rgb); 7] = [
    (0.0, 1.0, rgb(0x3A, 0x20, 0x10)),
    (-0.8, 0.97, rgb(0x8A, 0x55, 0x2F)),
    (0.6, 0.95, rgb(0x63, 0x3A, 0x1E)),
    (0.0, 0.87, rgb(0x5D, 0x3F, 0x12)),
    (-0.6, 0.85, rgb(0xE6, 0xC4, 0x74)),
    (0.6, 0.84, rgb(0xA8, 0x7B, 0x30)),
    (0.0, 0.8, rgb(0xEF, 0xE4, 0xC6)),
];
/// The marks and the hour and minute hands.
const DARK: Rgb = rgb(0x2B, 0x20, 0x14);
/// The second hand.
const RED: Rgb = rgb(0x9A, 0x2F, 0x1C);
/// How many marks there are; every third is a long one.
const MARKS: u8 = 12;
/// Where a mark ends, and where a short and a long one start, as shares
/// of the radius.
const MARK: (f64, f64, f64) = (0.74, 0.67, 0.6);
/// How wide a short and a long mark are.
const MARK_WIDTH: (f64, f64) = (1.8, 3.6);
/// The walnut clock's hands.
const HANDS: [Hand; 3] = [
    (0.08, 0.42, 4.6, DARK),
    (0.1, 0.64, 3.0, DARK),
    (0.16, 0.7, 1.2, RED),
];
/// The cap over the middle of the hands.
const CAP: f64 = 3.6;

/// Draws the walnut clock.
pub fn draw_walnut(pen: &mut Pen<'_, '_>, time: Time) {
    let (middle, radii, alpha) = SHADOW;
    for radius in radii {
        pen.circle(middle, radius, Rgb::BLACK, alpha);
    }
    for (down, share, color) in LAYERS {
        let centre = (CENTRE.0, CENTRE.1 + down);
        pen.circle(centre, RADIUS * share, color, 1.0);
    }
    let (end, short, long) = MARK;
    let color = DARK;
    for mark in 0..MARKS {
        let turn = f64::from(mark) / f64::from(MARKS);
        let (start, width) = if mark.is_multiple_of(3) {
            (long, MARK_WIDTH.1)
        } else {
            (short, MARK_WIDTH.0)
        };
        let ends = [start, end].map(|s| point(CENTRE, RADIUS * s, turn));
        pen.line_width(&ends, width, Paint { color, alpha: 1.0 });
    }
    hands(pen, (CENTRE, RADIUS), time, HANDS);
    pen.circle(CENTRE, CAP, RED, 1.0);
}

/// The sunburst clock's width and height, its shadow included.
pub const SUNBURST_SIZE: (f64, f64) = (196.0, 200.0);
/// The middle of the sunburst.
const SUN: (f64, f64) = (97.0, 96.0);
/// How many rays there are, by turns long, short, middling and short.
const RAYS: u8 = 24;
/// How far the long, short and middling rays reach.
const REACH: (f64, f64, f64) = (92.0, 58.0, 76.0);
/// Where rays start, and half their width there and at the end.
const RAY: (f64, f64, f64) = (30.0, 1.6, 3.4);
/// Where a ray's shadow falls and how dark it is.
const RAY_SHADOW: ((f64, f64), f64) = ((2.0, 5.0), 0.22);
/// The rays' walnut, and its lit side.
const TEAK: (Rgb, Rgb) = (rgb(0x6B, 0x3D, 0x1E), rgb(0x9C, 0x62, 0x34));
/// The brass of the short rays, and its lit side.
const BRASS: (Rgb, Rgb) = (rgb(0xA8, 0x7B, 0x30), rgb(0xEB, 0xCC, 0x80));
/// The balls at the ends of the short rays.
const BALL: f64 = 4.6;
/// The sunburst's face, from the outside in: radius and colour.
const FACE: [(f64, Rgb); 4] = [
    (38.0, rgb(0x5D, 0x3F, 0x12)),
    (37.0, rgb(0xE6, 0xC4, 0x74)),
    (34.0, rgb(0x1C, 0x5A, 0x58)),
    (32.5, rgb(0x2A, 0x7C, 0x78)),
];
/// The marks on its face: how far out, and their radius.
const DOTS: (f64, f64) = (27.5, 1.3);
/// The cream of its marks and hands.
const CREAM: Rgb = rgb(0xF4, 0xE8, 0xC8);
/// The sunburst's hands.
const SUN_HANDS: [Hand; 3] = [
    (0.1, 0.5, 3.4, CREAM),
    (0.1, 0.78, 2.2, CREAM),
    (0.2, 0.82, 1.0, rgb(0xF0, 0x8A, 0x3C)),
];

/// Draws the sunburst clock.
pub fn draw_sunburst(pen: &mut Pen<'_, '_>, time: Time) {
    let ((right, down), dark) = RAY_SHADOW;
    let below = (SUN.0 + right, SUN.1 + down);
    for number in 0..RAYS {
        draw_ray(pen, below, number, (Rgb::BLACK, Rgb::BLACK), dark);
    }
    pen.circle(below, FACE[0].0, Rgb::BLACK, dark);
    for number in 0..RAYS {
        let colors = if number.is_multiple_of(2) {
            TEAK
        } else {
            BRASS
        };
        draw_ray(pen, SUN, number, colors, 1.0);
    }
    for (radius, color) in FACE {
        pen.circle(SUN, radius, color, 1.0);
    }
    for mark in 0..MARKS {
        let turn = f64::from(mark) / f64::from(MARKS);
        let size = if mark.is_multiple_of(3) { 1.6 } else { 1.0 };
        dot(pen, point(SUN, DOTS.0, turn), DOTS.1 * size, CREAM);
    }
    hands(pen, (SUN, FACE[3].0), time, SUN_HANDS);
    dot(pen, SUN, CAP * 0.8, BRASS.1);
}

/// Draws ray `number` of a sunburst round `middle`: one half in each of
/// the colours, as if it had a ridge.
fn draw_ray(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    number: u8,
    colors: (Rgb, Rgb),
    alpha: f64,
) {
    let turn = f64::from(number) / f64::from(RAYS);
    let is_short = !number.is_multiple_of(2);
    let reach = match number % 4 {
        0 => REACH.0,
        2 => REACH.2,
        _ => REACH.1,
    };
    let (start, thin, wide) = RAY;
    let end = if is_short { thin } else { wide };
    let ridge = [start, reach].map(|r| point(middle, r, turn));
    for (side, color) in [(-1.0, colors.1), (1.0, colors.0)] {
        // Sideways from the ridge is a quarter turn on.
        let edge =
            |at: (f64, f64), half: f64| point(at, half * side, turn + 0.25);
        let half = [
            ridge[0],
            ridge[1],
            edge(ridge[1], end),
            edge(ridge[0], thin),
        ];
        pen.polygon(&half, Paint { color, alpha });
    }
    if is_short {
        pen.circle(ridge[1], BALL, colors.0, alpha);
        let (x, y) = ridge[1];
        pen.circle((x - 0.8, y - 1.0), BALL * 0.6, colors.1, alpha);
    }
}
