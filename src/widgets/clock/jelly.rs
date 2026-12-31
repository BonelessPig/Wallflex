//! The see-through plastic clock: a round one with its gears showing.

use super::{Time, dot, hands, point, rgb};
use crate::canvas::{Paint, mix};
use crate::color::Rgb;
use crate::widgets::clock::Hand;
use crate::widgets::gel::{self, Tint};
use crate::widgets::props::ellipse;
use crate::widgets::{INK, Pen};

/// Its width and height.
pub const SIZE: (f64, f64) = (176.0, 176.0);
/// The middle of it.
const CENTRE: (f64, f64) = (88.0, 86.0);
/// The case's radius, and its face's.
const RADII: (f64, f64) = (84.0, 68.0);
/// The case.
const CASE: Tint = gel::BONDI;
/// The face, clear enough to see the gears through.
const FACE: Rgb = rgb(0xF4, 0xFC, 0xFF);
/// A gear, as [`GEARS`] says.
type Gear = ((f64, f64), f64, u32, f64, Rgb);
/// The gears: middle, radius, teeth, how far they're turned, and colour.
const GEARS: [Gear; 3] = [
    ((68.0, 104.0), 26.0, 16, 0.0, gel::GRAPE.body),
    ((110.0, 92.0), 19.0, 12, 0.02, gel::LEAF.body),
    ((116.0, 60.0), 15.0, 10, 0.05, gel::TANGERINE.body),
];
/// How solid the gears look.
const GEAR_ALPHA: f64 = 0.4;
/// The dots for the hours: how far out, and their radii, the quarters'
/// first.
const DOTS: (f64, f64, f64) = (57.0, 5.2, 3.6);
/// Their colours, over and over.
const CANDY: [Rgb; 6] = [
    gel::BERRY.body,
    gel::TANGERINE.body,
    gel::LEAF.body,
    gel::BONDI.body,
    gel::BLUE.body,
    gel::GRAPE.body,
];
/// The pear on its face, and its size.
const PEAR: ((f64, f64), f64) = ((88.0, 53.0), 8.5);
/// How many hours there are, and in a quarter of the way round.
const HOURS: (u8, u8) = (12, 3);
/// The hands.
const HANDS: [Hand; 3] = [
    (0.0, 0.5, 6.4, gel::BERRY.body),
    (0.0, 0.76, 4.6, gel::BLUE.body),
    (0.18, 0.84, 1.6, gel::TANGERINE.body),
];
/// The shine on it: how far over the middle, and its radii.
const SHINE: (f64, f64, f64) = (52.0, 50.0, 22.0);

/// Draws it.
pub fn draw(pen: &mut Pen<'_, '_>, time: Time) {
    let (x, y) = CENTRE;
    let (case, face) = RADII;
    pen.circle((x, y + 2.5), case, Rgb::BLACK, 0.25);
    pen.circle(CENTRE, case, CASE.deep, 0.9);
    pen.circle(CENTRE, case - 1.4, CASE.body, 0.85);
    pen.ring(CENTRE, case - 2.4, 1.6, CASE.light, 0.9);
    pen.ring(CENTRE, face + 1.0, 2.4, CASE.deep, 0.5);
    pen.circle(CENTRE, face, FACE, 0.93);
    for (middle, radius, teeth, turned, color) in GEARS {
        draw_gear(pen, (middle, radius), teeth, turned, color);
    }
    let (at, size) = PEAR;
    let color = CASE.body;
    gel::draw_pear(pen, at, size, Paint { color, alpha: 0.9 });
    let (out, big, small) = DOTS;
    let (hours, quarter) = HOURS;
    for (hour, color) in (0..hours).zip(CANDY.into_iter().cycle()) {
        let turn = f64::from(hour) / f64::from(hours);
        let is_big = hour.is_multiple_of(quarter);
        let radius = if is_big { big } else { small };
        let at = point(CENTRE, out, turn);
        dot(pen, at, radius, mix(Rgb::BLACK, color, 0.2));
        dot(pen, at, radius - 0.8, color);
        let lit = (at.0, at.1 - radius * 0.4);
        pen.circle(lit, radius * 0.4, INK, 0.75);
    }
    hands(pen, (CENTRE, face), time, HANDS);
    dot(pen, CENTRE, 5.6, gel::TANGERINE.body);
    pen.circle((x, y - 1.8), 2.4, INK, 0.7);
    let (up, across, down) = SHINE;
    let gloss = ellipse((x, y - up), (across, down));
    let (color, alpha) = (INK, 0.3);
    pen.polygon(&gloss, Paint { color, alpha });
}

/// Draws a gear with this many teeth, `turned` this share of a turn.
fn draw_gear(
    pen: &mut Pen<'_, '_>,
    (middle, radius): ((f64, f64), f64),
    teeth: u32,
    turned: f64,
    color: Rgb,
) {
    /// Where a tooth's corners are on the way to the next one, and how far
    /// out, as a share of the radius.
    const TOOTH: [(f64, f64); 4] =
        [(0.0, 0.84), (0.15, 1.0), (0.45, 1.0), (0.6, 0.84)];
    let corners: Vec<_> = (0..teeth)
        .flat_map(|tooth| {
            TOOTH.map(|(along, out)| {
                let turn = (f64::from(tooth) + along) / f64::from(teeth);
                point(middle, radius * out, turn + turned)
            })
        })
        .collect();
    let alpha = GEAR_ALPHA;
    pen.polygon(&corners, Paint { color, alpha });
    pen.circle(middle, radius * 0.6, FACE, 0.6);
    pen.circle(middle, radius * 0.2, color, alpha);
}
