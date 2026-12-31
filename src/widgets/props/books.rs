//! Books that hold notes, one each: standing on a shelf, lying in a pile
//! as crystals, or as see-through cases of discs. One with a note has a slip of paper sticking out (or a
//! light inside); pointing at it shows the note's first line.

use super::{Area, Pen, Rgb, area, ellipse, rgb, turned};
use crate::canvas::{Paint, mix};
use crate::widgets::gel::{self, Tint};
use crate::widgets::{Action, Align, INK};

/// How they look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Standing in a row, the last leaning on the rest.
    Row,
    /// Lying on each other, with reading glasses on top.
    Pile,
    /// Crystals on a stand.
    Crystals,
    /// Candy-coloured disc cases, standing.
    Cases,
    /// Lime and black ones, lying in a stack.
    Stack,
    /// Books standing in a row, bound in Art Deco patterns.
    Deco,
}

/// The size of a row, a pile and the crystals.
const SIZES: [(f64, f64); 3] = [(184.0, 180.0), (204.0, 124.0), (164.0, 150.0)];
/// A standing book: its width, height and colour.
type Standing = (f64, f64, Rgb);
/// The standing books.
const ROW: [Standing; 5] = [
    (24.0, 122.0, rgb(0x7a, 0x5a, 0x22)),
    (19.0, 104.0, rgb(0x2c, 0x4a, 0x34)),
    (27.0, 131.0, rgb(0x6b, 0x23, 0x23)),
    (21.0, 112.0, rgb(0x22, 0x40, 0x5a)),
    (25.0, 118.0, rgb(0x4c, 0x2b, 0x45)),
];
/// The Art Deco ones.
const DECO: [Standing; 5] = [
    (24.0, 124.0, rgb(0x0f, 0x5a, 0x4f)),
    (22.0, 110.0, rgb(0xe6, 0xda, 0xba)),
    (27.0, 134.0, rgb(0x14, 0x1c, 0x20)),
    (23.0, 116.0, rgb(0x7c, 0x22, 0x2c)),
    (25.0, 122.0, rgb(0x15, 0x3a, 0x58)),
];
/// The chevrons on their spines: how many, how far apart and how tall
/// each is, the first one's place as a share of the height, and how wide
/// the lines are.
const CHEVRONS: (u8, f64, f64, f64, f64) = (4, 7.0, 6.0, 0.24, 1.6);
/// The diamond below those: its place as a share of the height, and how
/// far it reaches up and across.
const DIAMOND: (f64, f64, f64) = (0.66, 11.0, 5.5);
/// Where the first of them stands, on what line, and the room between.
const ROW_AT: (f64, f64, f64) = (18.0, 174.0, 1.0);
/// How far the last one is from the rest at its foot, and how far over it
/// leans, in radians.
const LEAN: (f64, f64) = (20.0, -0.157);
/// The lying books from the bottom: left, width, height and colour.
const PILE: [(f64, f64, f64, Rgb); 3] = [
    (13.0, 160.0, 24.0, rgb(0x6b, 0x23, 0x23)),
    (33.0, 142.0, 19.0, rgb(0x2c, 0x4a, 0x34)),
    (21.0, 150.0, 22.0, rgb(0x22, 0x40, 0x5a)),
];
/// The line they lie on.
const PILE_AT: f64 = 118.0;
/// How far a book comes out when it's pointed at.
const OUT: f64 = 8.0;
/// The gilding.
const GOLD: Rgb = rgb(0xd9, 0xb2, 0x5c);
/// Where a standing book's gilded lines are, as shares of its height, and
/// how wide.
const BANDS: ([f64; 3], f64) = ([0.12, 0.2, 0.8], 3.0);
/// A slip of paper: its colour, width and how far it sticks out.
const SLIP: (Rgb, f64, f64) = (rgb(0xf6, 0xec, 0xc6), 7.0, 9.0);
/// A crystal: its middle, width, height and colour.
const CRYSTALS: [(f64, f64, f64, Rgb); 5] = [
    (30.0, 18.0, 58.0, rgb(0xc7, 0x7d, 0xff)),
    (55.0, 21.0, 80.0, rgb(0x5f, 0xf4, 0xff)),
    (82.0, 25.0, 102.0, rgb(0xff, 0x5f, 0xb8)),
    (109.0, 21.0, 74.0, rgb(0x5f, 0xf4, 0xff)),
    (133.0, 18.0, 52.0, rgb(0xc7, 0x7d, 0xff)),
];
/// The crystals' stand, and how far down their points reach from the top.
const STAND: (Area, f64) = (area(14.0, 134.0, 150.0, 146.0), 16.0);
/// The standing cases: the colour of each, their width and height, and
/// the gap between them.
const CASES: ([Tint; 5], (f64, f64), f64) = (
    [
        gel::BERRY,
        gel::TANGERINE,
        gel::LEAF,
        gel::BONDI,
        gel::GRAPE,
    ],
    (23.0, 124.0),
    3.0,
);
/// The label on a case's spine: how far in from its sides, and from and
/// to where, as shares of its height.
const SPINE: (f64, f64, f64) = (5.0, 0.16, 0.7);
/// The lying cases from the bottom: how far in from the left, and their
/// colour.
const STACK: [(f64, Tint); 5] = [
    (24.0, gel::LIME),
    (32.0, SMOKE),
    (20.0, gel::LIME),
    (30.0, gel::BERRY),
    (26.0, SMOKE),
];
/// Black plastic.
const SMOKE: Tint = Tint {
    light: gel::LIME.light,
    body: rgb(0x3a, 0x42, 0x30),
    deep: gel::NIGHT,
};
/// A lying case's width and height.
const LYING: (f64, f64) = (148.0, 15.0);
/// The loose disc on the stack: its radii, and its hole's.
const DISC: ((f64, f64), (f64, f64)) = ((50.0, 9.0), (8.0, 1.8));
/// The disc's silver.
const SILVER: Rgb = rgb(0xdc, 0xe4, 0xee);
/// The box a note's first line shows in: height, text size, and how wide a
/// letter is as a share of that.
const TIP: (f64, f64, f64) = (20.0, 12.0, 0.56);

/// The widget's size.
pub fn size(look: Look) -> (f64, f64) {
    let [row, pile, crystals] = SIZES;
    match look {
        Look::Row | Look::Cases | Look::Deco => row,
        Look::Pile | Look::Stack => pile,
        Look::Crystals => crystals,
    }
}

/// How many notes they hold.
pub fn count(look: Look) -> u8 {
    let count = match look {
        Look::Row => ROW.len(),
        Look::Pile => PILE.len(),
        Look::Crystals => CRYSTALS.len(),
        Look::Cases => CASES.0.len(),
        Look::Stack => STACK.len(),
        Look::Deco => DECO.len(),
    };
    u8::try_from(count).unwrap_or(u8::MAX)
}

/// Draws them. `notes` has the first line of each note there is, and the
/// mouse may be over the `pointed` one. `hit` is what a click on one does.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    look: Look,
    notes: &[Option<String>],
    pointed: Option<u8>,
    hit: impl Fn(u8) -> Action,
) {
    let note = |n: u8| notes.get(usize::from(n)).and_then(Option::as_ref);
    let state = |n: u8| (note(n).is_some(), pointed == Some(n));
    let areas = match look {
        Look::Row => draw_row(pen, &ROW, false, state),
        Look::Deco => draw_row(pen, &DECO, true, state),
        Look::Pile => draw_pile(pen, state),
        Look::Crystals => draw_crystals(pen, state),
        Look::Cases => draw_cases(pen, state),
        Look::Stack => draw_stack(pen, state),
    };
    for (n, area) in (0..).zip(areas) {
        pen.hit(area, hit(n));
    }
    if let Some(n) = pointed {
        let text = note(n).map_or("Write a note", |title| title);
        draw_tip(pen, size(look).0, text);
    }
}

/// Paint that covers what's under it by `alpha`.
fn paint(color: Rgb, alpha: f64) -> Paint {
    Paint { color, alpha }
}

/// The corners of `area`.
fn corners(area: Area) -> [(f64, f64); 4] {
    let Area { x0, y0, x1, y1 } = area;
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// A chevron's line.
type Chevron = [(f64, f64); 3];

/// The gilded patterns on an Art Deco spine: lines for its chevrons, then
/// the corners of its diamond.
fn patterns(book: Area) -> (Vec<Chevron>, [(f64, f64); 4]) {
    let Area { x0, y0, x1, y1 } = book;
    let (tall, middle) = (y1 - y0, f64::midpoint(x0, x1));
    let (count, apart, rise, from, _) = CHEVRONS;
    let chevrons = (0..count).map(|n| {
        let y = y0 + tall * from + f64::from(n) * apart;
        [(x0 + 3.0, y + rise), (middle, y), (x1 - 3.0, y + rise)]
    });
    let (at, up, across) = DIAMOND;
    let y = y0 + tall * at;
    let diamond = [
        (middle, y - up),
        (middle + across, y),
        (middle, y + up),
        (middle - across, y),
    ];
    (chevrons.collect(), diamond)
}

/// Draws the standing `books`, maybe with Art Deco `patterned` spines.
/// `state` says whether each has a note and is pointed at. Returns where
/// each is.
fn draw_row(
    pen: &mut Pen<'_, '_>,
    books: &[Standing],
    patterned: bool,
    state: impl Fn(u8) -> (bool, bool),
) -> Vec<Area> {
    let (mut left, floor, gap) = ROW_AT;
    let wide = size(Look::Row).0;
    pen.glow(
        (wide / 2.0, floor),
        (wide / 2.0, 6.0),
        paint(Rgb::BLACK, 0.7),
    );
    let mut areas = Vec::new();
    for (n, &(width, height, color)) in (0_u8..).zip(books) {
        let leans = usize::from(n).saturating_add(1) == books.len();
        let (apart, angle) = if leans { LEAN } else { (0.0, 0.0) };
        left += apart;
        let (has_note, pointed) = state(n);
        let foot = floor - if pointed { OUT } else { 0.0 };
        let pivot = (left + width, foot);
        let mut part = |inner: Area, ink: Paint| {
            pen.polygon(&turned(&corners(inner), pivot, angle), ink);
        };
        let top = foot - height;
        let book = area(left, top, left + width, foot);
        if has_note {
            let (paper, across, out) = SLIP;
            let from = left + (width - across) / 2.0;
            let slip = area(from, top - out, from + across, top + 2.0);
            part(slip, paint(paper, 1.0));
        }
        let color = if pointed {
            mix(INK, color, 0.15)
        } else {
            color
        };
        part(book, paint(color, 1.0));
        let light = Area {
            x1: left + width * 0.28,
            ..book
        };
        part(light, paint(INK, 0.12));
        let shade = Area {
            x0: left + width * 0.72,
            ..book
        };
        part(shade, paint(Rgb::BLACK, 0.3));
        let (bands, thick) = BANDS;
        for share in bands {
            let y = top + height * share;
            let band = area(left, y, left + width, y + thick);
            part(band, paint(GOLD, 0.85));
        }
        if patterned {
            let (chevrons, diamond) = patterns(book);
            for line in chevrons {
                let line = turned(&line, pivot, angle);
                pen.line_width(&line, CHEVRONS.4, paint(GOLD, 1.0));
            }
            let diamond = turned(&diamond, pivot, angle);
            pen.polygon(&diamond, paint(GOLD, 1.0));
        }
        // Where it leans to counts too.
        let reach = height * angle.abs().sin();
        let hit = area(left - reach, floor - height, left + width, floor);
        areas.push(hit);
        left += width + gap;
    }
    areas
}

/// Draws the lying books, as [`draw_row`] does the standing ones.
fn draw_pile(
    pen: &mut Pen<'_, '_>,
    state: impl Fn(u8) -> (bool, bool),
) -> Vec<Area> {
    let middle = size(Look::Pile).0 / 2.0;
    pen.glow((middle, PILE_AT), (middle, 6.0), paint(Rgb::BLACK, 0.7));
    let (mut floor, mut top_of) = (PILE_AT, middle);
    let mut areas = Vec::new();
    for (n, (left, width, height, color)) in (0..).zip(PILE) {
        let (has_note, pointed) = state(n);
        let left_now = left + if pointed { OUT } else { 0.0 };
        let right = left_now + width;
        let top = floor - height;
        if has_note {
            let (paper, across, out) = SLIP;
            let from = top + (height - across) / 2.0;
            let slip = area(right - 2.0, from, right + out, from + across);
            pen.fill(slip, paint(paper, 1.0));
        }
        let color = if pointed {
            mix(INK, color, 0.15)
        } else {
            color
        };
        let book = area(left_now, top, right, floor);
        pen.shaded_box(book, 3.0, |down| {
            if down < 0.25 {
                mix(INK, color, 0.13)
            } else {
                mix(Rgb::BLACK, color, (down - 0.25) * 0.4)
            }
        });
        for x in [left_now + 20.0, right - 24.0] {
            pen.fill(area(x, top, x + 4.0, floor), paint(GOLD, 1.0));
        }
        areas.push(area(left, top, left + width, floor));
        top_of = left_now + width / 2.0;
        floor = top;
    }
    draw_glasses(pen, (top_of, floor));
    areas
}

/// Draws round reading glasses lying at `x`, on the line `floor`.
fn draw_glasses(pen: &mut Pen<'_, '_>, (x, floor): (f64, f64)) {
    for right in [-20.0, 20.0] {
        let rim = ellipse((x + right, floor - 8.0), (16.0, 8.0));
        pen.polygon(&rim, paint(INK, 0.12));
        let mut closed = rim.clone();
        closed.extend(rim.first());
        pen.line_width(&closed, 2.5, paint(GOLD, 1.0));
    }
    let bridge = [(x - 4.0, floor - 9.0), (x + 4.0, floor - 9.0)];
    pen.line_width(&bridge, 2.5, paint(GOLD, 1.0));
}

/// Draws the crystals, as [`draw_row`] does the books.
fn draw_crystals(
    pen: &mut Pen<'_, '_>,
    state: impl Fn(u8) -> (bool, bool),
) -> Vec<Area> {
    let (stand, point) = STAND;
    let foot = stand.y0;
    let mut areas = Vec::new();
    for (n, (x, width, height, color)) in (0..).zip(CRYSTALS) {
        let (has_note, pointed) = state(n);
        let (half, top) = (width / 2.0, foot - height);
        let shape = [
            (x - half, foot),
            (x - half, top + point),
            (x, top),
            (x + half, top + point),
            (x + half, foot),
        ];
        let middle = (x, foot - height / 2.0);
        let glow = if pointed { 0.6 } else { 0.35 };
        pen.glow(middle, (width, height * 0.62), paint(color, glow));
        pen.polygon(&shape, paint(color, if pointed { 0.75 } else { 0.5 }));
        if has_note {
            let light = (half * 0.9, height * 0.34);
            pen.glow(middle, light, paint(INK, 0.95));
        }
        let mut edge = shape.to_vec();
        edge.extend(shape.first());
        pen.line_width(&edge, 1.2, paint(INK, 0.8));
        let facet = [(x, top), (x, foot)];
        pen.line_width(&facet, 1.2, paint(INK, 0.5));
        areas.push(area(x - half, top, x + half, foot));
    }
    let (light, dark) = (rgb(0x6b, 0x7b, 0x94), rgb(0x0d, 0x12, 0x19));
    pen.shaded_box(stand, 4.0, |down| mix(dark, light, down));
    areas
}

/// Draws the standing cases, as [`draw_row`] does the books.
fn draw_cases(
    pen: &mut Pen<'_, '_>,
    state: impl Fn(u8) -> (bool, bool),
) -> Vec<Area> {
    let (mut left, floor, _) = ROW_AT;
    let (tints, (width, height), gap) = CASES;
    let middle = size(Look::Cases).0 / 2.0;
    pen.glow((middle, floor), (middle, 6.0), paint(Rgb::BLACK, 0.6));
    let mut areas = Vec::new();
    for (n, tint) in (0..).zip(tints) {
        let leans = usize::from(n).saturating_add(1) == tints.len();
        let (apart, angle) = if leans { LEAN } else { (0.0, 0.0) };
        left += apart;
        let (has_note, pointed) = state(n);
        let foot = floor - if pointed { OUT } else { 0.0 };
        let pivot = (left + width, foot);
        let mut part = |inner: Area, ink: Paint| {
            pen.polygon(&turned(&corners(inner), pivot, angle), ink);
        };
        let top = foot - height;
        if has_note {
            let (paper, across, out) = SLIP;
            let from = left + (width - across) / 2.0;
            let slip = area(from, top - out, from + across, top + 2.0);
            part(slip, paint(paper, 1.0));
        }
        let case = area(left, top, left + width, foot);
        let body = if pointed {
            mix(INK, tint.body, 0.2)
        } else {
            tint.body
        };
        part(case, paint(tint.deep, 0.85));
        part(gel::inset(case, 1.2), paint(body, 0.8));
        let (into, from, to) = SPINE;
        let label = area(
            left + into,
            top + height * from,
            left + width - into,
            top + height * to,
        );
        part(label, paint(INK, 0.88));
        // The song titles, too small to read.
        for line in 0..4_u8 {
            let x0 = label.x0 + 2.0 + f64::from(line) * 2.8;
            let y0 = label.y0 + 5.0;
            let y1 = label.y1 - 6.0 - f64::from(line) * 11.0;
            part(area(x0, y0, x0 + 1.2, y1), paint(tint.deep, 0.75));
        }
        let shine = area(left + 2.0, top + 2.0, left + 5.0, foot - 2.0);
        part(shine, paint(INK, 0.6));
        let bottom = area(left + 2.0, foot - 12.0, left + width - 2.0, foot);
        part(bottom, paint(tint.light, 0.35));
        // Where it leans to counts too.
        let reach = height * angle.abs().sin();
        areas.push(area(left - reach, floor - height, left + width, floor));
        left += width + gap;
    }
    areas
}

/// Draws the lying cases, as [`draw_row`] does the books.
fn draw_stack(
    pen: &mut Pen<'_, '_>,
    state: impl Fn(u8) -> (bool, bool),
) -> Vec<Area> {
    let middle = size(Look::Stack).0 / 2.0;
    pen.glow((middle, PILE_AT), (middle, 6.0), paint(Rgb::BLACK, 0.6));
    let (width, height) = LYING;
    let mut floor = PILE_AT;
    let mut areas = Vec::new();
    for (n, (left, tint)) in (0..).zip(STACK) {
        let (has_note, pointed) = state(n);
        let from = left + if pointed { OUT } else { 0.0 };
        let top = floor - height;
        let case = area(from, top, from + width, floor);
        if has_note {
            let (paper, across, out) = SLIP;
            let y0 = top + (height - across) / 2.0;
            let right = case.x1;
            let slip = area(right - 2.0, y0, right + out, y0 + across);
            pen.fill(slip, paint(paper, 1.0));
        }
        let mut shown = tint;
        if pointed {
            shown.body = mix(INK, tint.body, 0.2);
        }
        gel::plastic(pen, case, 3.0, shown, 0.9);
        let label = area(from + 26.0, top + 4.0, from + 92.0, floor - 4.0);
        pen.fill(label, paint(tint.light, 0.9));
        let title = area(from + 30.0, top + 6.6, from + 70.0, top + 8.4);
        pen.fill(title, paint(gel::NIGHT, 0.9));
        let hinge = area(from + 12.0, top + 1.0, from + 14.0, floor - 1.0);
        pen.fill(hinge, paint(tint.light, 0.6));
        areas.push(area(left, top, left + width, floor));
        floor = top;
    }
    let (radii, hole) = DISC;
    let lying = (middle, floor - radii.1);
    pen.polygon(&ellipse(lying, radii), paint(SILVER, 1.0));
    let sheen = [(-24.0, gel::PINK), (24.0, gel::LIME.body)];
    for (right, color) in sheen {
        let at = (lying.0 + right, lying.1);
        pen.glow(at, (18.0, 6.5), paint(color, 0.75));
    }
    pen.polygon(&ellipse(lying, hole), paint(gel::NIGHT, 0.9));
    areas
}

/// Shows `text` above them, in a widget `wide` units wide.
fn draw_tip(pen: &mut Pen<'_, '_>, wide: f64, text: &str) {
    let (height, size, letter) = TIP;
    let letters = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    let half = (f64::from(letters) * size * letter / 2.0 + 8.0).min(wide / 2.0);
    let middle = wide / 2.0;
    let plate = area(middle - half, 0.0, middle + half, height);
    let ground = rgb(0x16, 0x18, 0x1e);
    pen.shaded_box(plate, 5.0, |_| ground);
    let at = (middle, height / 2.0 + size * 0.35);
    pen.text(at, size, 1.0, Align::Center, text);
}
