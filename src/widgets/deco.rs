//! The Art Deco look ("deco"): black lacquer in stepped brass, with suns
//! and fans. `gel.rs` hands its panes and buttons over to this.

use super::book::ICON;
use super::gel::{self, inset};
use super::{Action, INK, Pen, whole};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;

/// A colour.
const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

/// Brass: where it's lit, on the whole, and in the shade.
pub const BRASS: gel::Tint = gel::Tint {
    light: rgb(0xF8, 0xE7, 0xB0),
    body: rgb(0xD4, 0xA6, 0x46),
    deep: rgb(0x6F, 0x4A, 0x12),
};
/// Black lacquer.
pub const LACQUER: Rgb = rgb(0x0B, 0x12, 0x14);
/// Emerald enamel.
pub const EMERALD: Rgb = rgb(0x0F, 0x5A, 0x4F);
/// Ivory.
pub const IVORY: Rgb = rgb(0xF3, 0xE9, 0xD0);

/// A pane: room for its shadow, how solid it is, how far apart its two
/// edges are, and how big each step at its corners is.
const PANE: (f64, f64, f64, f64) = (3.0, 0.92, 4.5, 4.0);
/// The edges' widths.
const EDGES: (f64, f64) = (1.8, 0.8);
/// The enamel's opacity at a pane's top; it fades out on the way down.
const SHEEN: f64 = 0.55;
/// How many steps a corner has.
const STEPS: u8 = 2;
/// The sun at a pane's foot: its radii, inside and out, and its rays.
const SUN: (f64, f64, u32) = (2.8, 9.0, 9);
/// How much of its room a ray takes.
const RAY: f64 = 0.5;
/// A button's face, how big the steps at its corners are, and the edge
/// inside its edge.
const FACE: (Area, f64, f64) = (
    Area {
        x0: 4.0,
        y0: 3.0,
        x1: 60.0,
        y1: 59.0,
    },
    4.0,
    3.5,
);
/// The rays behind a button's icon: from and to how far out, and how many.
const BEHIND: (f64, f64, u32) = (8.0, 24.5, 24);
/// Those rays' opacity, at rest and when pointed at.
const BEHIND_ALPHA: (f64, f64) = (0.16, 0.34);
/// How wide the icon's lines are, and their dark edge.
const ICON_LINE: (f64, f64) = (2.2, 6.0);
/// How much lighter the lacquer is when pointed at.
const LIT: f64 = 0.14;

/// Solid paint.
pub fn solid(color: Rgb) -> Paint {
    Paint { color, alpha: 1.0 }
}

/// The outline of `area` with corners that go in by steps this big,
/// clockwise and closed.
pub fn stepped(area: Area, step: f64) -> Vec<(f64, f64)> {
    // The top left corner from the bottom up, from the area's corner.
    let mut corner = Vec::new();
    for n in 0..STEPS {
        let (across, down) = (f64::from(n), f64::from(STEPS.saturating_sub(n)));
        corner.push((across * step, down * step));
        corner.push(((across + 1.0) * step, down * step));
    }
    corner.push((f64::from(STEPS) * step, 0.0));
    let back: Vec<_> = corner.iter().rev().copied().collect();
    let Area { x0, y0, x1, y1 } = area;
    let mut all: Vec<_> = corner.iter().map(|p| (x0 + p.0, y0 + p.1)).collect();
    all.extend(back.iter().map(|p| (x1 - p.0, y0 + p.1)));
    all.extend(corner.iter().map(|p| (x1 - p.0, y1 - p.1)));
    all.extend(back.iter().map(|p| (x0 + p.0, y1 - p.1)));
    all.extend(all.first().copied());
    all
}

/// The point `out` from `middle`, `turn` of the way round from the top.
fn point((x, y): (f64, f64), out: f64, turn: f64) -> (f64, f64) {
    let (across, up) = (turn * std::f64::consts::TAU).sin_cos();
    (x + across * out, y - up * out)
}

/// Draws `count` rays round `middle` between two radii, over the part of
/// a turn between `turns`.
pub(super) fn rays(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    (inner, outer): (f64, f64),
    (count, turns): (u32, (f64, f64)),
    paint: Paint,
) {
    let each = (turns.1 - turns.0) / f64::from(count);
    for n in 0..count {
        let along = turns.0 + each * (f64::from(n) + 0.5);
        let (from, to) = (along - each * RAY / 2.0, along + each * RAY / 2.0);
        let ray = [
            point(middle, inner, from),
            point(middle, outer, from),
            point(middle, outer, to),
            point(middle, inner, to),
        ];
        pen.polygon(&ray, paint);
    }
}

/// Draws a stepped box on its own: lacquer in two lines of brass.
pub(super) fn lacquered(
    pen: &mut Pen<'_, '_>,
    area: Area,
    (step, apart): (f64, f64),
    color: Rgb,
    alpha: f64,
) {
    pen.polygon(&stepped(area, step), Paint { color, alpha });
    pen.line_width(&stepped(area, step), EDGES.0, solid(BRASS.body));
    let inner = stepped(inset(area, apart), step);
    let faint = Paint {
        color: BRASS.light,
        alpha: 0.7,
    };
    pen.line_width(&inner, EDGES.1, faint);
}

/// Draws an empty pane of this size.
pub(super) fn draw_pane(pen: &mut Pen<'_, '_>, size: (f64, f64)) {
    let (room, alpha, apart, step) = PANE;
    let all = whole(size);
    let case = inset(all, room);
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.18,
    };
    pen.soft_box(inset(all, room / 2.0), step * 2.0, |_| shadow);
    lacquered(pen, case, (step, apart), LACQUER, alpha);
    let enamel = inset(case, apart + step * f64::from(STEPS));
    pen.soft_box(enamel, 0.0, |down| Paint {
        color: EMERALD,
        alpha: SHEEN * (1.0 - down),
    });
    let foot = (f64::midpoint(case.x0, case.x1), case.y1 - apart);
    draw_sun(pen, foot);
    // Text and cut-outs blend with the lacquer, not what's behind it.
    let color = mix(EMERALD, LACQUER, SHEEN / 2.0);
    pen.background = mix(color, pen.background, alpha);
}

/// Draws half a sun, rising from `middle`.
pub(super) fn draw_sun(pen: &mut Pen<'_, '_>, middle: (f64, f64)) {
    let (inner, outer, count) = SUN;
    let half = (-0.25, 0.25);
    let light = solid(BRASS.light);
    rays(pen, middle, (inner, outer), (count, half), light);
    let core: Vec<_> = (0..=8_u8)
        .map(|n| point(middle, inner - 0.6, f64::from(n) / 16.0 - 0.25))
        .collect();
    pen.polygon(&core, solid(BRASS.body));
}

/// Draws a button with an icon on it, as [`gel::draw_button`] does.
pub(super) fn draw_button(
    pen: &mut Pen<'_, '_>,
    hovered: bool,
    action: Action,
    icon: impl Fn(&mut Pen<'_, '_>, f64, Paint),
) {
    let size = gel::BUTTON_SIZE;
    let (face, step, apart) = FACE;
    let middle = (
        f64::midpoint(face.x0, face.x1),
        f64::midpoint(face.y0, face.y1),
    );
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.45,
    };
    pen.glow((middle.0, face.y1), (size.0 / 2.0, 5.0), shadow);
    let glow = if hovered { LIT } else { 0.0 };
    lacquered(pen, face, (step, apart), mix(INK, LACQUER, glow), 0.96);
    let (inner, outer, count) = BEHIND;
    let (rest, lit) = BEHIND_ALPHA;
    let behind = Paint {
        color: BRASS.body,
        alpha: if hovered { lit } else { rest },
    };
    let round = (count, (0.0, 1.0));
    rays(pen, middle, (inner, outer), round, behind);
    let origin = pen.origin;
    let half = ICON / 2.0;
    pen.origin = (origin.0 + middle.0 - half, origin.1 + middle.1 - half);
    let dark = Paint {
        color: LACQUER,
        alpha: 0.6,
    };
    icon(pen, ICON_LINE.1, dark);
    let color = if hovered { INK } else { BRASS.light };
    icon(pen, ICON_LINE.0, solid(color));
    pen.origin = origin;
    pen.hit(whole(size), action);
}

#[cfg(test)]
mod tests {
    use super::stepped;
    use crate::canvas::Area;

    #[test]
    fn stepped_corners_stay_inside() {
        let area = Area {
            x0: 2.0,
            y0: 3.0,
            x1: 42.0,
            y1: 33.0,
        };
        let line = stepped(area, 4.0);
        assert_eq!(line.first(), line.last(), "closed");
        for (x, y) in line {
            assert!((2.0..=42.0).contains(&x) && (3.0..=33.0).contains(&y));
        }
    }
}
