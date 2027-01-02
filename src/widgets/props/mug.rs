//! A mug to sip from: it's lifted, tipped and put back a little emptier.
//! Once it's empty, a click fills it.

use super::{Area, Art, Pen, Picture, Rgb, area, ellipse, rgb, smooth, turned};
use crate::canvas::Paint;
use crate::image::Image;

/// How one looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A coffee mug.
    Mug,
    /// A cup of something that glows.
    Cup,
    /// A clear one with something pink and fizzy.
    Tumbler,
    /// A lime one.
    Lime,
    /// A champagne glass.
    Coupe,
    /// A wooden tankard of ale.
    Tankard,
    /// A tin cup of coffee.
    Tin,
    /// A drink in a coconut.
    Coconut,
}

/// How many sips are in one.
pub const SIPS: u8 = 4;
/// How long a sip takes, in seconds.
pub const SIP: f64 = 1.9;
/// The widget's size, with room to lift it.
pub const SIZE: (f64, f64) = (104.0, 140.0);
/// What a click works.
pub const BODY: Area = area(24.0, 76.0, 96.0, 134.0);
/// Where the middle of its picture is, and half that picture's side.
const MIDDLE: ((f64, f64), f64) = ((52.0, 107.0), 45.0);
/// The middle of its rim, from there, and the rim's radii.
const RIM: ((f64, f64), (f64, f64)) = ((0.0, -22.5), (20.0, 4.2));
/// How much smaller the drink's surface is than the rim, and how far down
/// it is when it's nearly empty.
const INSIDE: (f64, f64) = (0.88, 2.6);
/// How far a sip lifts it, and how far over it tips (to the left, away
/// from its handle), in radians.
const LIFT: (f64, f64) = (40.0, -0.95);
/// When it's up and when it starts coming down, as shares of a sip; then
/// the same for being tipped.
const TIMES: [(f64, f64, f64, f64); 2] =
    [(0.0, 0.3, 0.72, 1.0), (0.2, 0.42, 0.64, 0.84)];
/// Its shadow: middle, radii and strength.
const SHADOW: ((f64, f64), (f64, f64), f64) = ((52.0, 131.0), (32.0, 6.0), 0.6);
/// The steam: where each wisp starts, and its strength when it's full.
const STEAM: ([f64; 2], f64) = ([45.0, 58.0], 0.34);
/// A wisp from its bottom to its top, how far it sways, and how many steps
/// it's drawn in.
const WISP: (f64, f64, f64, u32) = (78.0, 46.0, 3.4, 14);
/// White.
const WHITE: Rgb = rgb(0xff, 0xff, 0xff);

/// Its picture.
pub fn art(look: Look) -> Art {
    let ((x, y), half) = MIDDLE;
    let png: &[u8] = match look {
        Look::Mug => include_bytes!("../../../assets/props/mug.png"),
        Look::Cup => include_bytes!("../../../assets/props/cup.png"),
        Look::Tumbler => {
            include_bytes!("../../../assets/props/tumbler.png")
        }
        Look::Lime => {
            include_bytes!("../../../assets/props/lime-cup.png")
        }
        Look::Coupe => include_bytes!("../../../assets/props/coupe.png"),
        Look::Tankard => {
            include_bytes!("../../../assets/props/tankard.png")
        }
        Look::Tin => include_bytes!("../../../assets/props/tin-cup.png"),
        Look::Coconut => {
            include_bytes!("../../../assets/props/coconut.png")
        }
    };
    Art {
        png: Picture::BuiltIn(png),
        area: area(x - half, y - half, x + half, y + half),
    }
}

/// The colours of its inside and of what's in it.
fn colors(look: Look) -> (Rgb, Rgb) {
    match look {
        Look::Mug => (rgb(0xa8, 0x9d, 0x82), rgb(0x3a, 0x21, 0x12)),
        Look::Cup => (rgb(0x0d, 0x12, 0x19), rgb(0x5f, 0xf4, 0xff)),
        Look::Tumbler => (rgb(0xc4, 0xdf, 0xea), rgb(0xff, 0x6a, 0x9c)),
        Look::Lime => (rgb(0x3f, 0x66, 0x00), rgb(0xc8, 0xff, 0x2e)),
        Look::Coupe => (rgb(0xb9, 0xcd, 0xc4), rgb(0xf0, 0xc9, 0x5c)),
        Look::Tankard => (rgb(0x2b, 0x18, 0x0b), rgb(0xf0, 0xd9, 0x9a)),
        Look::Tin => (rgb(0x16, 0x2c, 0x46), rgb(0x3a, 0x21, 0x12)),
        Look::Coconut => (rgb(0xff, 0xf7, 0xe6), rgb(0xff, 0xd9, 0x7a)),
    }
}

/// How far along going up and coming back down something is.
fn there_and_back(at: f64, (from, up, back, to): (f64, f64, f64, f64)) -> f64 {
    let rise = smooth((at - from) / (up - from));
    let fall = smooth((at - back) / (to - back));
    rise - fall
}

/// Whether it's tipped this many seconds into a sip.
pub fn is_tipped(seconds: f64) -> bool {
    let [_, (_, over, ..)] = TIMES;
    seconds / SIP >= over
}

/// Draws it, `level` (0 to 1) full and maybe some seconds into a `sip`.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    look: Look,
    image: Option<&Image>,
    (level, sip): (f64, Option<f64>),
) {
    let [lifting, tipping] = TIMES;
    let at = sip.map_or(0.0, |seconds| seconds / SIP);
    let lift = there_and_back(at, lifting);
    let angle = there_and_back(at, tipping) * LIFT.1;
    let ((x, y), half) = MIDDLE;
    let middle = (x, y - lift * LIFT.0);
    let (shadow, radii, alpha) = SHADOW;
    let black = Paint {
        color: Rgb::BLACK,
        alpha: alpha * (1.0 - lift * 0.7),
    };
    pen.glow(shadow, radii, black);
    if let Some(image) = image {
        pen.image_turned(middle, half, angle, (image, 1.0));
    }
    let ((right, down), (across, tall)) = RIM;
    let (smaller, deep) = INSIDE;
    let rim = (middle.0 + right, middle.1 + down);
    let (empty, drink) = colors(look);
    let drink = pen.colors.liquid.unwrap_or(drink);
    let mut oval = |down: f64, share: f64, color: Rgb| {
        let points =
            ellipse((rim.0, rim.1 + down), (across * share, tall * share));
        let points = turned(&points, middle, angle);
        pen.polygon(&points, Paint { color, alpha: 1.0 });
    };
    oval(0.0, 1.0, empty);
    if level > 0.02 {
        // It narrows as it goes down.
        let share = smaller * (0.6 + 0.4 * level);
        oval((1.0 - level) * deep * 0.4, share, drink);
    }
    let cold = matches!(look, Look::Coupe | Look::Tankard | Look::Coconut);
    if sip.is_none() && !cold {
        draw_steam(pen, level);
    }
}

/// Draws the steam off a drink that's `level` (0 to 1) full.
fn draw_steam(pen: &mut Pen<'_, '_>, level: f64) {
    let (wisps, alpha) = STEAM;
    let (bottom, top, sway, steps) = WISP;
    let step = |n: u32| f64::from(n) / f64::from(steps);
    for x in wisps {
        let point = |n: u32| {
            let up = step(n);
            let side = (up * std::f64::consts::TAU).sin() * sway;
            (x + side, bottom + (top - bottom) * up)
        };
        // It thins out at both ends.
        for n in 0..steps {
            let strength = (step(n) * std::f64::consts::PI).sin();
            let ink = Paint {
                color: WHITE,
                alpha: alpha * level * strength,
            };
            let ends = [point(n), point(n.saturating_add(1))];
            pen.line_width(&ends, 2.6, ink);
        }
    }
}
