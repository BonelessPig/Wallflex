//! The telephones, all pictures: they rattle as they ring.

use super::{Area, Art, area};

/// How one looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// An old one with a dial.
    Rotary,
    /// A see-through one with candy keys.
    Clear,
    /// A lime flip phone.
    Flip,
    /// An ivory one with a dial, from the 1930s.
    Ivory,
}

/// Room to rattle on each side.
const ROOM: f64 = 4.0;
/// Where the ones for a desk go.
const DESK: Area = area(ROOM, 0.0, 236.0 + ROOM, 158.0);
/// Where the flip phone goes.
const FLIP: Area = area(ROOM, 0.0, 110.0 + ROOM, 198.0);

/// Its picture.
pub fn art(look: Look) -> Art {
    let (png, area): (&[u8], _) = match look {
        Look::Rotary => {
            (include_bytes!("../../../assets/props/phone.png"), DESK)
        }
        Look::Clear => (
            include_bytes!("../../../assets/props/clear-phone.png"),
            DESK,
        ),
        Look::Ivory => {
            (include_bytes!("../../../assets/props/deco-phone.png"), DESK)
        }
        Look::Flip => {
            (include_bytes!("../../../assets/props/flip-phone.png"), FLIP)
        }
    };
    Art { png, area }
}

/// The widget's size.
pub fn size(look: Look) -> (f64, f64) {
    let area = art(look).area;
    (area.x1 + ROOM, area.y1)
}
