//! The weather's icons, all drawn from circles, lines and polygons.

use std::f64::consts::TAU;

use super::super::Pen;
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::weather::Sky;

/// What an icon is drawn with.
#[derive(Clone, Copy)]
pub struct Colors {
    /// The sun, and lightning.
    pub sun: Rgb,
    /// The moon.
    pub moon: Rgb,
    /// The clouds.
    pub cloud: Rgb,
    /// Rain, snow and fog.
    pub drops: Rgb,
    /// The outline round everything, if there's one.
    pub outline: Option<Rgb>,
}

/// The outline's width, in shares of the icon's radius, as is every
/// length below.
const OUTLINE: f64 = 0.07;
/// The sun's disc, and where its rays start and end.
const SUN: (f64, f64, f64) = (0.42, 0.56, 0.84);
/// How many rays it has, and their width.
const RAYS: (u8, f64) = (12, 0.08);
/// The moon's radius, and how far off and how big the bite out of it is.
const MOON: (f64, f64, f64) = (0.62, 0.34, 0.56);
/// Points along each of the moon's edges.
const MOON_STEPS: u8 = 24;
/// The puffs a cloud is made of: middle and radius.
const PUFFS: [((f64, f64), f64); 4] = [
    ((-0.5, 0.12), 0.3),
    ((-0.16, -0.14), 0.4),
    ((0.24, -0.02), 0.34),
    ((0.56, 0.16), 0.26),
];
/// The cloud's flat bottom: left, top, right and bottom.
const BASE: Area = Area {
    x0: -0.5,
    y0: 0.0,
    x1: 0.56,
    y1: 0.42,
};
/// The sun or moon behind a cloud: where, and how big.
const BEHIND: ((f64, f64), f64) = ((0.34, -0.34), 0.72);
/// How far up a cloud with something falling from it is.
const LIFT: f64 = 0.24;
/// Where drops fall from, and how long, slanted and wide they are.
const DROPS: ([f64; 4], f64, f64, f64) =
    ([-0.42, -0.12, 0.18, 0.48], 0.34, 0.12, 0.085);
/// The top of what falls.
const FALLS_FROM: f64 = 0.34;
/// Snowflakes: their middles, radius and the width of their arms.
const FLAKES: ([(f64, f64); 3], f64, f64) =
    ([(-0.36, 0.5), (0.04, 0.68), (0.44, 0.5)], 0.15, 0.055);
/// The lightning's corners.
const BOLT: [(f64, f64); 6] = [
    (0.1, 0.1),
    (-0.2, 0.52),
    (0.0, 0.52),
    (-0.12, 0.92),
    (0.28, 0.4),
    (0.07, 0.4),
];
/// The fog's lines: how far left and right, and how far down.
const FOG: [(f64, f64, f64); 3] =
    [(-0.62, 0.5, 0.36), (-0.42, 0.68, 0.56), (-0.56, 0.36, 0.76)];
/// The fog's lines' width.
const FOG_WIDTH: f64 = 0.09;

/// An icon being drawn: its middle, radius and colours.
struct Icon<'p, 'a, 'b> {
    /// Where it's drawn.
    pen: &'p mut Pen<'a, 'b>,
    /// Its middle.
    centre: (f64, f64),
    /// Half its width.
    radius: f64,
    /// Its colours.
    colors: Colors,
}

/// Draws `sky`, `radius` units from its middle to its edges.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    (sky, night): (Sky, bool),
    (centre, radius): ((f64, f64), f64),
    colors: Colors,
) {
    let mut icon = Icon {
        pen,
        centre,
        radius,
        colors,
    };
    match sky {
        Sky::Clear => icon.light((0.0, 0.0), 1.0, night),
        Sky::Partly => {
            icon.light(BEHIND.0, BEHIND.1, night);
            icon.cloud(LIFT / 2.0);
        }
        Sky::Cloudy => icon.cloud(0.0),
        Sky::Fog => {
            icon.cloud(-LIFT);
            for (from, to, y) in FOG {
                let color = icon.colors.drops;
                icon.line(&[(from, y), (to, y)], FOG_WIDTH, color);
            }
        }
        Sky::Rain => {
            icon.rain();
            icon.cloud(-LIFT);
        }
        Sky::Snow => {
            icon.cloud(-LIFT);
            icon.snow();
        }
        Sky::Storm => {
            icon.rain();
            icon.cloud(-LIFT);
            icon.bolt();
        }
    }
}

impl Icon<'_, '_, '_> {
    /// Where a point of the icon is, in units.
    fn at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (left, top) = self.centre;
        (left + x * self.radius, top + y * self.radius)
    }

    /// A disc.
    fn disc(&mut self, middle: (f64, f64), radius: f64, color: Rgb) {
        let middle = self.at(middle);
        self.pen.circle(middle, radius * self.radius, color, 1.0);
    }

    /// A line.
    fn line(&mut self, points: &[(f64, f64)], width: f64, color: Rgb) {
        let points: Vec<_> = points.iter().map(|&p| self.at(p)).collect();
        let width = width * self.radius;
        self.pen
            .line_width(&points, width, Paint { color, alpha: 1.0 });
    }

    /// A filled shape, with the outline if there's one.
    fn shape(&mut self, corners: &[(f64, f64)], color: Rgb) {
        let points: Vec<_> = corners.iter().map(|&p| self.at(p)).collect();
        self.pen.polygon(&points, Paint { color, alpha: 1.0 });
        if let Some(outline) = self.colors.outline {
            let round: Vec<_> =
                corners.iter().chain(corners.first()).copied().collect();
            self.line(&round, OUTLINE, outline);
        }
    }

    /// The sun, or at `night` the moon, its size a share of the icon's.
    fn light(&mut self, middle: (f64, f64), size: f64, night: bool) {
        if night {
            self.moon(middle, size);
            return;
        }
        let (disc, from, to) = SUN;
        let (count, width) = RAYS;
        let color = self.colors.outline.unwrap_or(self.colors.sun);
        for ray in 0..count {
            let turn = f64::from(ray) / f64::from(count) * TAU;
            let (sin, cos) = turn.sin_cos();
            let out = |far: f64| {
                let far = far * size;
                (middle.0 + sin * far, middle.1 - cos * far)
            };
            self.line(&[out(from), out(to)], width * size, color);
        }
        if let Some(outline) = self.colors.outline {
            self.disc(middle, disc * size + OUTLINE, outline);
        }
        self.disc(middle, disc * size, self.colors.sun);
    }

    /// The moon: a disc with a bite out of its upper right.
    fn moon(&mut self, (x, y): (f64, f64), size: f64) {
        let (radius, off, bite) = MOON;
        // Where the two circles meet, as an angle from the line between
        // their middles, seen from each.
        let near =
            (radius * radius + off * off - bite * bite) / (2.0 * radius * off);
        let far =
            (bite * bite + off * off - radius * radius) / (2.0 * bite * off);
        let (outer, inner) = (near.acos(), far.acos());
        let bite_at = -TAU / 8.0;
        let (sin, cos) = bite_at.sin_cos();
        let point = |middle: (f64, f64), radius: f64, angle: f64| {
            let (dy, dx) = angle.sin_cos();
            let px = middle.0 + dx * radius;
            let py = middle.1 + dy * radius;
            (x + px * size, y + py * size)
        };
        let along = |step: u8| f64::from(step) / f64::from(MOON_STEPS);
        // The long way round the disc, and back along the bite.
        let disc = (0..=MOON_STEPS).map(|step| {
            let sweep = TAU - outer * 2.0;
            point((0.0, 0.0), radius, bite_at + outer + sweep * along(step))
        });
        let edge = (0..=MOON_STEPS).map(|step| {
            // Through the side nearest the disc's middle.
            let back = TAU / 2.0 + bite_at + inner - inner * 2.0 * along(step);
            point((cos * off, sin * off), bite, back)
        });
        let corners: Vec<_> = disc.chain(edge).collect();
        self.shape(&corners, self.colors.moon);
    }

    /// A cloud, `drop` lower than the middle.
    fn cloud(&mut self, drop: f64) {
        if let Some(outline) = self.colors.outline {
            self.puffs(drop, OUTLINE, outline);
        }
        self.puffs(drop, 0.0, self.colors.cloud);
    }

    /// A cloud's shape, `more` bigger all round.
    fn puffs(&mut self, drop: f64, more: f64, color: Rgb) {
        for ((x, y), radius) in PUFFS {
            self.disc((x, y + drop), radius + more, color);
        }
        let (x0, y0) = self.at((BASE.x0, BASE.y0 + drop));
        let (x1, y1) = self.at((BASE.x1, BASE.y1 + drop + more));
        let paint = Paint { color, alpha: 1.0 };
        self.pen.fill(Area { x0, y0, x1, y1 }, paint);
    }

    /// Falling drops.
    fn rain(&mut self) {
        let (from, long, slant, width) = DROPS;
        for (index, x) in (0_u8..).zip(from) {
            // Every other one is lower.
            let y = FALLS_FROM + f64::from(index % 2) * long / 3.0;
            let end = (x - slant, y + long);
            self.line(&[(x, y), end], width, self.colors.drops);
        }
    }

    /// Snowflakes: three lines across each other.
    fn snow(&mut self) {
        let (middles, reach, width) = FLAKES;
        for (x, y) in middles {
            for arm in 0..3_u8 {
                let (sin, cos) = (f64::from(arm) * TAU / 6.0).sin_cos();
                let (dx, dy) = (sin * reach, cos * reach);
                let ends = [(x - dx, y - dy), (x + dx, y + dy)];
                self.line(&ends, width, self.colors.drops);
            }
        }
    }

    /// Lightning.
    fn bolt(&mut self) {
        self.shape(&BOLT, self.colors.sun);
    }
}
