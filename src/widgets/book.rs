//! What the widgets that open something (the guides, the settings) share:
//! they're a line icon, a leather book lying on its side to put on a
//! wallpaper's desk or shelf, the icon in light above a projector, or on
//! a button of see-through plastic.

use super::gel::{self, Gel};
use super::{Action, Align, INK, Pen, projector};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;

/// The width and height of a widget that's an icon.
pub const ICON: f64 = 44.0;
/// The icons' line width.
pub const LINE: f64 = 1.5;
/// An icon's opacity at rest.
const REST: f64 = 0.8;
/// The hover backdrop's opacity.
const HOVER_BACK: f64 = 0.1;
/// The hover backdrop's corner radius.
const HOVER_CORNER: f64 = 8.0;

/// How a widget that opens something looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// An icon in thin lines.
    #[default]
    Icon,
    /// A leather book lying on its side, its spine to the front.
    Book,
    /// The icon in light, above a small projector.
    Hologram,
    /// The icon on a button that goes with the look.
    Gel(Gel),
}

impl Look {
    /// Each of them.
    pub const ALL: [Self; 9] = [
        Self::Icon,
        Self::Book,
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
            None | Some(crate::skin::NONE) => Some(Self::Icon),
            Some("book") => Some(Self::Book),
            Some("hologram") => Some(Self::Hologram),
            Some(style) => Gel::named(style).map(Self::Gel),
        }
    }
}

/// The lying book's width and height, its shadow included.
const BOOK: (f64, f64) = (172.0, 46.0);
/// The spine: left, top, right and bottom.
const BODY: Area = Area {
    x0: 4.0,
    y0: 2.0,
    x1: 168.0,
    y1: 40.0,
};
/// Radius of the spine's corners.
const BODY_CORNER: f64 = 5.0;
/// A book's title, and its leather where the light falls and in the shade.
pub type Cover = (&'static str, Rgb, Rgb);
/// How far down the spine the light falls, as a share of its height.
const LIT: f64 = 0.22;
/// The gilding.
const GOLD: Rgb = Rgb {
    r: 0xE2,
    g: 0xBC,
    b: 0x68,
};
/// The title's dark ground.
const LABEL: Rgb = Rgb {
    r: 0x1E,
    g: 0x12,
    b: 0x0E,
};
/// The title's ground: left and right.
const LABEL_SPAN: (f64, f64) = (41.0, 131.0);
/// How far the title's ground is in from the spine's top and bottom.
const LABEL_IN: f64 = 6.0;
/// The gilded lines across the spine: where each starts.
const BANDS: [f64; 6] = [14.0, 18.0, 32.0, 138.5, 152.5, 156.5];
/// A gilded line's width.
const BAND: f64 = 1.5;
/// The gilding's opacity, and when pointed at.
const GILT: (f64, f64) = (0.8, 1.0);
/// The title's size and where its letters stand.
const TITLE: (f64, f64) = (17.0, 27.0);
/// How much lighter the leather is when pointed at.
const GLOW: f64 = 0.16;
/// The shadow under the book: rows, each one's height and the darkest
/// one's opacity.
const SHADOW: ([f64; 5], f64, f64) = ([1.0, 0.8, 0.6, 0.4, 0.2], 1.0, 0.45);

/// A widget's size in design units.
pub fn size(look: Look) -> (f64, f64) {
    match look {
        Look::Icon => (ICON, ICON),
        Look::Book => BOOK,
        Look::Hologram => projector::SIZE,
        Look::Gel(_) => gel::BUTTON_SIZE,
    }
}

/// Starts an icon: draws its backdrop when `hovered`, makes all of it
/// clickable, and returns the opacity to draw it at.
pub fn start_icon(pen: &mut Pen<'_, '_>, hovered: bool, action: Action) -> f64 {
    let whole = Area {
        x0: 0.0,
        y0: 0.0,
        x1: ICON,
        y1: ICON,
    };
    pen.hit(whole, action);
    if hovered {
        let middle = ICON / 2.0;
        pen.rounded((middle, middle), middle, HOVER_CORNER, INK, HOVER_BACK);
        1.0
    } else {
        REST
    }
}

/// Draws a lying book, brighter when `hovered`; a click on it is `action`.
pub fn draw(
    pen: &mut Pen<'_, '_>,
    (title, lit, shade): Cover,
    hovered: bool,
    action: Action,
) {
    let (rows, tall, dark) = SHADOW;
    let mut y = BODY.y1;
    for strength in rows {
        // Each row is a little narrower than the one above.
        let inset = BODY_CORNER * (1.0 - strength);
        let row = Area {
            x0: BODY.x0 + inset,
            y0: y,
            x1: BODY.x1 - inset,
            y1: y + tall,
        };
        let alpha = dark * strength;
        let color = Rgb::BLACK;
        pen.fill(row, Paint { color, alpha });
        y += tall;
    }
    let glow = if hovered { GLOW } else { 0.0 };
    pen.shaded_box(BODY, BODY_CORNER, |down| {
        mix(INK, leather((lit, shade), down), glow)
    });
    let gilt = Paint {
        color: GOLD,
        alpha: if hovered { GILT.1 } else { GILT.0 },
    };
    for x0 in BANDS {
        let x1 = x0 + BAND;
        pen.fill(Area { x0, x1, ..BODY }, gilt);
    }
    let ground = Area {
        x0: LABEL_SPAN.0,
        y0: BODY.y0 + LABEL_IN,
        x1: LABEL_SPAN.1,
        y1: BODY.y1 - LABEL_IN,
    };
    pen.fill(ground, gilt);
    let inner = Area {
        x0: ground.x0 + 1.0,
        y0: ground.y0 + 1.0,
        x1: ground.x1 - 1.0,
        y1: ground.y1 - 1.0,
    };
    let color = LABEL;
    pen.fill(inner, Paint { color, alpha: 1.0 });
    let (size, foot) = TITLE;
    let middle = f64::midpoint(LABEL_SPAN.0, LABEL_SPAN.1);
    let at = (middle, foot);
    pen.text_in(GOLD, at, size, gilt.alpha, Align::Center, title);
    // Not the shadow, so books can be stacked.
    pen.hit(BODY, action);
}

/// The leather's colour `down` the spine, from 0 to 1: lightest a little
/// way down, as on something round.
fn leather((lit, shade): (Rgb, Rgb), down: f64) -> Rgb {
    let away = if down < LIT {
        (LIT - down) / LIT * 0.6
    } else {
        (down - LIT) / (1.0 - LIT)
    };
    mix(shade, lit, away)
}

#[cfg(test)]
mod tests {
    use super::{BODY, BOOK, ICON, Look};
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::widgets::gel::{self, Gel};
    use crate::widgets::projector;
    use crate::widgets::{Action, Dashboard, Hit, Widget};

    /// Pixels per unit for the tests.
    const SCALE: f64 = 2.0;
    /// The canvas side, in pixels: room for either look.
    const SIDE: usize = 344;

    /// Each widget that opens something, and what a click on it is.
    fn all() -> [(Widget, Action); 12] {
        [
            (Widget::Guides(Look::Icon), Action::OpenGuides),
            (Widget::Guides(Look::Book), Action::OpenGuides),
            (Widget::Settings(Look::Icon), Action::OpenSettings),
            (Widget::Settings(Look::Book), Action::OpenSettings),
            (Widget::Guides(Look::Hologram), Action::OpenGuides),
            (Widget::Settings(Look::Hologram), Action::OpenSettings),
            (Widget::Guides(Look::Gel(Gel::Jelly)), Action::OpenGuides),
            (Widget::Settings(Look::Gel(Gel::Brat)), Action::OpenSettings),
            (Widget::Guides(Look::Gel(Gel::Deco)), Action::OpenGuides),
            (
                Widget::Settings(Look::Gel(Gel::Pirate)),
                Action::OpenSettings,
            ),
            (Widget::Settings(Look::Gel(Gel::West)), Action::OpenSettings),
            (
                Widget::Settings(Look::Gel(Gel::Beach)),
                Action::OpenSettings,
            ),
        ]
    }

    /// Draws a widget, returning its pixels and clickable areas.
    fn render(dashboard: &Dashboard, widget: Widget) -> (Vec<u32>, Vec<Hit>) {
        let mut pixels = vec![0_u32; SIDE * SIDE];
        let mut canvas = Canvas::new(SIDE, SIDE, &mut pixels).unwrap();
        canvas.fill(Rgb::BLACK);
        let hits = dashboard.draw(widget, &mut canvas, SCALE, Rgb::BLACK).hits;
        (pixels, hits)
    }

    #[test]
    fn each_is_one_clickable_area() {
        let dashboard = Dashboard::default();
        for (widget, action) in all() {
            let (size, right) = match widget {
                Widget::Guides(Look::Book) | Widget::Settings(Look::Book) => {
                    (BOOK, BODY.x1)
                }
                Widget::Guides(Look::Hologram)
                | Widget::Settings(Look::Hologram) => {
                    (projector::SIZE, projector::SIZE.0)
                }
                Widget::Guides(Look::Gel(_))
                | Widget::Settings(Look::Gel(_)) => {
                    (gel::BUTTON_SIZE, gel::BUTTON_SIZE.0)
                }
                _ => ((ICON, ICON), ICON),
            };
            assert_eq!(dashboard.size(widget), size);
            let (pixels, hits) = render(&dashboard, widget);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].action, action);
            assert!((hits[0].area.x1 - right * SCALE).abs() < f64::EPSILON);
            assert!(pixels.iter().any(|&p| p != pixels[0]), "nothing drawn");
        }
    }

    #[test]
    fn only_the_one_pointed_at_brightens() {
        for (widget, action) in all() {
            let mut dashboard = Dashboard::default();
            let rest = render(&dashboard, widget).0;
            for (_, pointed) in all() {
                dashboard.set_hover(Some(pointed.clone()));
                let now = render(&dashboard, widget).0;
                assert_eq!(now != rest, pointed == action);
                assert!(!dashboard.set_hover(Some(pointed)), "no change");
            }
            assert!(dashboard.set_hover(None));
        }
    }
}
