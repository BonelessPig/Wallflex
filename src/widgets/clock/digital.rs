//! The clocks with digits: a flip clock, and glowing segments.

use super::{Time, dot, rgb};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;
use crate::widgets::gel::{self, inset, outline};
use crate::widgets::{Align, Face, INK, Label, Pen};

/// How high a capital or digit is, as a share of the font size.
const CAP_HEIGHT: f64 = 0.71;

/// The flip clock's width and height, its shadow included.
pub const FLIP_SIZE: (f64, f64) = (208.0, 104.0);
/// Its case.
const CASE: Area = Area {
    x0: 4.0,
    y0: 2.0,
    x1: 204.0,
    y1: 92.0,
};
/// The corners of its case.
const CASE_CORNER: f64 = 14.0;
/// The case's orange plastic where it's lit and in the shade.
const PLASTIC: (Rgb, Rgb) = (rgb(0xF0, 0x86, 0x3A), rgb(0xA8, 0x44, 0x14));
/// The dark window in the case.
const WINDOW: Area = Area {
    x0: 14.0,
    y0: 12.0,
    x1: 194.0,
    y1: 82.0,
};
/// The window's colour, and its corners.
const PIT: (Rgb, f64) = (rgb(0x0C, 0x0C, 0x0E), 6.0);
/// The hour's and the minute's cards: left and right.
const CARDS: [(f64, f64); 2] = [(19.0, 101.0), (107.0, 189.0)];
/// The cards' top and bottom, and their corners.
const CARD: (f64, f64, f64) = (17.0, 77.0, 4.0);
/// The cards' upper and lower halves.
const CARD_COLORS: (Rgb, Rgb) = (rgb(0x33, 0x33, 0x37), rgb(0x24, 0x24, 0x27));
/// The gap between a card's halves.
const SPLIT: f64 = 1.6;
/// The size of the cards' digits, and their colour.
const DIGITS: (f64, Rgb) = (62.0, rgb(0xF4, 0xEE, 0xDF));
/// The pins the cards turn on: how far in they are, their width and half
/// their height.
const PIN: (f64, f64, f64) = (1.0, 2.6, 5.0);
/// AM or PM on the hour's card: how far in, its foot and its size.
const HALF_DAY: (f64, f64, f64) = (4.0, 74.0, 9.0);
/// The case's feet: left and right, and their bottom.
const FEET: ([(f64, f64); 2], f64) = ([(30.0, 58.0), (150.0, 178.0)], 97.0);
/// The shadow: rows under the feet, and the darkest one's opacity.
const SHADOW: ([f64; 5], f64) = ([1.0, 0.8, 0.6, 0.4, 0.2], 0.4);

/// Draws the flip clock.
pub fn draw_flip(pen: &mut Pen<'_, '_>, time: Time) {
    let (feet, foot) = FEET;
    let mut y0 = foot;
    for strength in SHADOW.0 {
        let inset = CASE_CORNER * (2.0 - strength);
        let (x0, x1) = (CASE.x0 + inset, CASE.x1 - inset);
        let y1 = y0 + 1.0;
        let (color, alpha) = (Rgb::BLACK, SHADOW.1 * strength);
        pen.fill(Area { x0, y0, x1, y1 }, Paint { color, alpha });
        y0 = y1;
    }
    for (x0, x1) in feet {
        let y0 = CASE.y1 - 1.0;
        let paint = Paint {
            color: PIT.0,
            alpha: 1.0,
        };
        pen.fill(
            Area {
                x0,
                y0,
                x1,
                y1: foot,
            },
            paint,
        );
    }
    pen.shaded_box(CASE, CASE_CORNER, |down| {
        mix(PLASTIC.1, PLASTIC.0, down * down)
    });
    pen.shaded_box(WINDOW, PIT.1, |_| PIT.0);
    let (hour, minute) = time.digits();
    let (top, bottom, corner) = CARD;
    let middle = f64::midpoint(top, bottom);
    for ((x0, x1), digits) in CARDS.into_iter().zip([hour, minute]) {
        let card = Area {
            x0,
            y0: top,
            x1,
            y1: bottom,
        };
        pen.shaded_box(card, corner, |down| {
            if down < 0.5 {
                CARD_COLORS.0
            } else {
                CARD_COLORS.1
            }
        });
        let gap = Area {
            y0: middle - SPLIT / 2.0,
            y1: middle + SPLIT / 2.0,
            ..card
        };
        pen.fill(
            gap,
            Paint {
                color: PIT.0,
                alpha: 1.0,
            },
        );
        // The digits, half on each side of the gap.
        for half in [Area { y1: gap.y0, ..card }, Area { y0: gap.y1, ..card }] {
            let at = (f64::midpoint(x0, x1), middle);
            split_text(pen, at, half, &digits);
        }
        let (inset, wide, tall) = PIN;
        for x0 in [x0 + inset, x1 - inset - wide] {
            let pin = Area {
                x0,
                y0: middle - tall,
                x1: x0 + wide,
                y1: middle + tall,
            };
            pen.fill(
                pin,
                Paint {
                    color: PIT.0,
                    alpha: 1.0,
                },
            );
        }
    }
    if let Some(half) = time.half_day() {
        let (inset, foot, size) = HALF_DAY;
        let at = (CARDS[0].0 + inset, foot);
        pen.text_in(DIGITS.1, at, size, 0.8, Align::Left, half);
    }
}

/// The part of a card's digits in `clip`, centred on (`x`, `middle`).
fn split_text(
    pen: &mut Pen<'_, '_>,
    (x, middle): (f64, f64),
    clip: Area,
    text: &str,
) {
    let (size, color) = DIGITS;
    let (x, y) = pen.point((x, middle + size * CAP_HEIGHT / 2.0));
    let clip = Some(pen.px(clip));
    pen.labels.push(Label {
        x,
        y,
        size: size * pen.scale,
        color,
        alpha: 1.0,
        face: Face::Plain,
        align: Align::Center,
        text: text.to_owned(),
        clip,
    });
}

/// The segment clock's width and height.
pub const SEGMENTS_SIZE: (f64, f64) = (220.0, 88.0);
/// Its dark glass, inside the glowing edge.
const GLASS: Area = Area {
    x0: 3.0,
    y0: 3.0,
    x1: 217.0,
    y1: 85.0,
};
/// The glass's corners, colour and glow at the edge: how far out each
/// ring of it is, and its opacity.
const GLASS_LOOK: (f64, Rgb, [(f64, f64); 3]) = (
    10.0,
    rgb(0x07, 0x0B, 0x16),
    [(3.0, 0.12), (2.0, 0.22), (1.0, 0.9)],
);
/// The lit segments, and the edge.
const MAGENTA: Rgb = rgb(0xFF, 0x4F, 0xC3);
/// The edge and the seconds.
const CYAN: Rgb = rgb(0x4D, 0xE8, 0xFF);
/// A digit's width, height and the thickness of its segments.
const DIGIT: (f64, f64, f64) = (32.0, 54.0, 5.6);
/// Where the digits start, and their top.
const DIGITS_AT: ([f64; 4], f64) = ([18.0, 60.0, 128.0, 170.0], 13.0);
/// The two dots: across, and how far down.
const COLON: (f64, [f64; 2]) = (110.0, [30.0, 50.0]);
/// A dot's radius.
const COLON_DOT: f64 = 3.4;
/// An unlit segment's opacity, and that of a lit one's glow, with how
/// much bigger the glow is.
const DIM: f64 = 0.06;
/// The glow round lit segments: how much wider, and its opacity.
const GLOW: [(f64, f64); 2] = [(5.0, 0.12), (2.4, 0.2)];
/// The bar the seconds fill: left, top, right and bottom.
pub const SECONDS: Area = Area {
    x0: 18.0,
    y0: 75.0,
    x1: 202.0,
    y1: 77.4,
};
/// Which of the seven segments each digit lights, from the top one
/// clockwise, then the middle one.
const LIT: [[bool; 7]; 10] = {
    const ON: bool = true;
    const NO: bool = false;
    [
        [ON, ON, ON, ON, ON, ON, NO],
        [NO, ON, ON, NO, NO, NO, NO],
        [ON, ON, NO, ON, ON, NO, ON],
        [ON, ON, ON, ON, NO, NO, ON],
        [NO, ON, ON, NO, NO, ON, ON],
        [ON, NO, ON, ON, NO, ON, ON],
        [ON, NO, ON, ON, ON, ON, ON],
        [ON, ON, ON, NO, NO, NO, NO],
        [ON, ON, ON, ON, ON, ON, ON],
        [ON, ON, ON, ON, NO, ON, ON],
    ]
};

/// How a clock with segments looks.
pub struct Segments {
    /// The lit segments.
    lit: Rgb,
    /// The seconds.
    seconds: Rgb,
    /// How visible an unlit segment is.
    dim: f64,
    /// It's an LCD in plastic, with no light of its own.
    is_lcd: bool,
}

/// Neon behind dark glass.
pub const NEON: Segments = Segments {
    lit: MAGENTA,
    seconds: CYAN,
    dim: DIM,
    is_lcd: false,
};
/// Black on a lime display.
pub const LCD: Segments = Segments {
    lit: gel::NIGHT,
    seconds: gel::NIGHT,
    dim: 0.09,
    is_lcd: true,
};
/// The display in its case: how far in it is, its corners and colours at
/// the top and bottom.
const DISPLAY: (f64, f64, Rgb, Rgb) =
    (6.0, 7.0, rgb(0xA6, 0xE8, 0x1C), rgb(0xD6, 0xFF, 0x6A));

/// Draws the dark glass and the glow round it.
fn draw_neon_glass(pen: &mut Pen<'_, '_>) {
    let (corner, glass, edge) = GLASS_LOOK;
    for (out, alpha) in edge {
        let ring = grown(GLASS, out);
        let corners = outline(ring, corner + out);
        pen.polygon(&corners, Paint { color: CYAN, alpha });
    }
    pen.shaded_box(GLASS, corner, |down| mix(INK, glass, 0.07 * (1.0 - down)));
}

/// Draws the plastic case and the lime display in it.
fn draw_lcd(pen: &mut Pen<'_, '_>) {
    let (into, corner, top, bottom) = DISPLAY;
    let night = gel::Tint {
        light: gel::LIME.light,
        body: rgb(0x3A, 0x42, 0x30),
        deep: gel::NIGHT,
    };
    gel::plastic(pen, GLASS, corner + into, night, 0.9);
    let display = inset(GLASS, into);
    pen.shaded_box(display, corner, |down| mix(bottom, top, down));
    let gloss = Area {
        y1: display.y0 + 16.0,
        ..inset(display, 2.0)
    };
    gel::shine(pen, gloss, corner - 2.0, 0.5);
}

/// Draws a clock with segments.
pub fn draw_segments(pen: &mut Pen<'_, '_>, time: Time, style: &Segments) {
    if style.is_lcd {
        draw_lcd(pen);
    } else {
        draw_neon_glass(pen);
    }
    let (hour, minute) = time.digits();
    let text = format!("{hour:>2}{minute}");
    let (across, top) = DIGITS_AT;
    for (left, digit) in across.into_iter().zip(text.chars()) {
        let digit = digit.to_digit(10).and_then(|d| usize::try_from(d).ok());
        let lit = digit.and_then(|d| LIT.get(d)).copied();
        draw_digit(pen, (left, top), lit.unwrap_or_default(), style);
    }
    for y in COLON.1 {
        for (wider, alpha) in GLOW {
            if !style.is_lcd {
                let radius = COLON_DOT + wider / 2.0;
                pen.circle((COLON.0, y), radius, style.lit, alpha);
            }
        }
        dot(pen, (COLON.0, y), COLON_DOT, style.lit);
    }
    pen.fill(
        SECONDS,
        Paint {
            color: style.seconds,
            alpha: 0.12,
        },
    );
    let [.., second] = time.turns();
    let x1 = SECONDS.x0 + (SECONDS.x1 - SECONDS.x0) * second;
    pen.fill(
        Area { x1, ..SECONDS },
        Paint {
            color: style.seconds,
            alpha: 0.9,
        },
    );
}

/// Draws one digit with its top left at `at`.
fn draw_digit(
    pen: &mut Pen<'_, '_>,
    at: (f64, f64),
    lit: [bool; 7],
    style: &Segments,
) {
    let (wide, tall, thick) = DIGIT;
    let inset = thick / 2.0;
    let (x0, x1) = (at.0 + inset, at.0 + wide - inset);
    let (y0, y2) = (at.1 + inset, at.1 + tall - inset);
    let y1 = f64::midpoint(y0, y2);
    let ends = [
        [(x0, y0), (x1, y0)],
        [(x1, y0), (x1, y1)],
        [(x1, y1), (x1, y2)],
        [(x0, y2), (x1, y2)],
        [(x0, y1), (x0, y2)],
        [(x0, y0), (x0, y1)],
        [(x0, y1), (x1, y1)],
    ];
    let color = style.lit;
    for (ends, lit) in ends.into_iter().zip(lit) {
        if lit && !style.is_lcd {
            for (wider, alpha) in GLOW {
                let shape = segment(ends, thick + wider);
                pen.polygon(&shape, Paint { color, alpha });
            }
        }
        let alpha = if lit { 1.0 } else { style.dim };
        pen.polygon(&segment(ends, thick), Paint { color, alpha });
    }
}

/// A segment's six corners: a bar `thick` across with pointed ends, a
/// little short of `ends` so it doesn't touch its neighbours.
fn segment([from, to]: [(f64, f64); 2], thick: f64) -> [(f64, f64); 6] {
    /// How far short of its ends it stops.
    const SHORT: f64 = 0.7;
    let half = thick / 2.0;
    let is_flat = (from.1 - to.1).abs() < f64::EPSILON;
    // Along and across it, whichever way it runs.
    let at = |(x, y): (f64, f64), along: f64, across: f64| {
        if is_flat {
            (x + along, y + across)
        } else {
            (x + across, y + along)
        }
    };
    [
        at(from, SHORT, 0.0),
        at(from, SHORT + half, -half),
        at(to, -SHORT - half, -half),
        at(to, -SHORT, 0.0),
        at(to, -SHORT - half, half),
        at(from, SHORT + half, half),
    ]
}

/// `area`, `out` bigger on every side.
fn grown(area: Area, out: f64) -> Area {
    Area {
        x0: area.x0 - out,
        y0: area.y0 - out,
        x1: area.x1 + out,
        y1: area.y1 + out,
    }
}

#[cfg(test)]
mod tests {
    use super::{LIT, segment};

    #[test]
    fn every_digit_looks_different() {
        for (n, digit) in LIT.iter().enumerate() {
            assert!(!LIT[..n].contains(digit), "{n}");
        }
    }

    #[test]
    fn segments_run_either_way() {
        let flat = segment([(0.0, 0.0), (20.0, 0.0)], 4.0);
        let tall = segment([(0.0, 0.0), (0.0, 20.0)], 4.0);
        for (a, b) in flat.into_iter().zip(tall) {
            assert_eq!(a, (b.1, b.0));
        }
    }
}
