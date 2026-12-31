//! Recolours a look's pictures for a style that starts from it: each
//! pixel near one of the look's colours moves the way that colour does,
//! shading and all. What isn't near any (a record, a skull) stays.

use crate::canvas::mix;
use crate::color::Rgb;
use crate::image::Image;

/// Bits of each channel that tell colours apart when working out where
/// they go. What's in between moves like its neighbours.
const CHANNEL_BITS: u32 = 5;
/// How far from a colour it still pulls on others: at this distance, about
/// a third as much.
const REACH: f64 = 70.0;
/// Closer than this counts as being the colour.
const CLOSE: f64 = 6.0;
/// Colours that stay as they are, and so do those near them: black, bone
/// and white.
const FIXED: [Rgb; 3] = [
    Rgb::BLACK,
    Rgb {
        r: 0xEF,
        g: 0xE3,
        b: 0xC4,
    },
    Rgb {
        r: 0xFF,
        g: 0xFF,
        b: 0xFF,
    },
];

/// A colour from its shade to where it's lit.
pub type Ramp = [Rgb; 3];

/// Takes the colours of one look to those of another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dye {
    /// Each colour, and what it becomes.
    ramps: Vec<(Ramp, Ramp)>,
}

/// How far to move each channel.
type Shift = [f64; 3];

/// A colour's channels.
fn channels(color: Rgb) -> Shift {
    [color.r, color.g, color.b].map(f64::from)
}

/// `a` minus `b`, channel by channel.
fn minus(a: Shift, b: Shift) -> Shift {
    let ([ar, ag, ab], [br, bg, bb]) = (a, b);
    [ar - br, ag - bg, ab - bb]
}

/// The two multiplied and added up.
fn dot(a: Shift, b: Shift) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Where between `from` and `to` the closest colour to `color` is, from 0
/// to 1, and how far off that is.
fn nearest(color: Shift, from: Rgb, to: Rgb) -> (f64, f64) {
    let start = channels(from);
    let along = minus(channels(to), start);
    let off = minus(color, start);
    let long = dot(along, along);
    let share = if long > 0.0 {
        (dot(off, along) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let left = minus(off, along.map(|c| c * share));
    (share, dot(left, left).sqrt())
}

impl Dye {
    /// One that takes each of these colours to the one beside it; `None`
    /// if they're all the same.
    pub fn new(ramps: Vec<(Ramp, Ramp)>) -> Option<Self> {
        let changes = ramps.iter().any(|(from, to)| from != to);
        changes.then_some(Self { ramps })
    }

    /// How far `color` moves.
    fn shift(&self, color: Rgb) -> Shift {
        let at = channels(color);
        let mut total = 0.0;
        let mut sum = [0.0; 3];
        let mut add = |off: f64, by: Shift| {
            let weight = 1.0 / (off * off + CLOSE * CLOSE).powi(2);
            total += weight;
            let fades = weight * (-(off / REACH).powi(2)).exp();
            for (sum, by) in sum.iter_mut().zip(by) {
                *sum += by * fades;
            }
        };
        for fixed in FIXED {
            add(nearest(at, fixed, fixed).1, [0.0; 3]);
        }
        for ([deep, body, light], [new_deep, new_body, new_light]) in
            &self.ramps
        {
            let halves = [
                ((*deep, *body), (*new_deep, *new_body)),
                ((*body, *light), (*new_body, *new_light)),
            ];
            let near = halves.map(|((from, to), new)| {
                (nearest(at, from, to), (from, to), new)
            });
            let closest =
                near.into_iter().min_by(|a, b| a.0.1.total_cmp(&b.0.1));
            if let Some(((share, off), (from, to), (new, new_to))) = closest {
                let was = channels(mix(to, from, share));
                let is = channels(mix(new_to, new, share));
                add(off, minus(is, was));
            }
        }
        sum.map(|sum| sum / total)
    }

    /// What `color` becomes.
    pub fn color(&self, color: Rgb) -> Rgb {
        moved(color, self.shift(color))
    }

    /// Recolours `image`.
    pub fn apply(&self, image: &mut Image) {
        let drop = 8_u32.saturating_sub(CHANNEL_BITS);
        let count = 1_usize << CHANNEL_BITS.saturating_mul(3);
        let mut known: Vec<Option<Shift>> = vec![None; count];
        for pixel in &mut image.pixels {
            let [b, g, r, alpha] = pixel.to_le_bytes();
            if alpha == 0 {
                continue;
            }
            // They're premultiplied.
            let plain = |c: u8| {
                let whole = u32::from(c).saturating_mul(255);
                let whole = whole.checked_div(alpha.into()).unwrap_or(0);
                u8::try_from(whole).unwrap_or(u8::MAX)
            };
            let color = Rgb {
                r: plain(r),
                g: plain(g),
                b: plain(b),
            };
            let index = [color.r, color.g, color.b]
                .into_iter()
                .fold(0_usize, |index, c| {
                    (index << CHANNEL_BITS) | usize::from(c >> drop)
                });
            let Some(slot) = known.get_mut(index) else {
                continue;
            };
            let shift = *slot.get_or_insert_with(|| self.shift(color));
            let new = moved(color, shift);
            let share = f64::from(alpha) / 255.0;
            let new = mix(new, Rgb::BLACK, share);
            *pixel = u32::from_le_bytes([new.b, new.g, new.r, alpha]);
        }
    }
}

/// `color` with its channels moved by `shift`.
fn moved(color: Rgb, shift: Shift) -> Rgb {
    let up = |c: f64| c.max(0.0);
    let down = |c: f64| (-c).max(0.0);
    let channel = |c: u8, by: f64| {
        // Up towards white or down towards black, by that much.
        let from = f64::from(c);
        let more = up(by).min(255.0 - from);
        let less = down(by).min(from);
        crate::canvas::unit_to_u8((from + more - less) / 255.0)
    };
    let [r, g, b] = shift;
    Rgb {
        r: channel(color.r, r),
        g: channel(color.g, g),
        b: channel(color.b, b),
    }
}

#[cfg(test)]
mod tests {
    use super::Dye;
    use crate::color::{Rgb, rgb};
    use crate::image::Image;

    const BROWN: [Rgb; 3] =
        [rgb(40, 24, 10), rgb(100, 64, 31), rgb(150, 104, 61)];
    const BLUE: [Rgb; 3] =
        [rgb(10, 24, 60), rgb(31, 64, 140), rgb(90, 130, 210)];

    fn dye() -> Dye {
        Dye::new(vec![(BROWN, BLUE)]).unwrap()
    }

    /// Whether every channel is about the same.
    fn close(a: Rgb, b: Rgb) -> bool {
        a.r.abs_diff(b.r) < 14
            && a.g.abs_diff(b.g) < 14
            && a.b.abs_diff(b.b) < 14
    }

    #[test]
    fn colours_go_where_their_look_does() {
        for (from, to) in BROWN.into_iter().zip(BLUE) {
            let new = dye().color(from);
            assert!(close(new, to), "{from:?} became {new:?}, not {to:?}");
        }
        for stays in [Rgb::BLACK, rgb(255, 255, 255), rgb(0, 255, 0)] {
            assert!(close(dye().color(stays), stays));
        }
        assert_eq!(Dye::new(vec![(BROWN, BROWN)]), None);
    }

    #[test]
    fn pictures_keep_their_edges() {
        let body = u32::from_le_bytes([31, 64, 100, 255]);
        // The same at half the opacity, premultiplied.
        let half = u32::from_le_bytes([16, 32, 50, 128]);
        let mut image = Image {
            width: 3,
            height: 1,
            pixels: vec![body, half, 0],
        };
        dye().apply(&mut image);
        let [b, g, r, alpha] = image.pixels[0].to_le_bytes();
        assert!(close(rgb(r, g, b), BLUE[1]) && alpha == 255);
        let [b, _, r, alpha] = image.pixels[1].to_le_bytes();
        assert!(b.abs_diff(70) < 9 && r < 30 && alpha == 128);
        assert_eq!(image.pixels[2], 0);
    }
}
