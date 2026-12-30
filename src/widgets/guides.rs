//! The guides widget: an open book drawn in thin ink lines, or a leather
//! one lying on its side, to stand on a wallpaper's desk or shelf. A click
//! on it opens the guides reader (`wallflex-reader.exe`); the app does
//! that, this only draws the book and marks it clickable. It brightens
//! while the pointer is over it, the icon on a faint rounded backdrop.

use super::{Action, Align, INK, Pen, QUIET};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;

/// The widget's width and height.
const SIZE: f64 = 44.0;
/// The middle of the widget, where the spine is.
const MIDDLE: f64 = SIZE / 2.0;
/// Width of the book's lines.
const LINE: f64 = 1.5;
/// The book's opacity at rest.
const REST: f64 = 0.8;
/// The hover backdrop's opacity.
const HOVER_BACK: f64 = 0.1;
/// The hover backdrop's corner radius.
const HOVER_CORNER: f64 = 8.0;
/// The spine's top and bottom.
const SPINE: (f64, f64) = (13.0, 35.0);
/// The left page's outline, from the spine's top round to its bottom.
/// The right page is its mirror image.
const LEFT_PAGE: [(f64, f64); 8] = [
    (MIDDLE, SPINE.0),
    (17.0, 10.5),
    (11.0, 10.0),
    (6.0, 11.0),
    (6.0, 33.0),
    (11.0, 32.0),
    (17.0, 32.5),
    (MIDDLE, SPINE.1),
];
/// Heights of the lines of "text" on each page.
const TEXT_ROWS: [f64; 3] = [17.0, 22.0, 27.0];
/// Where the left page's text lines start and end.
const TEXT_SPAN: (f64, f64) = (10.0, 18.0);

/// How the widget looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// An open book in thin lines.
    #[default]
    Icon,
    /// A leather book lying on its side, its spine to the front.
    Book,
}

impl Look {
    /// The one the config calls `style`, if there is one.
    pub fn named(style: Option<&str>) -> Option<Self> {
        match style {
            None | Some(crate::skin::NONE) => Some(Self::Icon),
            Some("book") => Some(Self::Book),
            Some(_) => None,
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
/// The leather where the light falls, and in the shade.
const LEATHER: (Rgb, Rgb) = (
    Rgb {
        r: 0xA8,
        g: 0x3A,
        b: 0x2C,
    },
    Rgb {
        r: 0x3A,
        g: 0x0E,
        b: 0x0C,
    },
);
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
const LABEL_SPAN: (f64, f64) = (46.0, 126.0);
/// How far the title's ground is in from the spine's top and bottom.
const LABEL_IN: f64 = 6.0;
/// The gilded lines across the spine: where each starts.
const BANDS: [f64; 6] = [16.0, 20.0, 36.0, 134.0, 150.0, 154.0];
/// A gilded line's width.
const BAND: f64 = 1.5;
/// The gilding's opacity, and when pointed at.
const GILT: (f64, f64) = (0.8, 1.0);
/// The title, its size and where its letters stand.
const TITLE: (&str, f64, f64) = ("GUIDES", 17.0, 27.0);
/// How much lighter the leather is when pointed at.
const GLOW: f64 = 0.16;
/// The shadow under the book: rows, each one's height and the darkest
/// one's opacity.
const SHADOW: ([f64; 5], f64, f64) = ([1.0, 0.8, 0.6, 0.4, 0.2], 1.0, 0.45);

/// The widget's size in design units.
pub fn size(look: Look) -> (f64, f64) {
    match look {
        Look::Icon => (SIZE, SIZE),
        Look::Book => BOOK,
    }
}

/// Draws the book, brighter when `hovered`, and makes all of it
/// clickable.
pub fn draw(pen: &mut Pen<'_, '_>, look: Look, hovered: bool) {
    match look {
        Look::Icon => draw_icon(pen, hovered),
        Look::Book => draw_book(pen, hovered),
    }
    let (x1, y1) = size(look);
    let whole = Area {
        x0: 0.0,
        y0: 0.0,
        x1,
        y1,
    };
    pen.hit(whole, Action::OpenGuides);
}

/// Draws the lying book.
fn draw_book(pen: &mut Pen<'_, '_>, hovered: bool) {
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
    pen.shaded_box(BODY, BODY_CORNER, |down| mix(INK, leather(down), glow));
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
    let (title, size, foot) = TITLE;
    let middle = f64::midpoint(LABEL_SPAN.0, LABEL_SPAN.1);
    let at = (middle, foot);
    pen.text_in(GOLD, at, size, gilt.alpha, Align::Center, title);
}

/// The leather's colour `down` the spine, from 0 to 1: lightest a little
/// way down, as on something round.
fn leather(down: f64) -> Rgb {
    let away = if down < LIT {
        (LIT - down) / LIT * 0.6
    } else {
        (down - LIT) / (1.0 - LIT)
    };
    mix(LEATHER.1, LEATHER.0, away)
}

/// Draws the icon.
fn draw_icon(pen: &mut Pen<'_, '_>, hovered: bool) {
    let alpha = if hovered {
        pen.rounded((MIDDLE, MIDDLE), MIDDLE, HOVER_CORNER, INK, HOVER_BACK);
        1.0
    } else {
        REST
    };
    let ink = Paint { color: INK, alpha };
    pen.line_width(&LEFT_PAGE, LINE, ink);
    pen.line_width(&LEFT_PAGE.map(mirror), LINE, ink);
    pen.line_width(&[(MIDDLE, SPINE.0), (MIDDLE, SPINE.1)], LINE, ink);
    let text = Paint {
        color: INK,
        alpha: alpha * QUIET,
    };
    let (start, end) = TEXT_SPAN;
    for y in TEXT_ROWS {
        pen.line_width(&[(start, y), (end, y)], LINE, text);
        pen.line_width(&[mirror((start, y)), mirror((end, y))], LINE, text);
    }
}

/// A point mirrored across the spine.
fn mirror((x, y): (f64, f64)) -> (f64, f64) {
    (SIZE - x, y)
}

#[cfg(test)]
mod tests {
    use super::{BOOK, Look, SIZE, mirror};
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::widgets::{Action, Dashboard, Widget};

    /// Pixels per unit for the tests.
    const SCALE: f64 = 2.0;
    /// The canvas side, in pixels: room for either look.
    const SIDE: usize = 344;
    /// The canvas's pixel count.
    const PIXELS: usize = SIDE * SIDE;

    /// Draws the widget, returning its pixels and clickable areas.
    fn render(
        dashboard: &Dashboard,
        look: Look,
    ) -> (Vec<u32>, Vec<crate::widgets::Hit>) {
        let mut pixels = vec![0_u32; PIXELS];
        let hits = {
            let mut canvas = Canvas::new(SIDE, SIDE, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            dashboard
                .draw(Widget::Guides(look), &mut canvas, SCALE, Rgb::BLACK)
                .hits
        };
        (pixels, hits)
    }

    #[test]
    fn is_one_clickable_area() {
        let dashboard = Dashboard::default();
        for (look, size) in [(Look::Icon, (SIZE, SIZE)), (Look::Book, BOOK)] {
            assert_eq!(dashboard.size(Widget::Guides(look)), size);
            let (pixels, hits) = render(&dashboard, look);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].action, Action::OpenGuides);
            assert!((hits[0].area.x1 - size.0 * SCALE).abs() < f64::EPSILON);
            assert!(pixels.iter().any(|&p| p != pixels[0]), "nothing drawn");
        }
    }

    #[test]
    fn brightens_on_hover() {
        for look in [Look::Icon, Look::Book] {
            let mut dashboard = Dashboard::default();
            let (rest, _) = render(&dashboard, look);
            assert!(dashboard.set_hover(Some(Action::OpenGuides)));
            assert!(!dashboard.set_hover(Some(Action::OpenGuides)));
            let (hovered, _) = render(&dashboard, look);
            assert_ne!(rest, hovered);
            assert!(dashboard.set_hover(None));
        }
    }

    #[test]
    fn mirrors_across_the_spine() {
        assert_eq!(mirror((6.0, 11.0)), (SIZE - 6.0, 11.0));
    }
}
