//! The looks made of boards: a pirate's ship ("pirate"), the Wild West
//! ("west") and a hut on the beach ("beach"). `gel.rs` hands their panes
//! and buttons over to this; each is a [`Boards`] with its colours, and a
//! [`Trim`] that says what holds it together.

use serde::Deserialize;

use super::book::ICON;
use super::colors::ramp;
use super::gel::{self, Gel, Tint, inset, outline};
use super::props::ellipse;
use super::{Action, INK, Pen, whole};
use crate::canvas::{Area, Paint, mix, solid};
use crate::color::{Rgb, rgb};
use crate::dye::Ramp;

/// What's round a pane's edge, and with that whose look it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trim {
    /// Rope, with brass at the corners.
    Rope,
    /// A stitched seam, with iron at the corners.
    Stitches,
    /// Poles of bamboo, tied at the corners.
    Bamboo,
}

/// The sign on a pane, whose look it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sign {
    /// A skull and crossbones.
    Skull,
    /// A sheriff's star.
    Star,
    /// A palm.
    Palm,
    /// Nothing.
    None,
}

impl Sign {
    /// What a style's description calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Skull => "skull",
            Self::Star => "star",
            Self::Palm => "palm",
            Self::None => "none",
        }
    }
}

/// What a look is made of, and its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boards {
    /// What's round it.
    pub trim: Trim,
    /// Its sign.
    pub sign: Sign,
    /// The boards.
    pub wood: Tint,
    /// The dark part in the middle.
    pub screen: Rgb,
    /// What stands out on that.
    pub light: Rgb,
    /// Its metal, or its bamboo.
    pub metal: Tint,
    /// A bright colour, and that in the shade.
    pub accent: (Rgb, Rgb),
    /// A button: its ground, and its icon.
    pub button: (Rgb, Rgb),
}

/// Brass, as on a ship.
const BRASS: Tint = Tint {
    light: rgb(0xFB, 0xE9, 0xB4),
    body: rgb(0xD4, 0xA6, 0x46),
    deep: rgb(0x6F, 0x4A, 0x12),
};
/// A pirate's ship.
pub const PIRATE: Boards = Boards {
    trim: Trim::Rope,
    sign: Sign::Skull,
    wood: Tint {
        light: rgb(0x96, 0x68, 0x3D),
        body: rgb(0x64, 0x40, 0x1F),
        deep: rgb(0x2B, 0x18, 0x0B),
    },
    screen: rgb(0x0C, 0x14, 0x18),
    light: rgb(0xFF, 0xD9, 0x86),
    metal: BRASS,
    accent: (rgb(0xB0, 0x2C, 0x2C), rgb(0x6A, 0x16, 0x16)),
    button: (rgb(0xE0, 0xB4, 0x52), rgb(0x3A, 0x22, 0x08)),
};
/// The Wild West.
pub const WEST: Boards = Boards {
    trim: Trim::Stitches,
    sign: Sign::Star,
    wood: Tint {
        light: rgb(0xC9, 0x8F, 0x58),
        body: rgb(0x98, 0x60, 0x2F),
        deep: rgb(0x47, 0x27, 0x10),
    },
    screen: rgb(0x1C, 0x11, 0x0B),
    light: rgb(0xFF, 0xB8, 0x62),
    metal: Tint {
        light: rgb(0xFB, 0xF7, 0xEE),
        body: rgb(0xB9, 0xB2, 0xA4),
        deep: rgb(0x4B, 0x46, 0x40),
    },
    accent: (rgb(0xD8, 0x5A, 0x32), rgb(0x84, 0x30, 0x18)),
    button: (rgb(0x7A, 0x42, 0x20), rgb(0xFF, 0xE6, 0xBD)),
};
/// A hut on the beach.
pub const BEACH: Boards = Boards {
    trim: Trim::Bamboo,
    sign: Sign::Palm,
    wood: Tint {
        light: rgb(0xFF, 0xFA, 0xF0),
        body: rgb(0xE6, 0xDC, 0xC6),
        deep: rgb(0xA1, 0x8D, 0x69),
    },
    screen: rgb(0x07, 0x2E, 0x36),
    light: rgb(0x4F, 0xE3, 0xD6),
    metal: Tint {
        light: rgb(0xF6, 0xDF, 0x9F),
        body: rgb(0xD9, 0xB0, 0x5A),
        deep: rgb(0x7C, 0x58, 0x20),
    },
    accent: (rgb(0xFF, 0x6B, 0x57), rgb(0xB4, 0x48, 0x2A)),
    button: (rgb(0x0F, 0x7F, 0x88), rgb(0xFF, 0xFF, 0xFF)),
};
/// Bone.
const BONE: Rgb = rgb(0xEF, 0xE3, 0xC4);
/// What shows through a skull's holes.
const HOLLOW: Rgb = rgb(0x1B, 0x12, 0x0A);
/// Rope: its shade, its body, the turns of it, and thread.
const ROPE: [Rgb; 4] = [
    rgb(0x3F, 0x2C, 0x14),
    rgb(0xC9, 0xA1, 0x65),
    rgb(0x7A, 0x58, 0x29),
    rgb(0xF0, 0xD4, 0xA0),
];
/// Leaves.
const LEAF: Rgb = rgb(0x2F, 0xB0, 0x66);

/// A pane: room for its shadow, how wide its boards are, its corners, and
/// how solid the dark part is.
const PANE: (f64, f64, f64, f64) = (3.0, 11.0, 5.0, 0.93);
/// Where the grain runs along a board, as shares of its width.
const GRAIN: [f64; 3] = [0.3, 0.55, 0.8];
/// The grain's opacity.
const GRAIN_ALPHA: f64 = 0.28;
/// How far apart the turns of a rope are, and how far each leans.
const TURNS: (f64, f64) = (4.6, 1.6);
/// How far apart stitches are, and how long each is.
const STITCHES: (f64, f64) = (7.0, 4.2);
/// How far apart the joints of a pole are, at least.
const JOINTS: f64 = 62.0;
/// The metal at a corner, the corner being at 0.
const PLATE: [(f64, f64); 5] = [
    (-1.0, -1.0),
    (19.0, -1.0),
    (13.0, 7.0),
    (7.0, 13.0),
    (-1.0, 19.0),
];
/// The rivets in that, and their radius.
const RIVETS: ([(f64, f64); 3], f64) =
    ([(4.0, 4.0), (12.5, 2.8), (2.8, 12.5)], 1.2);
/// The sign at a pane's foot: how big it is.
const SIGN: f64 = 7.5;
/// The radii of a button's rings, from the outside in.
const RINGS: [f64; 4] = [28.5, 27.4, 24.0, 22.6];
/// How wide a button's icon is drawn.
const ICON_LINE: f64 = 2.6;
/// How much lighter something is when pointed at.
const LIT: f64 = 0.22;

/// The boards `gel` is made of, if it is.
pub fn of(gel: Gel) -> Option<&'static Boards> {
    match gel {
        Gel::Pirate => Some(&PIRATE),
        Gel::West => Some(&WEST),
        Gel::Beach => Some(&BEACH),
        Gel::Own(own) => Some(&own.boards),
        Gel::Jelly | Gel::Brat | Gel::Deco => None,
    }
}

/// The colours of `from`, each with what it is in `to`.
pub fn ramps(from: &Boards, to: &Boards) -> Vec<(Ramp, Ramp)> {
    let flat = |color: Rgb| [color; 3];
    let accent = |(body, edge): (Rgb, Rgb)| [edge, body, body];
    vec![
        (ramp(from.wood), ramp(to.wood)),
        (ramp(from.metal), ramp(to.metal)),
        (accent(from.accent), accent(to.accent)),
        (flat(from.button.0), flat(to.button.0)),
        (flat(from.button.1), flat(to.button.1)),
        (flat(from.screen), flat(to.screen)),
        (flat(from.light), flat(to.light)),
    ]
}

/// The point `out` from `middle`, `turn` of the way round from the top.
pub fn point((x, y): (f64, f64), out: f64, turn: f64) -> (f64, f64) {
    let (across, up) = (turn * std::f64::consts::TAU).sin_cos();
    (x + across * out, y - up * out)
}

/// The corners of a star with this many points, `inner` being how far in
/// it goes between them as a share of its radius.
pub fn star(
    middle: (f64, f64),
    radius: f64,
    (points, inner): (u32, f64),
) -> Vec<(f64, f64)> {
    let corners = points.saturating_mul(2);
    (0..corners)
        .map(|n| {
            let out = if n.is_multiple_of(2) { 1.0 } else { inner };
            let turn = f64::from(n) / f64::from(corners);
            point(middle, radius * out, turn)
        })
        .collect()
}

/// Draws a board lying or, if `upright`, standing in `area`.
pub fn board(pen: &mut Pen<'_, '_>, area: Area, wood: Tint, upright: bool) {
    pen.fill(area, solid(wood.body));
    let (wide, tall) = (area.x1 - area.x0, area.y1 - area.y0);
    let light = if upright {
        Area {
            x1: area.x0 + wide * 0.16,
            ..area
        }
    } else {
        Area {
            y1: area.y0 + tall * 0.16,
            ..area
        }
    };
    pen.fill(light, solid(mix(wood.light, wood.body, 0.7)));
    let grain = Paint {
        color: wood.deep,
        alpha: GRAIN_ALPHA,
    };
    for share in GRAIN {
        let line = if upright {
            let x0 = area.x0 + wide * share;
            Area {
                x0,
                x1: x0 + 0.8,
                ..area
            }
        } else {
            let y0 = area.y0 + tall * share;
            Area {
                y0,
                y1: y0 + 0.8,
                ..area
            }
        };
        pen.fill(line, grain);
    }
}

/// How many steps of about `apart` fit in `long`.
fn steps(long: f64, apart: f64) -> impl Iterator<Item = f64> {
    let count = (long / apart).floor().max(1.0);
    std::iter::successors(Some(0.5), |n| Some(n + 1.0))
        .take_while(move |n| *n < count)
        .map(move |n| long * n / count)
}

/// Draws the marks of a rope or a seam along the sides of `area`.
/// `mark` is a mark's ends, along the side and across it.
fn marks(
    pen: &mut Pen<'_, '_>,
    area: Area,
    apart: f64,
    mark: [(f64, f64); 2],
    (width, paint): (f64, Paint),
) {
    let Area { x0, y0, x1, y1 } = area;
    for y in [y0, y1] {
        for along in steps(x1 - x0, apart) {
            let ends = mark.map(|(a, b)| (x0 + along + a, y + b));
            draw_mark(pen, ends, width, paint);
        }
    }
    for x in [x0, x1] {
        for along in steps(y1 - y0, apart) {
            let ends = mark.map(|(a, b)| (x + b, y0 + along + a));
            draw_mark(pen, ends, width, paint);
        }
    }
}

/// Draws one mark, unless it's outside what's being redrawn.
fn draw_mark(
    pen: &mut Pen<'_, '_>,
    ends: [(f64, f64); 2],
    width: f64,
    paint: Paint,
) {
    let [a, b] = ends;
    let area = Area {
        x0: a.0.min(b.0) - width,
        y0: a.1.min(b.1) - width,
        x1: a.0.max(b.0) + width,
        y1: a.1.max(b.1) + width,
    };
    if pen.reaches(area) {
        pen.line_width(&ends, width, paint);
    }
}

/// `area`'s outline, closed.
fn closed(area: Area, corner: f64) -> Vec<(f64, f64)> {
    let mut line = outline(area, corner);
    line.extend(line.first().copied());
    line
}

/// Draws an empty pane of this size: something dark framed in boards.
pub(super) fn draw_pane(
    pen: &mut Pen<'_, '_>,
    size: (f64, f64),
    boards: &Boards,
) {
    let (room, rim, corner, alpha) = PANE;
    let all = whole(size);
    let case = inset(all, room);
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.18,
    };
    pen.soft_box(inset(all, room / 2.0), corner, |_| shadow);
    let screen = inset(case, rim);
    let color = boards.screen;
    pen.soft_box(inset(screen, -1.0), 2.0, |_| Paint { color, alpha });
    if boards.trim == Trim::Bamboo {
        draw_poles(pen, case, boards.metal);
    } else {
        draw_frame(pen, (case, screen), boards);
    }
    let foot = (
        f64::midpoint(case.x0, case.x1),
        f64::midpoint(screen.y1, case.y1),
    );
    draw_sign(pen, foot, SIGN, boards);
    // Text and cut-outs blend with the dark part, not what's behind it.
    pen.background = mix(color, pen.background, alpha);
}

/// Draws four boards round `screen`, with their trim.
fn draw_frame(
    pen: &mut Pen<'_, '_>,
    (case, screen): (Area, Area),
    boards: &Boards,
) {
    let wood = boards.wood;
    for (x0, x1) in [(case.x0, screen.x0), (screen.x1, case.x1)] {
        board(pen, Area { x0, x1, ..case }, wood, true);
    }
    for (y0, y1) in [(case.y0, screen.y0), (screen.y1, case.y1)] {
        board(pen, Area { y0, y1, ..case }, wood, false);
    }
    pen.line_width(&closed(case, 0.5), 1.4, solid(wood.deep));
    let [shade, rope, turn, thread] = ROPE;
    if boards.trim == Trim::Rope {
        for (width, color) in [(4.4, shade), (3.2, rope)] {
            pen.line_width(&closed(screen, 1.5), width, solid(color));
        }
        let (apart, lean) = TURNS;
        let mark = [(-lean, 1.5), (lean, -1.5)];
        marks(pen, screen, apart, mark, (1.1, solid(turn)));
    } else {
        pen.line_width(&closed(screen, 1.5), 1.6, solid(wood.deep));
        let (apart, long) = STITCHES;
        let mark = [(-long / 2.0, 0.0), (long / 2.0, 0.0)];
        let seam = inset(screen, -3.4);
        marks(pen, seam, apart, mark, (1.2, solid(thread)));
    }
    draw_corners(pen, case, boards);
}

/// Draws a riveted plate on each corner.
fn draw_corners(pen: &mut Pen<'_, '_>, case: Area, boards: &Boards) {
    // The west's are iron, which is darker than its stars.
    let (body, deep) = if boards.trim == Trim::Rope {
        (boards.metal.body, boards.metal.deep)
    } else {
        (boards.metal.deep, HOLLOW)
    };
    let (rivets, radius) = RIVETS;
    for (x, across) in [(case.x0, 1.0), (case.x1, -1.0)] {
        for (y, down) in [(case.y0, 1.0), (case.y1, -1.0)] {
            let spot = |(a, b): (f64, f64)| (x + a * across, y + b * down);
            let mut plate = PLATE.map(spot).to_vec();
            pen.polygon(&plate, solid(body));
            plate.extend(plate.first().copied());
            pen.line_width(&plate, 1.0, solid(deep));
            for rivet in rivets {
                pen.circle(spot(rivet), radius, boards.metal.light, 0.9);
            }
        }
    }
}

/// Draws poles of bamboo round `case`, tied where they cross.
fn draw_poles(pen: &mut Pen<'_, '_>, case: Area, bamboo: Tint) {
    let (_, rim, ..) = PANE;
    let thick = rim - 2.0;
    let shade = |across: f64| {
        if across < 0.35 {
            mix(bamboo.body, bamboo.light, across / 0.35)
        } else {
            mix(bamboo.deep, bamboo.body, (across - 0.35) * 1.2)
        }
    };
    for x0 in [case.x0 + 1.0, case.x1 - thick - 1.0] {
        // In strips, as it's round.
        for n in 0..5_u8 {
            let across = f64::from(n) / 5.0;
            let strip = Area {
                x0: x0 + thick * across,
                x1: x0 + thick * (across + 0.2),
                ..case
            };
            pen.fill(strip, solid(shade(across)));
        }
        for along in steps(case.y1 - case.y0, JOINTS) {
            let y0 = case.y0 + along;
            let (x0, x1) = (x0 - 0.6, x0 + thick + 0.6);
            let y1 = y0 + 1.6;
            pen.fill(Area { x0, y0, x1, y1 }, solid(bamboo.deep));
        }
    }
    for y0 in [case.y0 + 1.0, case.y1 - thick - 1.0] {
        let y1 = y0 + thick;
        pen.shaded_box(Area { y0, y1, ..case }, 3.0, shade);
        for along in steps(case.x1 - case.x0, JOINTS) {
            let x0 = case.x0 + along;
            let (y0, y1) = (y0 - 0.6, y1 + 0.6);
            let x1 = x0 + 1.6;
            pen.fill(Area { x0, y0, x1, y1 }, solid(bamboo.deep));
        }
    }
    let half = 1.0 + thick / 2.0;
    for x in [case.x0 + half, case.x1 - half] {
        for y in [case.y0 + half, case.y1 - half] {
            for (width, color) in [(4.6, bamboo.deep), (3.2, ROPE[3])] {
                for lean in [-1.0, 1.0] {
                    let reach = half * 1.05;
                    let tie = [
                        (x - reach, y - reach * lean),
                        (x + reach, y + reach * lean),
                    ];
                    pen.line_width(&tie, width, solid(color));
                }
            }
        }
    }
}

/// Draws the look's sign, `size` from its middle: a skull, a star or a
/// palm.
pub fn draw_sign(
    pen: &mut Pen<'_, '_>,
    (x, y): (f64, f64),
    size: f64,
    boards: &Boards,
) {
    let at = |(across, down): (f64, f64)| (x + across * size, y + down * size);
    match boards.sign {
        Sign::Skull => {
            for side in [-1.0, 1.0] {
                let bone = [(-side, 0.75), (side, -0.6)].map(at);
                pen.line_width(&bone, size * 0.26, solid(HOLLOW));
                pen.line_width(&bone, size * 0.18, solid(BONE));
            }
            pen.circle(at((0.0, -0.18)), size * 0.68, HOLLOW, 1.0);
            pen.circle(at((0.0, -0.18)), size * 0.6, BONE, 1.0);
            let jaw = Area {
                x0: x - size * 0.36,
                y0: y + size * 0.1,
                x1: x + size * 0.36,
                y1: y + size * 0.72,
            };
            pen.fill(jaw, solid(BONE));
            for side in [-0.25, 0.25] {
                pen.circle(at((side, -0.14)), size * 0.17, HOLLOW, 1.0);
            }
            for tooth in [-0.14, 0.14] {
                let gap = [(tooth, 0.45), (tooth, 0.72)].map(at);
                pen.line_width(&gap, size * 0.08, solid(HOLLOW));
            }
        }
        Sign::Star => {
            let metal = boards.metal;
            let edge = star((x, y), size * 1.12, (5, 0.46));
            pen.polygon(&edge, solid(HOLLOW));
            let body = star((x, y), size * 0.96, (5, 0.46));
            pen.polygon(&body, solid(metal.body));
            for n in 0..5_u8 {
                let tip = point((x, y), size, f64::from(n) / 5.0);
                pen.circle(tip, size * 0.17, metal.light, 1.0);
            }
        }
        Sign::Palm => {
            let trunk = [(-0.2, 0.95), (0.02, 0.2), (0.1, -0.35)].map(at);
            pen.line_width(&trunk, size * 0.24, solid(boards.metal.deep));
            for (tip, bend) in [
                ((-0.95, -0.1), (-0.5, -0.78)),
                ((1.1, -0.05), (0.68, -0.78)),
                ((-0.6, -0.95), (-0.2, -0.82)),
                ((0.8, -0.95), (0.42, -0.82)),
            ] {
                let leaf = [at((0.1, -0.35)), at(bend), at(tip)];
                pen.line_width(&leaf, size * 0.22, solid(LEAF));
            }
        }
        Sign::None => {}
    }
}

/// Draws a button with an icon on it, as [`gel::draw_button`] does.
pub(super) fn draw_button(
    pen: &mut Pen<'_, '_>,
    boards: &Boards,
    hovered: bool,
    action: Action,
    icon: impl Fn(&mut Pen<'_, '_>, f64, Paint),
) {
    let (wide, tall) = gel::BUTTON_SIZE;
    let middle = (wide / 2.0, tall / 2.0 - 1.0);
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.45,
    };
    pen.glow((middle.0, middle.1 + 28.0), (wide / 2.0, 5.0), shadow);
    let ink = draw_disc(pen, middle, 1.0, boards, hovered);
    let origin = pen.origin;
    let half = ICON / 2.0;
    pen.origin = (origin.0 + middle.0 - half, origin.1 + middle.1 - half);
    icon(pen, ICON_LINE, solid(ink));
    pen.origin = origin;
    pen.hit(whole((wide, tall)), action);
}

/// Draws an empty round button, `share` of its usual size: a doubloon, a
/// stitched patch or a lifebuoy. Returns the colour for its icon.
pub fn draw_disc(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    share: f64,
    boards: &Boards,
    hovered: bool,
) -> Rgb {
    let [edge, rim, dent, face] = RINGS.map(|radius| radius * share);
    let lit = |color| mix(INK, color, if hovered { LIT } else { 0.0 });
    let (ground, ink) = boards.button;
    let (metal, wood) = (boards.metal, boards.wood);
    match boards.trim {
        Trim::Rope => {
            pen.circle(middle, edge, metal.deep, 1.0);
            pen.circle(middle, rim, lit(metal.light), 1.0);
            pen.circle(middle, dent, metal.deep, 1.0);
            pen.circle(middle, face, lit(ground), 1.0);
        }
        Trim::Stitches => {
            pen.circle(middle, edge, wood.deep, 1.0);
            pen.circle(middle, rim, lit(ground), 1.0);
            let half = 0.013;
            for n in 0..20_u8 {
                let turn = f64::from(n) / 20.0;
                let ends = [turn - half, turn + half]
                    .map(|turn| point(middle, dent, turn));
                pen.line_width(&ends, 1.3 * share, solid(ROPE[3]));
            }
        }
        Trim::Bamboo => {
            pen.circle(middle, edge, wood.deep, 1.0);
            draw_buoy(pen, middle, (rim, face * 0.82), boards, hovered);
            pen.circle(middle, face * 0.82, lit(ground), 1.0);
        }
    }
    ink
}

/// Draws a lifebuoy between two radii, with nothing in it.
pub fn draw_buoy(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    (outer, inner): (f64, f64),
    boards: &Boards,
    hovered: bool,
) {
    let lit = |color| mix(INK, color, if hovered { LIT } else { 0.0 });
    let (radius, width) = (f64::midpoint(outer, inner), outer - inner);
    pen.ring(middle, radius, width, boards.wood.light, 1.0);
    for quarter in 0..4_u8 {
        let from = f64::from(quarter) / 4.0 + 0.07;
        // Out along one side and back along the other.
        let side = |radius: f64, back: bool| {
            (0..=6_u8).map(move |n| {
                let share = f64::from(n) / 6.0;
                let share = if back { 1.0 - share } else { share };
                point(middle, radius, from + share * 0.11)
            })
        };
        let band: Vec<_> =
            side(outer, false).chain(side(inner, true)).collect();
        pen.polygon(&band, solid(lit(boards.accent.0)));
    }
    pen.ring(middle, inner, width * 0.08, boards.wood.deep, 0.8);
}

/// Draws a ship's wheel round `middle`, with room for something `inner`
/// wide in it: its rim's radius and width, and how far its handles reach.
pub fn draw_wheel(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    (inner, rim, width, reach): (f64, f64, f64, f64),
    boards: &Boards,
    hovered: bool,
) {
    let glow = if hovered { LIT } else { 0.0 };
    let (wood, metal) = (boards.wood, boards.metal);
    let lit = |color| solid(mix(INK, color, glow));
    for n in 0..8_u8 {
        let turn = f64::from(n) / 8.0;
        let spoke = [inner, reach].map(|out| point(middle, out, turn));
        pen.line_width(&spoke, width * 0.52, solid(wood.deep));
        pen.line_width(&spoke, width * 0.34, lit(wood.light));
        let grip = [rim + width * 0.8, reach].map(|o| point(middle, o, turn));
        pen.line_width(&grip, width * 0.66, solid(wood.deep));
        pen.line_width(&grip, width * 0.48, lit(wood.light));
    }
    pen.ring(middle, rim, width, wood.deep, 1.0);
    pen.ring(middle, rim, width * 0.8, lit(wood.body).color, 1.0);
    pen.ring(middle, rim, width * 0.16, metal.body, 1.0);
}

/// Draws a sheriff's star, or on the beach a starfish.
pub fn draw_star(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    radius: f64,
    boards: &Boards,
    hovered: bool,
) {
    let lit = |color| mix(INK, color, if hovered { LIT } else { 0.0 });
    let metal = boards.metal;
    let soft = boards.trim == Trim::Bamboo;
    let (body, edge, dots) = if soft {
        (boards.accent.0, boards.accent.1, rgb(0xFF, 0xE0, 0xC0))
    } else {
        (metal.body, metal.deep, metal.light)
    };
    let shape = (5, if soft { 0.42 } else { 0.5 });
    pen.polygon(&star(middle, radius, shape), solid(edge));
    let face = star(middle, radius * 0.95, shape);
    pen.polygon(&face, solid(lit(body)));
    for n in 0..5_u8 {
        let turn = f64::from(n) / 5.0;
        if soft {
            for step in 4..=8_u8 {
                let out = radius * f64::from(step) / 10.0;
                let size = radius * 0.028;
                pen.circle(point(middle, out, turn), size, dots, 1.0);
            }
            let tip = point(middle, radius * 0.9, turn);
            pen.polygon(
                &ellipse(tip, (radius * 0.09, radius * 0.09)),
                solid(lit(body)),
            );
        } else {
            let tip = point(middle, radius * 0.98, turn);
            pen.circle(tip, radius * 0.115, edge, 1.0);
            pen.circle(tip, radius * 0.09, lit(dots), 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{of, star, steps};
    use crate::widgets::Gel;

    #[test]
    fn three_looks_are_of_boards() {
        let count = Gel::BUILT_IN
            .into_iter()
            .filter(|g| of(*g).is_some())
            .count();
        assert_eq!(count, 3);
    }

    #[test]
    fn stars_have_their_points() {
        let star = star((0.0, 0.0), 10.0, (5, 0.5));
        assert_eq!(star.len(), 10);
        for (n, (x, y)) in star.into_iter().enumerate() {
            let out = if n % 2 == 0 { 10.0 } else { 5.0 };
            assert!((x.hypot(y) - out).abs() < 1e-9);
        }
    }

    #[test]
    fn steps_are_even_and_inside() {
        let all: Vec<_> = steps(100.0, 9.0).collect();
        assert_eq!(all.len(), 11);
        assert!(all.iter().all(|at| (0.0..100.0).contains(at)));
        assert_eq!(steps(3.0, 9.0).count(), 1);
    }
}
