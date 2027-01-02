//! Bars that move with the sound, on a TV or a record or tape player:
//! plain, or stacks of little lamps.

use super::{Pen, visualizer};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::skin::Meter;

/// A bar's width as a share of the distance from one to the next.
const BAR_SHARE: f64 = 0.6;
/// The lowest a bar gets, as a share of the tallest.
const BAR_LOW: f64 = 0.06;
/// A one-coloured bar's opacity at its lowest and tallest.
const BAR_ALPHA: (f64, f64) = (0.4, 1.0);
/// A lamp's height as a share of the distance from one to the next.
const LAMP_SHARE: f64 = 0.7;
/// Opacity of a lamp that's off.
const LAMP_OFF: f64 = 0.16;

/// Draws bars as tall as the sound is loud in `area`, low sounds on the
/// left, in the look's style: in one colour or shaded like the
/// visualizer's, and plain or stacks of lamps.
pub fn draw_bars(
    pen: &mut Pen<'_, '_>,
    area: Area,
    meter: Meter,
    levels: &[f64],
) {
    let count = f64::from(meter.bars);
    let pitch = (area.x1 - area.x0) / (count - 1.0 + BAR_SHARE);
    let tall = area.y1 - area.y0;
    // Several bands share a bar; it follows the loudest.
    let band = |bar: u8| {
        let bands = usize::from(bar).saturating_mul(levels.len());
        bands.checked_div(usize::from(meter.bars)).unwrap_or(0)
    };
    for bar in 0..meter.bars {
        let bands = levels.get(band(bar)..band(bar.saturating_add(1)));
        let bands = bands.unwrap_or_default().iter().copied();
        let level = bands.fold(0.0, f64::max);
        let x0 = area.x0 + f64::from(bar) * pitch;
        let whole = Area {
            x0,
            x1: x0 + pitch * BAR_SHARE,
            ..area
        };
        if let Some(lamps) = meter.lamps {
            draw_lamps(pen, whole, (lamps, meter.color), level);
            continue;
        }
        let level = level.max(BAR_LOW);
        let bar = Area {
            y0: area.y1 - tall * level,
            ..whole
        };
        if let Some(color) = meter.color {
            let (low, high) = BAR_ALPHA;
            let alpha = low + (high - low) * level;
            pen.fill(bar, Paint { color, alpha });
        } else {
            pen.fill_shaded(bar, |y| visualizer::shade((area.y1 - y) / tall));
        }
    }
}

/// Draws one bar as a stack of `lamps`, like an old level meter's: lit
/// from the bottom up to `level`, the rest faint.
fn draw_lamps(
    pen: &mut Pen<'_, '_>,
    bar: Area,
    (lamps, color): (u8, Option<Rgb>),
    level: f64,
) {
    let count = f64::from(lamps);
    let pitch = (bar.y1 - bar.y0) / (count - 1.0 + LAMP_SHARE);
    for lamp in (0..lamps).map(f64::from) {
        let y1 = bar.y1 - lamp * pitch;
        let area = Area {
            y0: y1 - pitch * LAMP_SHARE,
            y1,
            ..bar
        };
        // A lamp comes on once the sound is halfway up it.
        let lit = level * count > lamp + 0.5;
        let alpha = if lit { 1.0 } else { LAMP_OFF };
        let shade = || visualizer::shade(lamp / (count - 1.0));
        let color = color.unwrap_or_else(shade);
        pen.fill(area, Paint { color, alpha });
    }
}

#[cfg(test)]
mod tests {
    use crate::canvas::{Area, Canvas};
    use crate::color::Rgb;
    use crate::widgets::Pen;

    #[test]
    fn lamps_light_from_the_bottom() {
        let mut pixels = vec![0_u32; 10 * 90];
        let mut lit = |level: f64| {
            let mut canvas = Canvas::new(10, 90, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            let area = Area {
                x0: 0.0,
                y0: 0.0,
                x1: 10.0,
                y1: 90.0,
            };
            let mut pen = Pen {
                canvas: &mut canvas,
                scale: 1.0,
                background: Rgb::BLACK,
                origin: (0.0, 0.0),
                colors: crate::widgets::Colors::default(),
                dye: None,
                labels: Vec::new(),
                hits: Vec::new(),
            };
            super::draw_lamps(
                &mut pen,
                area,
                (3, Some(crate::widgets::INK)),
                level,
            );
            // The middles of the lamps, bottom first.
            [77, 44, 12].map(|row| pixels[row * 10 + 5] & 0xFF > 0x80)
        };
        assert_eq!(lit(0.0), [false; 3]);
        assert_eq!(lit(0.5), [true, false, false]);
        assert_eq!(lit(1.0), [true; 3]);
    }
}
