//! The security camera widget. It's off whenever Wallflex starts; a click
//! turns it on, and then the TVs' security camera channel shows the PC's
//! camera. Another click turns it off, which closes that at once.

use super::book::ICON;
use super::gel::{self, Gel};
use super::props::ellipse;
use super::rustic::{Boards, Trim};
use super::{Action, Align, INK, Pen, deco, projector, rustic};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;

/// How it looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraLook {
    /// An old enamelled one on a bracket, looking straight at you.
    #[default]
    Wall,
    /// One in light, above a small projector.
    Hologram,
    /// A ball of see-through plastic on a stand, or what goes with the
    /// other looks.
    Gel(Gel),
}

impl CameraLook {
    /// Each of them.
    pub const ALL: [Self; 8] = [
        Self::Wall,
        Self::Hologram,
        Self::Gel(Gel::Jelly),
        Self::Gel(Gel::Brat),
        Self::Gel(Gel::Deco),
        Self::Gel(Gel::Pirate),
        Self::Gel(Gel::West),
        Self::Gel(Gel::Beach),
    ];

    /// The one the config calls `style`, if there is one.
    pub fn named(style: Option<&str>) -> Option<Self> {
        match style {
            None | Some(crate::skin::NONE) => Some(Self::Wall),
            Some("hologram") => Some(Self::Hologram),
            Some(style) => Gel::named(style).map(Self::Gel),
        }
    }
}

/// The old camera's width and height.
const SIZE: (f64, f64) = (92.0, 100.0);
/// A colour.
const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}
/// An area.
const fn area(x0: f64, y0: f64, x1: f64, y1: f64) -> Area {
    Area { x0, y0, x1, y1 }
}
/// A grey.
const fn grey(level: u8) -> Rgb {
    rgb(level, level, level)
}
/// Parts of the case from back to front: where each is, how round its
/// corners are, and its colour at the top and at the bottom.
const CASE: [(Area, f64, Rgb, Rgb); 8] = [
    // The bracket: its plate, the stem and the knob that locks it.
    (area(30.0, 1.0, 62.0, 7.0), 2.0, grey(0xb8), grey(0x5e)),
    (area(41.0, 7.0, 51.0, 19.0), 0.0, grey(0x8e), grey(0x4c)),
    (area(36.0, 10.0, 56.0, 16.0), 3.0, grey(0xc6), grey(0x56)),
    // The case, with a dark edge, and the front set into it.
    (
        area(5.0, 17.0, 87.0, 82.0),
        8.0,
        rgb(0x8a, 0x7f, 0x66),
        rgb(0x5c, 0x53, 0x40),
    ),
    (
        area(6.0, 18.0, 86.0, 81.0),
        7.0,
        rgb(0xf3, 0xec, 0xd8),
        rgb(0xb7, 0xab, 0x8e),
    ),
    (
        area(11.0, 27.0, 81.0, 77.0),
        4.0,
        rgb(0x8f, 0x84, 0x6a),
        rgb(0xee, 0xe6, 0xd0),
    ),
    (
        area(12.0, 28.0, 80.0, 76.0),
        3.5,
        rgb(0xd2, 0xc8, 0xae),
        rgb(0xc2, 0xb7, 0x9b),
    ),
    // The visor's shadow on it.
    (
        area(12.0, 28.0, 80.0, 31.0),
        2.0,
        rgb(0xa2, 0x97, 0x7c),
        rgb(0xc6, 0xbb, 0xa0),
    ),
];
/// The lens' middle.
const LENS: (f64, f64) = (46.0, 53.0);
/// The lens from the outside in: each ring's radius and colour.
const BARREL: [(f64, Rgb); 8] = [
    (22.5, rgb(0x6d, 0x64, 0x50)),
    (21.8, grey(0xe4)),
    (20.6, grey(0x9c)),
    (19.4, grey(0x5a)),
    (18.4, grey(0x1c)),
    (16.6, grey(0x34)),
    (15.8, grey(0x16)),
    (13.4, grey(0x3c)),
];
/// The glass from the outside in, while it's on.
const GLASS: [(f64, Rgb); 5] = [
    (12.8, rgb(0x14, 0x1c, 0x34)),
    (10.6, rgb(0x20, 0x33, 0x5e)),
    (8.4, rgb(0x2c, 0x2a, 0x5c)),
    (6.0, rgb(0x16, 0x14, 0x30)),
    (3.6, rgb(0x04, 0x05, 0x0a)),
];
/// Its shutter while it's off: the blades and the lines between them.
const SHUTTER: (Rgb, Rgb) = (grey(0x2e), grey(0x12));
/// How many blades that has.
const BLADES: u32 = 6;
/// The light on the glass: from its middle, how big and how strong.
const SHINE: [((f64, f64), f64, f64); 3] = [
    ((-4.6, -5.0), 2.8, 0.5),
    ((-1.4, -7.6), 1.1, 0.4),
    ((4.6, 5.2), 1.7, 0.16),
];
/// The screws.
const SCREWS: [(f64, f64); 3] = [(16.5, 34.5), (16.5, 65.5), (75.5, 71.5)];
/// A screw's radius, and half its slot.
const SCREW: (f64, f64) = (1.7, 1.1);
/// The stripes under the lens: their colours, where the first starts, the
/// size of each and how far apart they are.
const STRIPES: [Rgb; 4] = [
    rgb(0xc2, 0x45, 0x2d),
    rgb(0xe0, 0xa0, 0x30),
    rgb(0x4f, 0x8a, 0x54),
    rgb(0x3a, 0x6e, 0xa5),
];
/// Where the first stripe starts and its size.
const STRIPE: Area = area(15.0, 70.0, 17.4, 73.6);
/// How far it is from one stripe to the next.
const STRIPE_STEP: f64 = 3.2;
/// The lamp: where it is and its radius, and how far its glow reaches.
const LAMP: ((f64, f64), f64, f64) = ((74.5, 35.5), 2.4, 6.5);
/// The lamp's colours, on and off.
const LAMP_COLOR: (Rgb, Rgb) = (
    Rgb {
        r: 0xff,
        g: 0x3b,
        b: 0x30,
    },
    grey(0x4a),
);
/// How much lighter it is when pointed at.
const GLOW: f64 = 0.2;
/// What it says underneath: where and how big.
const WORDS: ((f64, f64), f64) = ((46.0, 95.0), 11.0);
/// The plastic one: the ball's middle and radius.
const BALL: ((f64, f64), f64) = ((46.0, 39.0), 35.0);
/// How big its lens' barrel is beside the old camera's.
const EYE: f64 = 0.86;
/// The shine on the ball: how far over its middle, and its radii.
const BALL_SHINE: (f64, f64, f64) = (26.0, 19.0, 6.0);
/// The Art Deco one's sun, behind the ball: how far its rays reach, long
/// and short, and how many of each there are.
const SUN: ((f64, f64), u32) = ((38.0, 33.5), 16);
/// The rings of its face from the outside in.
const FACE: [(f64, Rgb); 4] = [
    (28.5, deco::BRASS.deep),
    (27.6, deco::BRASS.body),
    (25.4, deco::EMERALD),
    (20.8, deco::BRASS.light),
];
/// Its steps from the top: half of each one's width, its top and bottom.
const FEET: [(f64, f64, f64); 3] =
    [(12.0, 64.0, 72.0), (20.0, 70.0, 77.0), (29.0, 76.0, 83.0)];
/// Where its lamp is.
const BALL_LAMP: (f64, f64) = (69.0, 60.0);
/// Where the Art Deco one's is.
const SUN_LAMP: (f64, f64) = (46.0, 79.5);
/// What it stands on.
const STAND: Area = area(24.0, 68.0, 68.0, 83.0);
/// The hologram's lamp, in the icon's square.
const LIGHT_LAMP: (f64, f64) = (34.0, 16.0);
/// The hologram's lens: its middle, and the radius of each ring.
const LIGHT_LENS: ((f64, f64), [f64; 2]) = ((22.0, 25.0), [8.5, 3.5]);

/// The widget's size in design units.
pub fn size(look: CameraLook) -> (f64, f64) {
    match look {
        CameraLook::Wall | CameraLook::Gel(_) => SIZE,
        CameraLook::Hologram => projector::SIZE,
    }
}

/// Draws it, brighter when `hovered`, and makes it clickable. Its lamp is
/// red while it's `on`.
pub fn draw(pen: &mut Pen<'_, '_>, look: CameraLook, on: bool, hovered: bool) {
    match look {
        CameraLook::Wall => draw_wall(pen, on, hovered),
        CameraLook::Gel(Gel::Deco) => draw_sun(pen, on, hovered),
        CameraLook::Gel(gel) => match rustic::of(gel) {
            Some(boards) => draw_rustic(pen, boards, on, hovered),
            None => draw_ball(pen, gel, on, hovered),
        },
        CameraLook::Hologram => {
            projector::draw(pen, hovered, Action::Camera, draw_lines);
            let (x, y) = LIGHT_LAMP;
            let left = f64::midpoint(projector::SIZE.0, -ICON);
            draw_lamp(pen, (left + x, 3.0 + y), on);
        }
    }
}

/// Draws the old camera, looking at you.
fn draw_wall(pen: &mut Pen<'_, '_>, on: bool, hovered: bool) {
    let glow = if hovered { GLOW } else { 0.0 };
    let lit = |color| mix(INK, color, glow);
    let solid = |color| Paint {
        color: lit(color),
        alpha: 1.0,
    };
    for (part, corner, top, bottom) in CASE {
        pen.shaded_box(part, corner, |down| lit(mix(bottom, top, down)));
    }
    for (x, y) in SCREWS {
        let (radius, slot) = SCREW;
        pen.circle((x, y), radius, lit(grey(0x7a)), 1.0);
        let line = [(x - slot, y - slot), (x + slot, y + slot)];
        pen.line_width(&line, slot / 2.0, solid(grey(0x3a)));
    }
    let mut stripe = STRIPE;
    for color in STRIPES {
        pen.fill(stripe, solid(color));
        stripe.x0 += STRIPE_STEP;
        stripe.x1 += STRIPE_STEP;
    }
    for (radius, color) in BARREL {
        pen.circle(LENS, radius, lit(color), 1.0);
    }
    draw_glass(pen, on);
    draw_lamp(pen, LAMP.0, on);
    draw_words(pen, on, hovered);
}

/// Says whether it's `on`, if it is or it's `hovered`, and makes it all
/// clickable.
fn draw_words(pen: &mut Pen<'_, '_>, on: bool, hovered: bool) {
    if on || hovered {
        let words = if on { "CAMERA ON" } else { "CAMERA OFF" };
        let (at, size) = WORDS;
        pen.text(at, size, 1.0, Align::Center, words);
    }
    pen.hit(area(0.0, 0.0, SIZE.0, SIZE.1), Action::Camera);
}

/// Draws the ball of see-through plastic with the same lens, looking at
/// you.
fn draw_ball(pen: &mut Pen<'_, '_>, gel: Gel, on: bool, hovered: bool) {
    let glow = if hovered { GLOW } else { 0.0 };
    let tint = gel.tint(gel::BERRY);
    let foot = gel.tint(gel::BLUE);
    gel::plastic(pen, STAND, 5.0, foot, 0.85);
    let (middle, radius) = BALL;
    let (x, y) = middle;
    pen.circle(middle, radius, tint.deep, 0.9);
    let body = mix(INK, tint.body, glow);
    pen.circle(middle, radius - 1.2, body, 0.82);
    let light = Paint {
        color: tint.light,
        alpha: 0.9,
    };
    pen.glow((x, y + radius * 0.5), (radius * 0.8, radius * 0.5), light);
    pen.ring(middle, radius - 1.8, 1.0, tint.light, 0.8);
    let origin = pen.origin;
    pen.origin.1 += y - LENS.1;
    for (radius, color) in BARREL {
        pen.circle(LENS, radius * EYE, mix(INK, color, glow), 1.0);
    }
    draw_glass(pen, on);
    pen.origin = origin;
    let (up, across, down) = BALL_SHINE;
    let gloss = ellipse((x, y - up), (across, down));
    let color = INK;
    pen.polygon(&gloss, Paint { color, alpha: 0.6 });
    draw_lamp(pen, BALL_LAMP, on);
    draw_words(pen, on, hovered);
}

/// Draws the same lens in a sun of brass on a stepped foot, looking at
/// you.
fn draw_sun(pen: &mut Pen<'_, '_>, on: bool, hovered: bool) {
    let glow = if hovered { GLOW } else { 0.0 };
    let lit = |color| mix(INK, color, glow);
    let (middle, _) = BALL;
    let (x, y) = middle;
    for (half, top, bottom) in FEET {
        let step = area(x - half, top, x + half, bottom);
        pen.fill(step, deco::solid(lit(deco::BRASS.body)));
        let inner = area(x - half + 1.2, top + 1.8, x + half - 1.2, bottom);
        pen.fill(inner, deco::solid(lit(deco::LACQUER)));
    }
    let ((long, short), count) = SUN;
    let half = 0.5 / f64::from(count);
    let (gold, enamel) = (deco::BRASS.body, deco::EMERALD);
    let round = (count, (0.0, 1.0));
    deco::rays(pen, middle, (20.0, long), round, deco::solid(lit(gold)));
    let between = (count, (half, 1.0 + half));
    deco::rays(
        pen,
        middle,
        (20.0, short),
        between,
        deco::solid(lit(enamel)),
    );
    for (radius, color) in FACE {
        pen.circle(middle, radius, lit(color), 1.0);
    }
    let origin = pen.origin;
    pen.origin.1 += y - LENS.1;
    for (radius, color) in BARREL {
        pen.circle(LENS, radius * EYE, lit(color), 1.0);
    }
    draw_glass(pen, on);
    pen.origin = origin;
    draw_lamp(pen, SUN_LAMP, on);
    draw_words(pen, on, hovered);
}

/// Draws the same lens in a ship's wheel, a sheriff's star or a starfish,
/// on a board, looking at you.
fn draw_rustic(
    pen: &mut Pen<'_, '_>,
    boards: &Boards,
    on: bool,
    hovered: bool,
) {
    let glow = if hovered { GLOW } else { 0.0 };
    let lit = |color| mix(INK, color, glow);
    let (middle, _) = BALL;
    let (x, y) = middle;
    let foot = area(x - 27.0, 74.0, x + 27.0, 83.0);
    rustic::board(pen, foot, boards.wood, false);
    match boards.trim {
        Trim::Rope => {
            let wheel = (16.0, 27.0, 6.5, 35.0);
            rustic::draw_wheel(pen, middle, wheel, hovered);
        }
        trim => {
            let soft = trim == Trim::Bamboo;
            let star = (x, y + 1.0);
            rustic::draw_star(pen, star, 37.0, soft, hovered);
        }
    }
    pen.circle(middle, 21.6, boards.metal.deep, 1.0);
    pen.circle(middle, 20.6, lit(boards.metal.body), 1.0);
    let origin = pen.origin;
    pen.origin.1 += y - LENS.1;
    for (radius, color) in BARREL {
        pen.circle(LENS, radius * EYE, lit(color), 1.0);
    }
    draw_glass(pen, on);
    pen.origin = origin;
    draw_lamp(pen, SUN_LAMP, on);
    draw_words(pen, on, hovered);
}

/// Draws the glass of its lens, or while it's off the shutter behind that.
fn draw_glass(pen: &mut Pen<'_, '_>, on: bool) {
    let (x, y) = LENS;
    let whole = GLASS.map(|(radius, _)| radius).into_iter();
    let whole = whole.fold(0.0, f64::max);
    if on {
        for (radius, color) in GLASS {
            pen.circle(LENS, radius, color, 1.0);
        }
    } else {
        let (blade, gap) = SHUTTER;
        pen.circle(LENS, whole, blade, 1.0);
        let turn = |blade: u32| {
            let share = f64::from(blade) / f64::from(BLADES);
            let (sin, cos) = (share * std::f64::consts::TAU).sin_cos();
            (x + sin * whole, y - cos * whole)
        };
        // Each edge ends partway along the next, as the blades overlap.
        for n in 0..BLADES {
            let (from, next) = (turn(n), turn(n.saturating_add(2)));
            let to =
                (f64::midpoint(from.0, next.0), f64::midpoint(from.1, next.1));
            let ink = Paint {
                color: gap,
                alpha: 1.0,
            };
            pen.line_width(&[from, to], 0.8, ink);
        }
    }
    for ((right, down), radius, alpha) in SHINE {
        pen.circle((x + right, y + down), radius, INK, alpha);
    }
}

/// Draws the camera, looking at you, as lines this wide.
fn draw_lines(pen: &mut Pen<'_, '_>, width: f64, ink: Paint) {
    let shapes: [&[(f64, f64)]; 3] = [
        // The case, the stem and the plate it hangs from.
        &[
            (5.0, 11.0),
            (39.0, 11.0),
            (39.0, 39.0),
            (5.0, 39.0),
            (5.0, 11.0),
        ],
        &[(22.0, 11.0), (22.0, 5.0)],
        &[(14.0, 5.0), (30.0, 5.0)],
    ];
    for line in shapes {
        pen.line_width(line, width, ink);
    }
    let (middle, rings) = LIGHT_LENS;
    for radius in rings {
        pen.ring(middle, radius, width, ink.color, ink.alpha);
    }
}

/// Draws the lamp at `at`, glowing red while it's `on`.
fn draw_lamp(pen: &mut Pen<'_, '_>, at: (f64, f64), on: bool) {
    let (_, radius, reach) = LAMP;
    let (red, dark) = LAMP_COLOR;
    if on {
        for share in [1.0, 0.7] {
            pen.circle(at, reach * share, red, 0.25);
        }
    }
    pen.circle(at, radius, if on { red } else { dark }, 1.0);
}

#[cfg(test)]
mod tests {
    use super::CameraLook;
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::widgets::{Action, Dashboard, Widget};

    #[test]
    fn a_click_works_it_and_its_lamp_shows() {
        for look in CameraLook::ALL {
            let mut dashboard = Dashboard::default();
            dashboard.tvs.set_camera_there(true);
            let widget = Widget::Camera(look);
            let draw = |dashboard: &Dashboard| {
                let (width, height) = dashboard.size(widget);
                assert!(width <= 100.0 && height <= 100.0);
                let mut pixels = vec![0; 100 * 100];
                let mut canvas = Canvas::new(100, 100, &mut pixels).unwrap();
                canvas.fill(Rgb::BLACK);
                let drawing =
                    dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
                assert_eq!(drawing.hits[0].action, Action::Camera);
                pixels
            };
            let off = draw(&dashboard);
            dashboard.tvs.switch_camera();
            assert_ne!(draw(&dashboard), off);
        }
    }
}
