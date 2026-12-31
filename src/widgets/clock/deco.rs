//! The Art Deco clock: a dial in a stepped tower of black lacquer and
//! brass, with a sun on its face.

use super::{Hand, Time, dot, hands, point, rgb};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::widgets::Pen;
use crate::widgets::deco::{
    BRASS, EMERALD, IVORY, LACQUER, draw_sun, rays, solid,
};

/// Its width and height.
pub const SIZE: (f64, f64) = (176.0, 176.0);
/// The tower's parts from back to front: how far each reaches to either
/// side of the middle, its top and its bottom.
const TIERS: [(f64, f64, f64); 5] = [
    (84.0, 96.0, 160.0),
    (76.0, 62.0, 160.0),
    (66.0, 34.0, 160.0),
    (54.0, 16.0, 160.0),
    (87.0, 158.0, 171.0),
];
/// The flutes on each side: how far each is from the middle, and its top.
const FLUTES: [(f64, f64); 4] =
    [(70.0, 72.0), (73.0, 72.0), (79.0, 106.0), (82.0, 106.0)];
/// Where they end, and how wide they are.
const FLUTE: (f64, f64) = (152.0, 1.1);
/// The dial's middle.
const CENTRE: (f64, f64) = (88.0, 88.0);
/// The rings of the dial from the outside in.
const DIAL: [(f64, Rgb); 5] = [
    (62.0, BRASS.deep),
    (60.8, BRASS.body),
    (56.0, LACQUER),
    (54.6, IVORY),
    (31.0, EMERALD),
];
/// The sun in the middle: its radii and rays.
const SUN: ((f64, f64), u32) = ((9.0, 29.0), 24);
/// The marks for the hours: from and to how far out, and half their width
/// at each end, the quarters' first.
const MARKS: [(f64, f64, f64, f64); 2] =
    [(36.0, 52.5, 1.2, 3.8), (42.0, 52.5, 0.8, 2.0)];
/// The hands.
const HANDS: [Hand; 3] = [
    (0.12, 0.52, 5.2, LACQUER),
    (0.12, 0.84, 3.4, LACQUER),
    (0.2, 0.9, 1.2, CORAL),
];

/// The second hand's colour.
const CORAL: Rgb = rgb(0xD8, 0x54, 0x3A);

/// Draws it.
pub fn draw(pen: &mut Pen<'_, '_>, time: Time) {
    let (x, _) = CENTRE;
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.5,
    };
    pen.glow((x, 171.0), (88.0, 5.0), shadow);
    for (half, top, bottom) in TIERS {
        let tier = Area {
            x0: x - half,
            y0: top,
            x1: x + half,
            y1: bottom,
        };
        pen.fill(tier, solid(BRASS.body));
        let inner = Area {
            x0: tier.x0 + 1.4,
            y0: tier.y0 + 2.4,
            x1: tier.x1 - 1.4,
            y1: tier.y1 - 1.0,
        };
        pen.fill(inner, solid(LACQUER));
    }
    let (foot, width) = FLUTE;
    for (out, top) in FLUTES {
        for side in [-1.0, 1.0] {
            let ends = [(x + out * side, top), (x + out * side, foot)];
            pen.line_width(&ends, width, solid(BRASS.body));
        }
    }
    draw_sun(pen, (x, 16.0));
    for (radius, color) in DIAL {
        dot(pen, CENTRE, radius, color);
    }
    let (radii, count) = SUN;
    rays(pen, CENTRE, radii, (count, (0.0, 1.0)), solid(BRASS.body));
    pen.ring(CENTRE, 31.0, 1.2, BRASS.body, 1.0);
    draw_marks(pen);
    hands(pen, (CENTRE, DIAL[3].0), time, HANDS);
    dot(pen, CENTRE, 5.0, BRASS.deep);
    dot(pen, CENTRE, 3.8, BRASS.light);
}

/// Draws a wedge for each hour.
fn draw_marks(pen: &mut Pen<'_, '_>) {
    let [quarter, other] = MARKS;
    for hour in 0..super::HOURS {
        let is_big = hour.is_multiple_of(3);
        let (from, to, thin, wide) = if is_big { quarter } else { other };
        let turn = f64::from(hour) / f64::from(super::HOURS);
        // Half a width across at `out`, as a share of a turn.
        let at = |out: f64, half: f64| {
            point(CENTRE, out, turn + half / (out * std::f64::consts::TAU))
        };
        let wedge =
            [at(from, -thin), at(to, -wide), at(to, wide), at(from, thin)];
        pen.polygon(&wedge, solid(LACQUER));
    }
}
