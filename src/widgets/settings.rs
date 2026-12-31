//! The settings widget: a gear drawn in thin ink lines, or a green
//! leather book that stacks with the guides one, or a gear of light above
//! a projector. A click opens the settings, in the guides reader's window if
//! it's installed, which the app does.

use super::book::{self, Cover, ICON, LINE, Look};
use super::{Action, INK, Pen, gel, projector};
use crate::canvas::Paint;
use crate::color::Rgb;

/// The leather book.
const COVER: Cover = (
    "SETTINGS",
    Rgb {
        r: 0x3E,
        g: 0x7A,
        b: 0x5A,
    },
    Rgb {
        r: 0x0C,
        g: 0x26,
        b: 0x1B,
    },
);
/// How many teeth the gear has.
const TEETH: u8 = 8;
/// How far the gear reaches between its teeth and at them.
const GEAR: (f64, f64) = (11.5, 15.5);
/// Where a tooth's four corners are, as shares of the way from one tooth
/// to the next, and whether each is at its tip.
const TOOTH: [(f64, bool); 4] =
    [(0.2, false), (0.3, true), (0.7, true), (0.8, false)];
/// The hole's radius.
const HOLE: f64 = 5.0;

/// Draws the gear or book, brighter when `hovered`, and makes it
/// clickable.
pub fn draw(pen: &mut Pen<'_, '_>, look: Look, hovered: bool) {
    match look {
        Look::Icon => {
            let alpha = book::start_icon(pen, hovered, Action::OpenSettings);
            draw_icon(pen, LINE, Paint { color: INK, alpha });
        }
        Look::Hologram => {
            projector::draw(pen, hovered, Action::OpenSettings, draw_icon);
        }
        Look::Gel(gel) => {
            let plastic = (gel, gel::GRAPE);
            let action = Action::OpenSettings;
            gel::draw_button(pen, plastic, hovered, action, draw_icon);
        }
        Look::Book => book::draw(pen, COVER, hovered, Action::OpenSettings),
    }
}

/// Draws the gear in lines this wide.
fn draw_icon(pen: &mut Pen<'_, '_>, width: f64, ink: Paint) {
    pen.line_width(&gear(), width, ink);
    let middle = (ICON / 2.0, ICON / 2.0);
    pen.ring(middle, HOLE, width, ink.color, ink.alpha);
}

/// The gear's outline, back to where it starts.
fn gear() -> Vec<(f64, f64)> {
    let corners = (0..TEETH).flat_map(|tooth| {
        TOOTH.map(|(along, is_tip)| {
            let turn = (f64::from(tooth) + along - 0.5) / f64::from(TEETH);
            let reach = if is_tip { GEAR.1 } else { GEAR.0 };
            let (across, up) = (turn * std::f64::consts::TAU).sin_cos();
            (ICON / 2.0 + across * reach, ICON / 2.0 - up * reach)
        })
    });
    let mut outline: Vec<_> = corners.collect();
    outline.extend(outline.first().copied());
    outline
}

#[cfg(test)]
mod tests {
    use super::gear;

    #[test]
    fn the_gear_is_closed() {
        let outline = gear();
        assert_eq!(outline.len(), 33);
        assert_eq!(outline.first(), outline.last());
    }
}
