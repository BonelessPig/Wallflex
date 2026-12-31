//! The guides widget: an open book drawn in thin ink lines, a leather one
//! lying on its side, to stand on a wallpaper's desk or shelf, one of
//! light above a projector, or one on a plastic button. A click on it opens the guides reader
//! (`wallflex-reader.exe`); the app does that, this only draws the book
//! and marks it clickable. It brightens while the pointer is over it, the
//! icon on a faint rounded backdrop.

use super::book::{self, Cover, ICON as SIZE, LINE, Look};
use super::{Action, INK, Pen, QUIET, gel, projector};
use crate::canvas::Paint;
use crate::color::Rgb;

/// The middle of the widget, where the spine is.
const MIDDLE: f64 = SIZE / 2.0;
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

/// The leather book.
const COVER: Cover = (
    "GUIDES",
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

/// Draws the book, brighter when `hovered`, and makes it clickable.
pub fn draw(pen: &mut Pen<'_, '_>, look: Look, hovered: bool) {
    match look {
        Look::Icon => {
            let alpha = book::start_icon(pen, hovered, Action::OpenGuides);
            draw_icon(pen, LINE, Paint { color: INK, alpha });
        }
        Look::Hologram => {
            projector::draw(pen, hovered, Action::OpenGuides, draw_icon);
        }
        Look::Gel(gel) => {
            let plastic = (gel, gel::TANGERINE);
            let action = Action::OpenGuides;
            gel::draw_button(pen, plastic, hovered, action, draw_icon);
        }
        Look::Book => book::draw(pen, COVER, hovered, Action::OpenGuides),
    }
}

/// Draws the icon in lines this wide.
fn draw_icon(pen: &mut Pen<'_, '_>, width: f64, ink: Paint) {
    pen.line_width(&LEFT_PAGE, width, ink);
    pen.line_width(&LEFT_PAGE.map(mirror), width, ink);
    pen.line_width(&[(MIDDLE, SPINE.0), (MIDDLE, SPINE.1)], width, ink);
    let text = Paint {
        alpha: ink.alpha * QUIET,
        ..ink
    };
    let (start, end) = TEXT_SPAN;
    for y in TEXT_ROWS {
        pen.line_width(&[(start, y), (end, y)], width, text);
        pen.line_width(&[mirror((start, y)), mirror((end, y))], width, text);
    }
}

/// A point mirrored across the spine.
fn mirror((x, y): (f64, f64)) -> (f64, f64) {
    (SIZE - x, y)
}

#[cfg(test)]
mod tests {
    use super::{SIZE, mirror};

    #[test]
    fn mirrors_across_the_spine() {
        assert_eq!(mirror((6.0, 11.0)), (SIZE - 6.0, 11.0));
    }
}
