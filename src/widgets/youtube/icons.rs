//! The icons on the TV's buttons, drawn to suit the TV: engraved in
//! ivory push buttons, or as glowing lines.

use super::{Area, INK, Paint, Pen, QUIET, Rgb};
use crate::canvas::mix;
use crate::tv::Buttons;
use crate::widgets::gel::{self, Gel, Tint};
use crate::widgets::props::ellipse;
use crate::widgets::{deco, rustic};

/// How big a push button is, as a share of the row's height.
const CAP: f64 = 0.46;
/// An icon's size, as a share of its button's.
const SIGN: f64 = 0.5;
/// An icon's size without a button round it, as a share of the row's
/// height.
const BARE: f64 = 0.27;
/// An icon's line weight, as a share of its size.
const WEIGHT: f64 = 0.28;
/// A glowing icon's line weight, and the glow's round it.
const GLOW_WEIGHT: (f64, f64) = (0.2, 0.75);
/// The glow's opacity at rest and under the pointer.
const GLOW_ALPHA: (f64, f64) = (0.16, 0.4);
/// The hexagon round a glowing icon: how solid its inside and outline
/// are.
const PANE_ALPHA: (f64, f64) = (0.1, 0.5);
/// The hexagon's line weight, as a share of the button's size.
const PANE_WEIGHT: f64 = 0.07;
/// How far a push button's shadow drops and its top is raised, as
/// shares of its size.
const RAISED: f64 = 0.07;
/// The top's size, as a share of the push button's.
const TOP: f64 = 0.84;
/// The shadow's opacity.
const SHADOW: f64 = 0.65;
/// A push button's edge.
const EDGE: Rgb = Rgb {
    r: 0x9a,
    g: 0x89,
    b: 0x66,
};
/// Its top, at rest and under the pointer.
const IVORY: (Rgb, Rgb) = (
    Rgb {
        r: 0xdd,
        g: 0xd0,
        b: 0xb0,
    },
    Rgb {
        r: 0xff,
        g: 0xf6,
        b: 0xdc,
    },
);
/// The icon engraved in it, at rest and under the pointer.
const ENGRAVED: (Rgb, Rgb) = (
    Rgb {
        r: 0x3b,
        g: 0x2a,
        b: 0x1c,
    },
    Rgb {
        r: 0xb0,
        g: 0x2c,
        b: 0x14,
    },
);
/// The shine on a plastic button: how far over its middle, and its radii,
/// as shares of the button's size.
const GEL_SHINE: (f64, f64, f64) = (0.42, 0.66, 0.42);
/// Points a circle is drawn through.
const CIRCLE_STEPS: u32 = 20;

/// What a button does, as an icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A clipboard: plays the link on it.
    Paste,
    /// A magnifying glass.
    Search,
    /// A house: the website's front page.
    Browse,
    /// An arrow to the left.
    Back,
    /// A square, as on a tape deck.
    Stop,
    /// A person.
    SignIn,
    /// Two TVs side by side.
    Mirror,
    /// An arrow down: the previous channel.
    Down,
    /// An arrow up: the next channel.
    Up,
    /// A loudspeaker and a minus.
    Quieter,
    /// A loudspeaker and a plus.
    Louder,
}

/// A line through points from -1 to 1 each way, down being positive.
type Stroke = Vec<(f64, f64)>;

/// Part of a circle, from `from` to `to` twentieths of a turn clockwise
/// from the top.
fn curve((x, y): (f64, f64), radius: f64, from: u32, to: u32) -> Stroke {
    (from..=to)
        .map(|step| {
            let turn = f64::from(step) / f64::from(CIRCLE_STEPS);
            let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
            (x + sin * radius, y - cos * radius)
        })
        .collect()
}

/// A whole circle.
fn circle(centre: (f64, f64), radius: f64) -> Stroke {
    curve(centre, radius, 0, CIRCLE_STEPS)
}

/// A loudspeaker on the left.
fn speaker() -> Stroke {
    vec![
        (-1.0, -0.35),
        (-0.65, -0.35),
        (-0.1, -0.85),
        (-0.1, 0.85),
        (-0.65, 0.35),
        (-1.0, 0.35),
        (-1.0, -0.35),
    ]
}

impl Icon {
    /// The lines it's made of.
    fn strokes(self) -> Vec<Stroke> {
        let minus = vec![(0.35, 0.0), (1.0, 0.0)];
        match self {
            Self::Paste => vec![
                vec![
                    (-0.35, -0.75),
                    (-0.75, -0.75),
                    (-0.75, 1.0),
                    (0.75, 1.0),
                    (0.75, -0.75),
                    (0.35, -0.75),
                ],
                vec![
                    (-0.35, -1.0),
                    (0.35, -1.0),
                    (0.35, -0.55),
                    (-0.35, -0.55),
                    (-0.35, -1.0),
                ],
                vec![(-0.3, 0.05), (0.3, 0.05)],
                vec![(-0.3, 0.5), (0.3, 0.5)],
            ],
            Self::Search => {
                vec![circle((-0.2, -0.2), 0.7), vec![(0.3, 0.3), (0.95, 0.95)]]
            }
            Self::Browse => vec![
                vec![(-1.0, 0.05), (0.0, -0.9), (1.0, 0.05)],
                vec![(-0.7, 0.0), (-0.7, 0.9), (0.7, 0.9), (0.7, 0.0)],
                vec![(0.0, 0.85), (0.0, 0.4)],
            ],
            Self::Back => vec![
                vec![(-0.1, -0.8), (-0.9, 0.0), (-0.1, 0.8)],
                vec![(-0.85, 0.0), (0.95, 0.0)],
            ],
            // Solid: each square covers the hole in the one before.
            Self::Stop => [0.6, 0.45, 0.3, 0.15, 0.0]
                .into_iter()
                .map(|half| {
                    vec![
                        (-half, -half),
                        (half, -half),
                        (half, half),
                        (-half, half),
                        (-half, -half),
                    ]
                })
                .collect(),
            Self::SignIn => vec![
                circle((0.0, -0.5), 0.42),
                [
                    vec![(-0.8, 0.95)],
                    curve((0.0, 0.95), 0.8, 15, 25),
                    vec![(-0.8, 0.95)],
                ]
                .concat(),
            ],
            Self::Mirror => [-1.0, 0.15]
                .into_iter()
                .flat_map(|x0: f64| {
                    let x1 = x0 + 0.85;
                    [
                        vec![
                            (x0, -0.6),
                            (x1, -0.6),
                            (x1, 0.25),
                            (x0, 0.25),
                            (x0, -0.6),
                        ],
                        vec![(x0 + 0.15, 0.65), (x1 - 0.15, 0.65)],
                    ]
                })
                .collect(),
            Self::Down => vec![vec![(-0.8, -0.4), (0.0, 0.4), (0.8, -0.4)]],
            Self::Up => vec![vec![(-0.8, 0.4), (0.0, -0.4), (0.8, 0.4)]],
            Self::Quieter => vec![speaker(), minus],
            Self::Louder => {
                vec![speaker(), minus, vec![(0.68, -0.33), (0.68, 0.33)]]
            }
        }
    }

    /// The colour of its button in candy.
    fn tint(self) -> Tint {
        match self {
            Self::Search | Self::Quieter | Self::Louder => gel::TANGERINE,
            Self::Browse | Self::Down | Self::Up => gel::LEAF,
            Self::Paste | Self::Stop => gel::BERRY,
            Self::SignIn | Self::Back => gel::BLUE,
            Self::Mirror => gel::GRAPE,
        }
    }

    /// Draws just the icon, `size` from its middle to each side.
    fn draw(
        self,
        pen: &mut Pen<'_, '_>,
        (x, y): (f64, f64),
        size: f64,
        (weight, paint): (f64, Paint),
    ) {
        for stroke in self.strokes() {
            let line: Vec<_> = stroke
                .into_iter()
                .map(|(across, down)| (x + across * size, y + down * size))
                .collect();
            pen.line_width(&line, weight * size, paint);
        }
    }
}

/// How wide a button is in a row `height` tall, with its room.
pub fn width(height: f64) -> f64 {
    height * CAP * 2.0 + height * 0.2
}

/// Draws a button in the middle of `area`. `color` is the TV's own for
/// what glows.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    area: Area,
    icon: Icon,
    (buttons, color, hovered): (Buttons, Rgb, bool),
) {
    let centre = super::middle(area);
    let height = area.y1 - area.y0;
    let half = height * CAP;
    let size = half * SIGN;
    let pick = |(rest, lit): (Rgb, Rgb)| if hovered { lit } else { rest };
    match buttons {
        Buttons::Plain => {
            // Solid, so lines that cross don't show through each other.
            let color = pick((mix(INK, Rgb::BLACK, QUIET), INK));
            let paint = Paint { color, alpha: 1.0 };
            icon.draw(pen, centre, height * BARE, (WEIGHT, paint));
        }
        Buttons::Ivory => {
            let raised = half * RAISED;
            let (x, y) = centre;
            pen.circle((x, y + raised), half, Rgb::BLACK, SHADOW);
            pen.circle(centre, half * (1.0 - RAISED), EDGE, 1.0);
            let top = (x, y - raised / 2.0);
            pen.circle(top, half * TOP, pick(IVORY), 1.0);
            let color = pick(ENGRAVED);
            let paint = Paint { color, alpha: 1.0 };
            icon.draw(pen, top, size, (WEIGHT, paint));
        }
        Buttons::Glow => {
            let color = pick((color, INK));
            let (x, y) = centre;
            pen.circle(centre, half * TOP, color, PANE_ALPHA.0);
            let hexagon: Vec<_> = (0..=6_u32)
                .map(|corner| {
                    let turn = f64::from(corner) / 6.0;
                    let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
                    (x + cos * half, y + sin * half)
                })
                .collect();
            let edge = Paint {
                color,
                alpha: if hovered { 1.0 } else { PANE_ALPHA.1 },
            };
            pen.line_width(&hexagon, half * PANE_WEIGHT, edge);
            let (dim, bright) = GLOW_ALPHA;
            let glow = Paint {
                color,
                alpha: if hovered { bright } else { dim },
            };
            let line = Paint { color, alpha: 1.0 };
            icon.draw(pen, centre, size, (GLOW_WEIGHT.1, glow));
            icon.draw(pen, centre, size, (GLOW_WEIGHT.0, line));
        }
        Buttons::Jelly => {
            draw_gel(pen, (centre, half), icon, Gel::Jelly, hovered);
        }
        Buttons::Brat => {
            draw_gel(pen, (centre, half), icon, Gel::Brat, hovered);
        }
        Buttons::Pirate => {
            let boards = &rustic::PIRATE;
            draw_rustic(pen, (centre, half), icon, boards, hovered);
        }
        Buttons::West => {
            let boards = &rustic::WEST;
            draw_rustic(pen, (centre, half), icon, boards, hovered);
        }
        Buttons::Beach => {
            let boards = &rustic::BEACH;
            draw_rustic(pen, (centre, half), icon, boards, hovered);
        }
        Buttons::Deco => {
            // Lacquer in two rings of brass.
            let brass = deco::BRASS;
            pen.circle(centre, half * 0.96, pick((brass.body, INK)), 1.0);
            pen.circle(centre, half * 0.85, deco::LACQUER, 1.0);
            let ground = pick((deco::LACQUER, deco::EMERALD));
            pen.circle(centre, half * 0.78, brass.deep, 1.0);
            pen.circle(centre, half * 0.72, ground, 1.0);
            let paint = deco::solid(pick((brass.light, INK)));
            icon.draw(pen, centre, size, (WEIGHT, paint));
        }
    }
}

/// Draws a button that goes with boards, `half` from its middle to each
/// side.
fn draw_rustic(
    pen: &mut Pen<'_, '_>,
    (centre, half): ((f64, f64), f64),
    icon: Icon,
    boards: &rustic::Boards,
    hovered: bool,
) {
    // Its usual size is just under that of a widget's button.
    let share = half / (gel::BUTTON_SIZE.0 * 0.46);
    let ink = rustic::draw_disc(pen, centre, share, boards, hovered);
    let paint = rustic::solid(ink);
    icon.draw(pen, centre, half * SIGN, (WEIGHT, paint));
}

/// Draws a button of plastic, `half` from its middle to each side.
fn draw_gel(
    pen: &mut Pen<'_, '_>,
    (centre, half): ((f64, f64), f64),
    icon: Icon,
    gel: Gel,
    hovered: bool,
) {
    let tint = gel.tint(icon.tint());
    let body = if hovered {
        mix(INK, tint.body, 0.3)
    } else {
        tint.body
    };
    let (x, y) = centre;
    pen.circle(centre, half * 0.96, tint.deep, 1.0);
    pen.circle(centre, half * 0.88, body, 1.0);
    let light = Paint {
        color: tint.light,
        alpha: 0.8,
    };
    pen.glow((x, y + half * 0.45), (half * 0.7, half * 0.42), light);
    let paint = Paint {
        color: gel.print(),
        alpha: 1.0,
    };
    icon.draw(pen, centre, half * SIGN, (WEIGHT, paint));
    let (up, across, down) = GEL_SHINE;
    let gloss = ellipse((x, y - half * up), (half * across, half * down));
    let color = INK;
    pen.polygon(&gloss, Paint { color, alpha: 0.35 });
}

#[cfg(test)]
mod tests {
    use super::Icon;

    #[test]
    fn icons_stay_in_their_buttons() {
        for icon in [
            Icon::Paste,
            Icon::Search,
            Icon::Browse,
            Icon::Back,
            Icon::Stop,
            Icon::SignIn,
            Icon::Mirror,
            Icon::Down,
            Icon::Up,
            Icon::Quieter,
            Icon::Louder,
        ] {
            let strokes = icon.strokes();
            assert_ne!(strokes.len(), 0, "{icon:?}");
            for (x, y) in strokes.into_iter().flatten() {
                assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "{icon:?}");
            }
        }
    }
}
