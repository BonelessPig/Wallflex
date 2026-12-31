//! The futuristic look of the widgets that open something: their icon in
//! light, above a small projector to stand on a wallpaper's desk or shelf.

use super::book::ICON;
use super::{Action, INK, Pen};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;

/// The width and height of it all.
pub const SIZE: (f64, f64) = (72.0, 88.0);
/// The middle, from the left.
const MIDDLE: f64 = SIZE.0 / 2.0;
/// The icon's top left.
const SPOT: (f64, f64) = (MIDDLE - ICON / 2.0, 3.0);
/// The light.
const CYAN: Rgb = Rgb {
    r: 0x5F,
    g: 0xF4,
    b: 0xFF,
};
/// Its violet part, under the projector.
const VIOLET: Rgb = Rgb {
    r: 0xC7,
    g: 0x7D,
    b: 0xFF,
};
/// The beam: its top and bottom, and half its width at each.
const BEAM: ((f64, f64), (f64, f64)) = ((40.0, 28.0), (74.0, 11.0));
/// How many strips the beam is drawn in, each brighter than the last.
const STRIPS: u8 = 12;
/// The beam's opacity at the bottom, at rest and pointed at.
const BEAM_ALPHA: (f64, f64) = (0.42, 0.62);
/// The projector: its top's and its rim's half width, and the heights of
/// its top, its rim, the rim's foot and its bottom.
const BODY: ((f64, f64), [f64; 4]) = ((20.0, 28.0), [72.0, 76.5, 81.0, 85.0]);
/// The projector's metal: its top, its front and the line between them.
const METAL: (Rgb, Rgb, Rgb) = (
    Rgb {
        r: 0x38,
        g: 0x46,
        b: 0x5A,
    },
    Rgb {
        r: 0x18,
        g: 0x20,
        b: 0x2E,
    },
    Rgb {
        r: 0x8F,
        g: 0xA3,
        b: 0xBF,
    },
);
/// The icon's lines, the glow first: how wide, and how strong at rest and
/// pointed at.
const LINES: [(f64, f64, f64); 3] =
    [(6.0, 0.1, 0.2), (3.4, 0.22, 0.4), (1.5, 0.95, 1.0)];
/// The lens the light comes from: half its width, and its height.
const LENS: (f64, f64) = (11.0, 2.4);

/// Draws the projector with `icon` above it, brighter when `hovered`; a
/// click on it is `action`. `icon` draws in lines of a width and paint.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    hovered: bool,
    action: Action,
    icon: impl Fn(&mut Pen<'_, '_>, f64, Paint),
) {
    draw_beam(pen, if hovered { BEAM_ALPHA.1 } else { BEAM_ALPHA.0 });
    draw_body(pen);
    let origin = pen.origin;
    pen.origin = (origin.0 + SPOT.0, origin.1 + SPOT.1);
    for (width, rest, pointed) in LINES {
        let alpha = if hovered { pointed } else { rest };
        // The line itself is white-hot when pointed at.
        let color = if hovered && width < 2.0 { INK } else { CYAN };
        icon(pen, width, Paint { color, alpha });
    }
    pen.origin = origin;
    let whole = Area {
        x0: 0.0,
        y0: 0.0,
        x1: SIZE.0,
        y1: SIZE.1,
    };
    pen.hit(whole, action);
}

/// The light, spreading from the projector up behind the icon.
fn draw_beam(pen: &mut Pen<'_, '_>, strongest: f64) {
    let ((top, wide), (bottom, narrow)) = BEAM;
    let at = |strip: u8| {
        let down = f64::from(strip) / f64::from(STRIPS);
        (top + (bottom - top) * down, wide + (narrow - wide) * down)
    };
    for strip in 0..STRIPS {
        let ((y0, w0), (y1, w1)) = (at(strip), at(strip.saturating_add(1)));
        let down = f64::from(strip) / f64::from(STRIPS);
        let paint = Paint {
            color: CYAN,
            alpha: strongest * down * down,
        };
        let corners = [
            (MIDDLE - w0, y0),
            (MIDDLE + w0, y0),
            (MIDDLE + w1, y1),
            (MIDDLE - w1, y1),
        ];
        pen.polygon(&corners, paint);
    }
}

/// The projector itself.
fn draw_body(pen: &mut Pen<'_, '_>) {
    let ((narrow, wide), [top, rim, foot, bottom]) = BODY;
    let (lit, dark, line) = METAL;
    let solid = |color| Paint { color, alpha: 1.0 };
    let both = |half: f64| (MIDDLE - half, MIDDLE + half);
    let ((n0, n1), (w0, w1)) = (both(narrow), both(wide));
    let front = [
        (w0, rim),
        (w1, rim),
        (w1, foot),
        (n1, bottom),
        (n0, bottom),
        (w0, foot),
    ];
    pen.polygon(&front, solid(dark));
    let above = [(n0, top), (n1, top), (w1, rim), (w0, rim)];
    pen.polygon(&above, solid(lit));
    pen.line_width(&[(w0, rim), (w1, rim)], 0.8, solid(line));
    let strip = f64::midpoint(rim, foot) + 1.0;
    for (width, alpha) in [(4.0, 0.25), (1.4, 1.0)] {
        let color = VIOLET;
        let ends = [(n0, strip), (n1, strip)];
        pen.line_width(&ends, width, Paint { color, alpha });
    }
    let (half, tall) = LENS;
    let y = f64::midpoint(top, rim);
    for (share, color) in [(1.0, CYAN), (0.6, INK)] {
        let ends = [(MIDDLE - half * share, y), (MIDDLE + half * share, y)];
        pen.line_width(&ends, tall * share, solid(color));
    }
}
