//! The lights: a banker's lamp, a ring of light, light held in a glass
//! tube, and a plant under a dome that's lit from below. Their pictures
//! show them off; the light is drawn over that.

use super::{Area, Art, Pen, Rgb, area, ellipse, rgb};
use crate::canvas::Paint;

/// How one looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Brass and green glass.
    Banker,
    /// A ring on a stand.
    Ring,
    /// A glowing core in a tube.
    Tube,
    /// A plant under a dome.
    Terrarium,
}

/// What one is made of. Places are in units, from the middle of its foot,
/// down being positive.
struct Spec {
    /// The picture, and where it goes.
    png: &'static [u8],
    /// Where that is.
    picture: Area,
    /// The whole widget, with room for the light.
    room: Area,
    /// The light it throws: middle, radii, colour and strength.
    glow: ((f64, f64), (f64, f64), Rgb, f64),
    /// What a click works.
    body: Area,
}

/// The warm light of a bulb.
const WARM: Rgb = rgb(0xff, 0xd9, 0x8a);
/// The lit underside of the shade.
const BULB: Rgb = rgb(0xff, 0xf3, 0xc4);
/// That underside: its middle and radii.
const SHADE: ((f64, f64), (f64, f64)) = ((0.0, -158.0), (97.0, 8.0));
/// The light on the desk: its middle, radii and strength.
const POOL: ((f64, f64), (f64, f64), f64) = ((0.0, 2.0), (146.0, 12.0), 0.4);
/// The ring's light.
const CYAN: Rgb = rgb(0x5f, 0xf4, 0xff);
/// The tube's light.
const VIOLET: Rgb = rgb(0xc7, 0x7d, 0xff);
/// The terrarium's light.
const GREEN: Rgb = rgb(0x6d, 0xff, 0xb0);
/// The brightest part of a light.
const WHITE: Rgb = rgb(0xff, 0xff, 0xff);
/// The ring: its middle and radius.
const RING: ((f64, f64), f64) = ((0.0, -138.0), 78.0);
/// The ring's layers: how wide, which colour and how strong.
const RING_LAYERS: [(f64, Rgb, f64); 4] = [
    (22.0, CYAN, 0.16),
    (13.0, CYAN, 0.3),
    (6.0, CYAN, 1.0),
    (2.4, WHITE, 0.85),
];
/// The core in the tube: its middle, and the radii of its haze and of the
/// bright part.
const CORE: ((f64, f64), (f64, f64), (f64, f64)) =
    ((0.0, -68.0), (27.0, 50.0), (6.0, 28.0));
/// The light in the dome: middle, radii and strength.
const DOME: ((f64, f64), (f64, f64), f64) = ((0.0, -40.0), (50.0, 46.0), 0.45);
/// The lit strip in the dome's foot: its ends and width.
const STRIP: ([(f64, f64); 2], f64) = ([(-46.0, -8.0), (46.0, -8.0)], 3.0);

/// What `look` is made of.
const fn spec(look: Look) -> Spec {
    match look {
        Look::Banker => Spec {
            png: include_bytes!("../../../assets/props/lamp.png"),
            picture: area(-122.0, -238.0, 122.0, 14.0),
            room: area(-150.0, -270.0, 150.0, 16.0),
            glow: ((0.0, -135.0), (150.0, 135.0), WARM, 0.5),
            body: area(-118.0, -232.0, 118.0, 4.0),
        },
        Look::Ring => Spec {
            png: include_bytes!("../../../assets/props/ring-lamp.png"),
            picture: area(-92.0, -230.0, 92.0, 14.0),
            room: area(-140.0, -270.0, 140.0, 16.0),
            glow: ((0.0, -138.0), (140.0, 132.0), CYAN, 0.3),
            body: area(-88.0, -226.0, 88.0, 4.0),
        },
        Look::Tube => Spec {
            png: include_bytes!("../../../assets/props/core.png"),
            picture: area(-60.0, -138.0, 60.0, 14.0),
            room: area(-90.0, -160.0, 90.0, 16.0),
            glow: ((0.0, -72.0), (90.0, 88.0), VIOLET, 0.4),
            body: area(-34.0, -134.0, 34.0, 4.0),
        },
        Look::Terrarium => Spec {
            png: include_bytes!("../../../assets/props/terrarium.png"),
            picture: area(-66.0, -150.0, 66.0, 14.0),
            room: area(-90.0, -160.0, 90.0, 16.0),
            glow: ((0.0, -60.0), (90.0, 76.0), GREEN, 0.25),
            body: area(-60.0, -146.0, 60.0, 4.0),
        },
    }
}

/// `inner` as seen from the top left of `room`.
fn inside(room: Area, inner: Area) -> Area {
    area(
        inner.x0 - room.x0,
        inner.y0 - room.y0,
        inner.x1 - room.x0,
        inner.y1 - room.y0,
    )
}

/// The widget's size.
pub fn size(look: Look) -> (f64, f64) {
    let room = spec(look).room;
    (room.x1 - room.x0, room.y1 - room.y0)
}

/// Its picture.
pub fn art(look: Look) -> Art {
    let Spec {
        png, picture, room, ..
    } = spec(look);
    Art {
        png,
        area: inside(room, picture),
    }
}

/// What a click works.
pub fn body(look: Look) -> Area {
    let spec = spec(look);
    inside(spec.room, spec.body)
}

/// Draws the light it throws behind it, when `light` (0 to 1) of it's on.
pub fn draw_glow(pen: &mut Pen<'_, '_>, look: Look, light: f64) {
    let Spec { room, glow, .. } = spec(look);
    let (middle, radii, color, alpha) = glow;
    let at = |(x, y): (f64, f64)| (x - room.x0, y - room.y0);
    let paint = |color, alpha: f64| Paint {
        color,
        alpha: alpha * light,
    };
    pen.glow(at(middle), radii, paint(color, alpha));
    if look == Look::Banker {
        let (middle, radii, alpha) = POOL;
        pen.glow(at(middle), radii, paint(WARM, alpha));
    }
}

/// Draws what shines on it, when `light` (0 to 1) of it's on.
pub fn draw_light(pen: &mut Pen<'_, '_>, look: Look, light: f64) {
    if light <= 0.0 {
        return;
    }
    let room = spec(look).room;
    let at = |(x, y): (f64, f64)| (x - room.x0, y - room.y0);
    let paint = |color, alpha: f64| Paint {
        color,
        alpha: alpha * light,
    };
    match look {
        Look::Banker => {
            // Only the half below the shade's rim shows.
            let (middle, radii) = SHADE;
            let (x, rim) = at(middle);
            let mut under = ellipse((x, rim), radii);
            under.retain(|(_, y)| *y >= rim);
            pen.polygon(&under, paint(BULB, 1.0));
        }
        Look::Ring => {
            let (middle, radius) = RING;
            for (width, color, alpha) in RING_LAYERS {
                let alpha = alpha * light;
                pen.ring(at(middle), radius, width, color, alpha);
            }
        }
        Look::Tube => {
            let (middle, haze, bright) = CORE;
            pen.glow(at(middle), haze, paint(VIOLET, 1.0));
            pen.glow(at(middle), haze, paint(VIOLET, 0.6));
            let core = ellipse(at(middle), bright);
            pen.polygon(&core, paint(WHITE, 1.0));
        }
        Look::Terrarium => {
            let (middle, radii, alpha) = DOME;
            pen.glow(at(middle), radii, paint(GREEN, alpha));
            let (ends, width) = STRIP;
            pen.line_width(&ends.map(at), width, paint(GREEN, 1.0));
        }
    }
}
