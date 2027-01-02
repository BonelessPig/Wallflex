//! The looks of the 2000s: see-through plastic with a shine on it, in
//! candy colours ("jelly") or in lime and black ("brat"). What's here
//! draws the plastic; each widget says what it makes of it. A third look
//! goes the same ways but is of black lacquer and brass: see `deco.rs`.
//! So do three made of boards: see `rustic.rs`.

use super::book::ICON;
use super::own::{self, Own};
use super::rustic::Boards;
use super::{Action, Align, INK, Pen, deco, rustic, whole};
use crate::canvas::{Area, Paint, mix};
use crate::color::{Rgb, rgb};

/// Which of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gel {
    /// Candy colours, another for each widget.
    Jelly,
    /// Lime with black and pink.
    Brat,
    /// Art Deco: no plastic, but black lacquer and brass.
    Deco,
    /// A pirate's ship: timber, rope and brass.
    Pirate,
    /// The Wild West: barn wood, leather and tin stars.
    West,
    /// A hut on the beach: driftwood and bamboo.
    Beach,
    /// One someone made, from one of the last three.
    Own(&'static Own),
}

/// A colour of plastic: where it's lit, on the whole, and in the shade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    /// Its edges and where light comes through.
    pub light: Rgb,
    /// Most of it.
    pub body: Rgb,
    /// Where it's thick.
    pub deep: Rgb,
}

/// A tint of these three.
const fn tint(light: Rgb, body: Rgb, deep: Rgb) -> Tint {
    Tint { light, body, deep }
}

/// Sea blue.
pub const BONDI: Tint = tint(
    rgb(0xB8, 0xF6, 0xFF),
    rgb(0x17, 0xB4, 0xD4),
    rgb(0x00, 0x5F, 0x82),
);
/// Purple.
pub const GRAPE: Tint = tint(
    rgb(0xE6, 0xC8, 0xFF),
    rgb(0x9A, 0x4F, 0xE0),
    rgb(0x45, 0x12, 0x8C),
);
/// Orange.
pub const TANGERINE: Tint = tint(
    rgb(0xFF, 0xE0, 0xA8),
    rgb(0xFF, 0x8A, 0x1E),
    rgb(0xB0, 0x3C, 0x00),
);
/// Pink.
pub const BERRY: Tint = tint(
    rgb(0xFF, 0xC6, 0xD8),
    rgb(0xFF, 0x3F, 0x7C),
    rgb(0x9C, 0x0A, 0x44),
);
/// Green.
pub const LEAF: Tint = tint(
    rgb(0xEC, 0xFF, 0xA6),
    rgb(0x93, 0xD9, 0x1A),
    rgb(0x3C, 0x7A, 0x00),
);
/// Blue.
pub const BLUE: Tint = tint(
    rgb(0xC4, 0xD8, 0xFF),
    rgb(0x4A, 0x7D, 0xFF),
    rgb(0x14, 0x30, 0xA0),
);
/// Clear.
pub const ICE: Tint = tint(
    rgb(0xFF, 0xFF, 0xFF),
    rgb(0xDF, 0xF2, 0xFA),
    rgb(0x8F, 0xB4, 0xC8),
);
/// The lime of [`Gel::Brat`].
pub const LIME: Tint = tint(
    rgb(0xE4, 0xFF, 0x8A),
    rgb(0x8A, 0xCE, 0x00),
    rgb(0x3F, 0x66, 0x00),
);
/// Its black.
pub const NIGHT: Rgb = rgb(0x0A, 0x0D, 0x07);
/// Its pink.
pub const PINK: Rgb = rgb(0xFF, 0x4F, 0xB8);

/// How solid the plastic is, and the darker screen set in it.
const SOLID: (f64, f64) = (0.8, 0.9);
/// How much of a tint's shade there is in a screen of that tint.
const SCREEN_SHADE: f64 = 0.34;
/// Room for the shadow round a pane, the pane's corners, how wide its
/// rim is, and the corners of the screen in it.
const PANE: (f64, f64, f64, f64) = (3.0, 18.0, 11.0, 9.0);
/// The shine along the top of a pane's rim: how far in from the sides
/// and the top, its height and how strong it is.
const PANE_SHINE: (f64, f64, f64, f64) = (9.0, 1.8, 5.0, 0.7);
/// The ribs along the rim: how far apart, and their opacity.
const RIBS: (f64, f64) = (3.0, 0.1);
/// The edges of the plastic, outside in: how far in, width and opacity.
const EDGES: [(f64, f64, f64); 3] =
    [(0.0, 1.2, 0.85), (1.6, 2.4, 0.4), (1.2, 1.0, 0.85)];
/// An icon on a button of plastic: its size, the button and its corners.
const BUTTON: (f64, Area, f64) = (
    64.0,
    Area {
        x0: 4.0,
        y0: 3.0,
        x1: 60.0,
        y1: 59.0,
    },
    18.0,
);
/// The shine on that button.
const BUTTON_SHINE: Area = Area {
    x0: 9.0,
    y0: 5.5,
    x1: 55.0,
    y1: 27.0,
};
/// The shine's opacity at its top, at rest and when pointed at.
const SHINE: (f64, f64) = (0.75, 0.95);
/// How much lighter a button is when pointed at.
const LIT: f64 = 0.25;
/// How wide the icon's lines are.
const ICON_LINE: f64 = 2.6;
/// The candy ones' sign, a pear: the right half's outline from the top
/// down, and its leaf, `1` from its middle to its foot.
const PEAR: [(f64, f64); 13] = [
    (0.0, -0.6),
    (0.14, -0.56),
    (0.25, -0.43),
    (0.31, -0.2),
    (0.35, -0.03),
    (0.46, 0.14),
    (0.57, 0.31),
    (0.62, 0.54),
    (0.58, 0.72),
    (0.46, 0.87),
    (0.29, 0.96),
    (0.15, 0.99),
    (0.0, 1.0),
];
/// The leaf.
const LEAF_SHAPE: [(f64, f64); 7] = [
    (0.03, -0.68),
    (0.08, -0.88),
    (0.25, -1.03),
    (0.52, -1.08),
    (0.48, -0.9),
    (0.31, -0.74),
    (0.15, -0.68),
];
/// The sign on a pane's rim: the pear's size, and the size of "brat".
const SIGN: (f64, f64) = (3.9, 10.0);
/// Points along each round corner.
const CORNER_STEPS: u8 = 8;

/// The size of a button with an icon.
pub const BUTTON_SIZE: (f64, f64) = (BUTTON.0, BUTTON.0);

impl Gel {
    /// Each of them.
    pub const BUILT_IN: [Self; 6] = [
        Self::Jelly,
        Self::Brat,
        Self::Deco,
        Self::Pirate,
        Self::West,
        Self::Beach,
    ];

    /// What the config calls it, and what the settings app does.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Jelly => ("jelly", "Jelly (2000s, see-through)"),
            Self::Brat => ("brat", "Brat (2000s cyber)"),
            Self::Deco => ("deco", "Art Deco (lacquer and brass)"),
            Self::Pirate => ("pirate", "Pirate (timber and rope)"),
            Self::West => ("west", "Wild West (barn wood and leather)"),
            Self::Beach => ("beach", "Beach (bamboo and straw)"),
            Self::Own(own) => (&own.name, &own.label),
        }
    }

    /// Every one there is: the built-in ones, then those people made.
    pub fn all() -> Vec<Self> {
        let own = own::all().into_iter().map(Self::Own);
        Self::BUILT_IN.into_iter().chain(own).collect()
    }

    /// The one the config calls `style`, if there is one.
    pub fn named(style: &str) -> Option<Self> {
        Self::all().into_iter().find(|gel| gel.names().0 == style)
    }

    /// What it's like, in a line, for the settings app.
    pub fn about(self) -> &'static str {
        match self {
            Self::Jelly => "See-through electronics in candy colours",
            Self::Brat => "Lime, black and pink, from the cyber 2000s",
            Self::Deco => "Lacquer, brass and emerald, from the 1920s",
            Self::Pirate => "Timber, rope and brass, on a moonlit sea",
            Self::West => "Barn wood, leather and tin stars, at sunset",
            Self::Beach => "Bamboo, straw and seashells, on holiday",
            Self::Own(own) => &own.about,
        }
    }

    /// What it's made of, if that's boards.
    pub fn boards(self) -> Option<&'static Boards> {
        rustic::of(self)
    }

    /// The colour of something that's `own` when it's candy.
    pub fn tint(self, own: Tint) -> Tint {
        match self {
            Self::Brat => LIME,
            Self::Deco => deco::BRASS,
            _ => self.boards().map_or(own, |boards| boards.wood),
        }
    }

    /// The colour of a screen set in plastic of this tint.
    pub fn screen(self, tint: Tint) -> Rgb {
        match self {
            Self::Brat => NIGHT,
            Self::Deco => deco::LACQUER,
            _ => match self.boards() {
                Some(boards) => boards.screen,
                None => mix(tint.deep, Rgb::BLACK, SCREEN_SHADE),
            },
        }
    }

    /// The colour of what's printed on the plastic.
    pub fn print(self) -> Rgb {
        match self {
            Self::Brat | Self::Deco => NIGHT,
            _ => self.boards().map_or(INK, |boards| boards.button.1),
        }
    }

    /// The colour of what stands out on its screens.
    pub fn light(self) -> Rgb {
        match self {
            Self::Brat => LIME.body,
            Self::Deco => deco::BRASS.body,
            _ => self.boards().map_or(TANGERINE.body, |boards| boards.light),
        }
    }
}

/// `area`, `by` smaller on every side.
pub fn inset(area: Area, by: f64) -> Area {
    Area {
        x0: area.x0 + by,
        y0: area.y0 + by,
        x1: area.x1 - by,
        y1: area.y1 - by,
    }
}

/// The outline of `area` with round corners, clockwise.
pub fn outline(area: Area, radius: f64) -> Vec<(f64, f64)> {
    let (left, right) = (area.x0 + radius, area.x1 - radius);
    let (top, bottom) = (area.y0 + radius, area.y1 - radius);
    // Clockwise from the top right.
    let middles = [(right, top), (right, bottom), (left, bottom), (left, top)];
    let quarters = [0.0, 0.25, 0.5, 0.75];
    let mut corners = Vec::new();
    for ((x, y), quarter) in middles.into_iter().zip(quarters) {
        for step in 0..=CORNER_STEPS {
            let share = f64::from(step) / f64::from(CORNER_STEPS);
            let turn = (quarter + 0.25 * share) * std::f64::consts::TAU;
            let (across, up) = turn.sin_cos();
            corners.push((x + across * radius, y - up * radius));
        }
    }
    corners
}

/// Draws a piece of plastic with round corners, without its shine.
pub(super) fn plastic(
    pen: &mut Pen<'_, '_>,
    area: Area,
    corner: f64,
    tint: Tint,
    alpha: f64,
) {
    pen.soft_box(area, corner, |down| {
        let color = if down < 0.3 {
            mix(tint.body, tint.light, 0.6 + down / 0.75)
        } else {
            mix(tint.deep, tint.body, (down - 0.3) * 0.7)
        };
        Paint { color, alpha }
    });
    for ((into, width, alpha), color) in
        EDGES.into_iter().zip([tint.deep, tint.deep, tint.light])
    {
        let mut line = outline(inset(area, into), (corner - into).max(0.5));
        line.extend(line.first().copied());
        pen.line_width(&line, width, Paint { color, alpha });
    }
}

/// Draws the shine on something, strongest at its top.
pub(super) fn shine(
    pen: &mut Pen<'_, '_>,
    area: Area,
    corner: f64,
    strongest: f64,
) {
    pen.soft_box(area, corner, |down| Paint {
        color: INK,
        alpha: strongest * (1.0 - down * 0.92),
    });
}

/// Draws an empty pane of this size: a dark screen in a rim of plastic.
pub(super) fn draw_pane(
    pen: &mut Pen<'_, '_>,
    (width, height): (f64, f64),
    gel: Gel,
    own: Tint,
) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    if gel == Gel::Deco {
        deco::draw_pane(pen, (width, height));
        return;
    }
    if let Some(boards) = rustic::of(gel) {
        let boards = pen.colors.on(boards);
        rustic::draw_pane(pen, (width, height), &boards);
        return;
    }
    let tint = pen.colors.tint(gel, own);
    let (room, corner, rim, screen_corner) = PANE;
    let all = Area {
        x0: 0.0,
        y0: 0.0,
        x1: width,
        y1: height,
    };
    let case = inset(all, room);
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.16,
    };
    pen.soft_box(inset(all, room / 2.0), corner + 1.0, |_| shadow);
    let (solid, screen_solid) = SOLID;
    plastic(pen, case, corner, tint, solid);
    if gel == Gel::Jelly {
        draw_ribs(pen, case, (corner, rim));
    }
    let (side, top, tall, strong) = PANE_SHINE;
    let lit = Area {
        x0: case.x0 + side,
        y0: case.y0 + top,
        x1: case.x1 - side,
        y1: case.y0 + top + tall,
    };
    shine(pen, lit, tall / 2.0, strong);
    let screen = inset(case, rim);
    let color = gel.screen(tint);
    let glass = Paint {
        color,
        alpha: screen_solid,
    };
    pen.soft_box(screen, screen_corner, |_| glass);
    let mut line = outline(screen, screen_corner);
    line.extend(line.first().copied());
    let edge = Paint {
        color: tint.light,
        alpha: 0.7,
    };
    pen.line_width(&line, 1.0, edge);
    let foot = f64::midpoint(screen.y1, case.y1);
    draw_sign(pen, gel, (f64::midpoint(case.x0, case.x1), foot));
    // Text and cut-outs blend with the screen, not what's behind it.
    pen.background = mix(color, pen.background, screen_solid);
}

/// Draws a pear, `radius` from its middle to its foot.
pub(super) fn draw_pear(
    pen: &mut Pen<'_, '_>,
    (x, y): (f64, f64),
    radius: f64,
    paint: Paint,
) {
    let right = PEAR.into_iter();
    let left = PEAR.into_iter().rev().map(|(across, down)| (-across, down));
    let place =
        |(across, down): (f64, f64)| (x + across * radius, y + down * radius);
    let body: Vec<_> = right.chain(left).map(place).collect();
    pen.polygon(&body, paint);
    pen.polygon(&LEAF_SHAPE.map(place), paint);
}

/// Draws the sign in the middle of a pane's rim, at its foot.
fn draw_sign(pen: &mut Pen<'_, '_>, gel: Gel, (x, y): (f64, f64)) {
    let (pear, words) = SIGN;
    let color = gel.print();
    match gel {
        Gel::Jelly => draw_pear(pen, (x, y), pear, Paint { color, alpha: 1.0 }),
        Gel::Brat => {
            let foot = (x, y + words * 0.27);
            pen.text_in(color, foot, words, 1.0, Align::Center, "brat");
        }
        Gel::Deco => deco::draw_sun(pen, (x, y)),
        Gel::Pirate | Gel::West | Gel::Beach | Gel::Own(_) => {
            if let Some(boards) = rustic::of(gel) {
                rustic::draw_sign(pen, (x, y), pear, boards);
            }
        }
    }
}

/// Draws the ribs along the top and bottom of a pane's rim.
fn draw_ribs(pen: &mut Pen<'_, '_>, case: Area, (corner, rim): (f64, f64)) {
    let (apart, alpha) = RIBS;
    let paint = Paint { color: INK, alpha };
    let mut x0 = case.x0 + corner;
    while x0 < case.x1 - corner {
        let x1 = x0 + apart / 2.0;
        for (y0, y1) in [
            (case.y0 + 2.0, case.y0 + rim),
            (case.y1 - rim, case.y1 - 2.0),
        ] {
            pen.fill(Area { x0, y0, x1, y1 }, paint);
        }
        x0 += apart;
    }
}

/// Draws a button with an icon on it, brighter when `hovered`; a click on
/// it is `action`. `icon` draws in lines of a width and paint.
pub(super) fn draw_button(
    pen: &mut Pen<'_, '_>,
    (gel, own): (Gel, Tint),
    hovered: bool,
    action: Action,
    icon: impl Fn(&mut Pen<'_, '_>, f64, Paint),
) {
    if gel == Gel::Deco {
        deco::draw_button(pen, hovered, action, icon);
        return;
    }
    if let Some(boards) = rustic::of(gel) {
        let boards = pen.colors.on(boards);
        rustic::draw_button(pen, &boards, hovered, action, icon);
        return;
    }
    let (size, face, corner) = BUTTON;
    let mut tint = pen.colors.tint(gel, own);
    if hovered {
        tint.body = mix(INK, tint.body, LIT);
        tint.deep = mix(INK, tint.deep, LIT);
    }
    pen.glow(
        (size / 2.0, face.y1),
        (size / 2.0, 5.0),
        Paint {
            color: Rgb::BLACK,
            alpha: 0.45,
        },
    );
    plastic(pen, face, corner, tint, 0.92);
    let origin = pen.origin;
    let into = (size - ICON) / 2.0;
    pen.origin = (origin.0 + into, origin.1 + into - 1.0);
    if gel == Gel::Jelly {
        // So white shows on the lightest of them.
        let color = tint.deep;
        icon(pen, ICON_LINE * 2.0, Paint { color, alpha: 0.4 });
    }
    let color = gel.print();
    icon(pen, ICON_LINE, Paint { color, alpha: 1.0 });
    pen.origin = origin;
    let strongest = if hovered { SHINE.1 } else { SHINE.0 };
    shine(pen, BUTTON_SHINE, corner * 0.6, strongest * 0.7);
    pen.hit(whole(BUTTON_SIZE), action);
}

#[cfg(test)]
mod tests {
    use super::{Gel, inset, outline};
    use crate::canvas::Area;

    #[test]
    fn go_by_name() {
        for gel in Gel::BUILT_IN {
            assert_eq!(Gel::named(gel.names().0), Some(gel));
        }
        assert_eq!(Gel::named("hologram"), None);
    }

    #[test]
    fn outlines_stay_inside() {
        let area = Area {
            x0: 2.0,
            y0: 3.0,
            x1: 42.0,
            y1: 33.0,
        };
        for (x, y) in outline(area, 9.0) {
            assert!(x > 1.99 && x < 42.01 && y > 2.99 && y < 33.01);
        }
        let smaller = inset(area, 5.0);
        assert_eq!((smaller.x0, smaller.y1), (7.0, 28.0));
    }
}
