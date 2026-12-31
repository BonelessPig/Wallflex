//! The looks of the widgets that are otherwise bare shapes and text: a
//! pane behind them, of glowing glass in the hologram TV's style, or a
//! dark screen in see-through plastic (`gel.rs`).

use super::gel::{self, Gel, Tint};
use super::{INK, Pen, Widget, deco, rustic};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;

/// What a pane is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glass {
    /// Glowing glass.
    Hologram,
    /// A dark screen in see-through plastic, black lacquer or boards.
    Gel(Gel),
}

impl Glass {
    /// Each of them.
    pub const ALL: [Self; 7] = [
        Self::Hologram,
        Self::Gel(Gel::Jelly),
        Self::Gel(Gel::Brat),
        Self::Gel(Gel::Deco),
        Self::Gel(Gel::Pirate),
        Self::Gel(Gel::West),
        Self::Gel(Gel::Beach),
    ];

    /// What the config calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Hologram => "hologram",
            Self::Gel(gel) => gel.names().0,
        }
    }

    /// The one the config calls `style`, if there is one.
    pub fn named(style: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|glass| glass.name() == style)
    }

    /// The colour of what stands out on it.
    pub fn light(self) -> Rgb {
        match self {
            Self::Hologram => EDGE.0,
            Self::Gel(Gel::Jelly) => gel::TANGERINE.body,
            Self::Gel(Gel::Brat) => gel::LIME.body,
            Self::Gel(Gel::Deco) => deco::BRASS.body,
            Self::Gel(Gel::Pirate) => rustic::PIRATE.light,
            Self::Gel(Gel::West) => rustic::WEST.light,
            Self::Gel(Gel::Beach) => rustic::BEACH.light,
        }
    }
}

/// A widget that can be on a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// [`Widget::Cpu`].
    Cpu,
    /// [`Widget::Network`].
    Network,
    /// [`Widget::Gpus`].
    Gpus,
    /// [`Widget::Gpu`].
    Gpu(usize),
    /// [`Widget::Info`].
    Info,
    /// [`Widget::Discord`].
    Discord,
}

impl Content {
    /// What `widget` is on a pane, if it can be on one.
    pub fn of(widget: Widget) -> Option<Self> {
        Some(match widget {
            Widget::Cpu => Self::Cpu,
            Widget::Network => Self::Network,
            Widget::Gpus => Self::Gpus,
            Widget::Gpu(index) => Self::Gpu(index),
            Widget::Info => Self::Info,
            Widget::Discord => Self::Discord,
            _ => return None,
        })
    }

    /// The widget itself, without a pane.
    pub fn widget(self) -> Widget {
        match self {
            Self::Cpu => Widget::Cpu,
            Self::Network => Widget::Network,
            Self::Gpus => Widget::Gpus,
            Self::Gpu(index) => Widget::Gpu(index),
            Self::Info => Widget::Info,
            Self::Discord => Widget::Discord,
        }
    }

    /// The colour of its plastic, where each has its own.
    pub fn tint(self) -> Tint {
        match self {
            Self::Cpu => gel::BONDI,
            Self::Network => gel::LEAF,
            Self::Gpus => gel::GRAPE,
            // Each card in another.
            Self::Gpu(index) if index.is_multiple_of(2) => gel::GRAPE,
            Self::Gpu(_) => gel::BLUE,
            Self::Info => gel::TANGERINE,
            Self::Discord => gel::BERRY,
        }
    }
}

/// How far the widget is in from the pane's edges, the glow included.
pub const PAD: f64 = 20.0;
/// Room for the glow outside the pane's edge.
const HALO: f64 = 5.0;
/// How much of each corner is cut off.
const CUT: f64 = 10.0;
/// The glass at its top and at its bottom.
const GLASS: (Rgb, Rgb) = (
    Rgb {
        r: 0x0C,
        g: 0x3C,
        b: 0x5C,
    },
    Rgb {
        r: 0x20,
        g: 0x18,
        b: 0x50,
    },
);
/// The glass's opacity.
const GLASS_ALPHA: f64 = 0.74;
/// The edge's light, from the left to the right.
const EDGE: (Rgb, Rgb) = (
    Rgb {
        r: 0x5F,
        g: 0xF4,
        b: 0xFF,
    },
    Rgb {
        r: 0xC7,
        g: 0x7D,
        b: 0xFF,
    },
);
/// The edge's lines, the glow first: width and opacity.
const LINES: [(f64, f64); 4] =
    [(9.0, 0.08), (6.0, 0.12), (3.4, 0.2), (1.4, 1.0)];
/// How many pieces the top and bottom edges change colour in.
const PIECES: u8 = 32;
/// The faint lines across the glass: how far apart, and their opacity.
const SCAN: (f64, f64) = (3.0, 0.05);
/// The brackets in the corners: how far in from the edge, how long and
/// how wide.
const BRACKET: (f64, f64, f64) = (6.0, 11.0, 1.4);

/// The size of a pane round something of this size; nothing round
/// nothing.
pub fn size((width, height): (f64, f64)) -> (f64, f64) {
    if width <= 0.0 || height <= 0.0 {
        return (0.0, 0.0);
    }
    (width + PAD * 2.0, height + PAD * 2.0)
}

/// Draws an empty pane of this size; `tint` is its plastic's colour.
pub(super) fn draw(
    pen: &mut Pen<'_, '_>,
    size: (f64, f64),
    glass: Glass,
    tint: Tint,
) {
    match glass {
        Glass::Hologram => draw_hologram(pen, size),
        Glass::Gel(gel) => gel::draw_pane(pen, size, gel, tint),
    }
}

/// Draws an empty pane of glowing glass.
fn draw_hologram(pen: &mut Pen<'_, '_>, (width, height): (f64, f64)) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let pane = Area {
        x0: HALO,
        y0: HALO,
        x1: width - HALO,
        y1: height - HALO,
    };
    draw_glass(pen, pane);
    draw_edge(pen, pane);
    draw_brackets(pen, pane);
    // Text and cut-outs blend with the glass, not what's behind it.
    let (top, bottom) = GLASS;
    let glass = mix(top, bottom, 0.5);
    pen.background = mix(glass, pen.background, GLASS_ALPHA);
}

/// The glass, a row of pixels at a time, with a line across every few.
fn draw_glass(pen: &mut Pen<'_, '_>, pane: Area) {
    let (top, bottom) = GLASS;
    let tall = pane.y1 - pane.y0;
    let step = 1.0 / pen.scale;
    let mut y0 = pane.y0;
    while y0 < pane.y1 {
        let middle = y0 + step / 2.0;
        let from_edge = (middle - pane.y0).min(pane.y1 - middle);
        let into = (CUT - from_edge).max(0.0);
        let row = Area {
            x0: pane.x0 + into,
            y0,
            x1: pane.x1 - into,
            y1: (y0 + step).min(pane.y1),
        };
        let color = mix(bottom, top, (middle - pane.y0) / tall);
        let alpha = GLASS_ALPHA;
        pen.fill(row, Paint { color, alpha });
        y0 += step;
    }
    let (apart, alpha) = SCAN;
    let color = EDGE.0;
    let mut y = pane.y0 + CUT;
    while y < pane.y1 - CUT {
        let y1 = y + 1.0;
        pen.fill(Area { y0: y, y1, ..pane }, Paint { color, alpha });
        y += apart;
    }
}

/// The glowing edge, from cyan on the left to violet on the right.
fn draw_edge(pen: &mut Pen<'_, '_>, pane: Area) {
    let Area { x0, y0, x1, y1 } = pane;
    let left = [
        (x0 + CUT, y0),
        (x0, y0 + CUT),
        (x0, y1 - CUT),
        (x0 + CUT, y1),
    ];
    let right = left.map(|(x, y)| (x0 + x1 - x, y));
    let long = (x1 - x0 - CUT * 2.0) / f64::from(PIECES);
    for (width, alpha) in LINES {
        for (side, color) in [(left, EDGE.0), (right, EDGE.1)] {
            pen.line_width(&side, width, Paint { color, alpha });
        }
        for piece in 0..PIECES {
            let along = f64::from(piece);
            let color = mix(EDGE.1, EDGE.0, along / f64::from(PIECES - 1));
            for y in [y0, y1] {
                let part = Area {
                    x0: x0 + CUT + long * along,
                    y0: y - width / 2.0,
                    x1: x0 + CUT + long * (along + 1.0),
                    y1: y + width / 2.0,
                };
                pen.fill(part, Paint { color, alpha });
            }
        }
    }
}

/// The brackets in the corners.
fn draw_brackets(pen: &mut Pen<'_, '_>, pane: Area) {
    let (inside, long, width) = BRACKET;
    let ink = Paint {
        color: INK,
        alpha: 0.8,
    };
    let left = (pane.x0 + inside, 1.0);
    let right = (pane.x1 - inside, -1.0);
    let top = (pane.y0 + inside, 1.0);
    let bottom = (pane.y1 - inside, -1.0);
    for (x, across) in [left, right] {
        for (y, down) in [top, bottom] {
            let corner = [(x + long * across, y), (x, y), (x, y + long * down)];
            pen.line_width(&corner, width, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Content, Glass, PAD, size};
    use crate::widgets::Widget;

    /// Every widget that can be on a pane.
    const ALL: [Content; 6] = [
        Content::Cpu,
        Content::Network,
        Content::Gpus,
        Content::Gpu(1),
        Content::Info,
        Content::Discord,
    ];

    #[test]
    fn panes_hold_plain_widgets() {
        for content in ALL {
            assert_eq!(Content::of(content.widget()), Some(content));
        }
        assert_eq!(Content::of(Widget::Panel(0)), None);
        let pane = Widget::Pane(Content::Cpu, Glass::Hologram);
        assert_eq!(Content::of(pane), None);
    }

    #[test]
    fn nothing_has_no_pane() {
        assert_eq!(size((0.0, 0.0)), (0.0, 0.0));
        assert_eq!(size((10.0, 20.0)), (10.0 + PAD * 2.0, 20.0 + PAD * 2.0));
    }
}
