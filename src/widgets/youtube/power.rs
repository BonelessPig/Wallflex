//! Turning the TV on and off. A picture tube's picture collapses to a
//! line, then a dot that fades; a hologram folds down into its
//! projector. Turning it on is the same backwards.

use std::time::Duration;

use super::{Area, Image, Paint, Pen, Rgb, Spot, middle};

/// How long turning on or off takes.
const TIME: Duration = Duration::from_millis(700);
/// How much of a tube's animation is over once the picture is a line,
/// and once the line is a dot.
const TUBE: (f64, f64) = (0.4, 0.75);
/// The line's thickness and the dot's radius, as a share of the
/// screen's width.
const LINE: f64 = 0.006;
/// How much bigger the glow round the line and the dot is.
const GLOW: f64 = 4.0;
/// The glow's opacity.
const GLOW_ALPHA: f64 = 0.25;
/// Opacity of the white over the picture when it starts to collapse.
const WHITE_START: f64 = 0.15;
/// How much of a hologram's animation is over when it starts to narrow.
const NARROWS: f64 = 0.35;
/// How narrow a hologram gets, and how flat, as shares of its size.
const FOLDED: (f64, f64) = (0.12, 0.004);
/// How much of the time the button is pressed in.
const PRESSED: f64 = 0.35;
/// The power sign's size, as a share of the button's radius.
const SIGN: f64 = 0.5;
/// The sign's line weight, as a share of the button's radius.
const SIGN_WEIGHT: f64 = 0.15;
/// The gap at the top of the sign's ring, to each side, in degrees.
const SIGN_GAP: u32 = 40;
/// Degrees between the points the ring is drawn through.
const SIGN_STEP: usize = 20;

/// Whether the TV is on, and how far it is through changing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Power {
    /// It's off, or on its way there.
    off: bool,
    /// How much of the animation is left, from 1 to 0.
    left: f64,
}

impl Power {
    /// On or off, with nothing moving.
    pub fn settled(off: bool) -> Self {
        Self { off, left: 0.0 }
    }

    /// Whether it's off (or on its way there).
    pub fn is_off(self) -> bool {
        self.off
    }

    /// Whether it's on and has finished turning on.
    pub fn is_ready(self) -> bool {
        !self.off && !self.is_moving()
    }

    /// Whether it's turning on or off.
    pub fn is_moving(self) -> bool {
        self.left > 0.0
    }

    /// Starts turning it on or off; halfway through, it goes back.
    pub fn switch(&mut self) {
        self.off = !self.off;
        self.left = 1.0 - self.left;
    }

    /// Whether its button is still going in and out.
    pub fn is_pressed(self) -> bool {
        self.left > 1.0 - PRESSED
    }

    /// Moves the animation on by `elapsed`. Returns whether there's
    /// more.
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        let step = elapsed.as_secs_f64() / TIME.as_secs_f64();
        self.left = (self.left - step).max(0.0);
        self.is_moving()
    }

    /// How far off it looks: 0 is on, 1 is off.
    pub fn gone(self) -> f64 {
        if self.off { 1.0 - self.left } else { self.left }
    }
}

/// How far `at` is from `from` to `to`, 0 to 1.
fn part(at: f64, from: f64, to: f64) -> f64 {
    ((at - from) / (to - from)).clamp(0.0, 1.0)
}

/// `area` shrunk about its middle to these shares of its size.
fn shrunk(area: Area, (across, down): (f64, f64)) -> Area {
    let (x, y) = middle(area);
    Area {
        x0: x + (area.x0 - x) * across,
        y0: y + (area.y0 - y) * down,
        x1: x + (area.x1 - x) * across,
        y1: y + (area.y1 - y) * down,
    }
}

/// Draws a picture tube's `picture` (black if there's none) when it's
/// `gone`, over the black screen. `area` is the picture's.
pub fn draw_tube(
    pen: &mut Pen<'_, '_>,
    area: Area,
    picture: Option<&Image>,
    gone: f64,
) {
    if gone >= 1.0 {
        return;
    }
    let flat = part(gone, 0.0, TUBE.0);
    if flat <= 0.0 {
        if let Some(image) = picture {
            pen.image_area(area, image);
        }
        return;
    }
    let white = |alpha| Paint {
        color: Rgb {
            r: 255,
            g: 255,
            b: 255,
        },
        alpha,
    };
    let wide = area.x1 - area.x0;
    let thin = wide * LINE;
    let thin_share = thin / (area.y1 - area.y0);
    if flat < 1.0 {
        let down = 1.0 - flat * flat * (1.0 - thin_share);
        let now = shrunk(area, (1.0, down));
        if let Some(image) = picture {
            pen.image_area(now, image);
        }
        pen.fill(now, white(WHITE_START + (1.0 - WHITE_START) * flat));
        return;
    }
    let narrow = part(gone, TUBE.0, TUBE.1);
    if narrow < 1.0 {
        let rest = 1.0 - narrow;
        let across = LINE * 2.0 + (1.0 - LINE * 2.0) * rest * rest;
        let glow = shrunk(area, (across, thin_share * GLOW));
        pen.fill(glow, white(GLOW_ALPHA));
        pen.fill(shrunk(area, (across, thin_share)), white(1.0));
        return;
    }
    let left = 1.0 - part(gone, TUBE.1, 1.0);
    let centre = middle(area);
    let color = white(1.0).color;
    pen.circle(centre, thin * GLOW * left, color, GLOW_ALPHA * left);
    pen.circle(centre, thin, color, left);
}

/// Where something at `area` on a hologram is when it's `gone`: it
/// folds down to the height `line`, narrowing round the middle of `set`.
pub fn folded(area: Area, set: Area, line: f64, gone: f64) -> Area {
    let down = 1.0 - gone * gone * (1.0 - FOLDED.1);
    let narrow = part(gone, NARROWS, 1.0);
    let across = 1.0 - narrow * narrow * (1.0 - FOLDED.0);
    let x = middle(set).0;
    Area {
        x0: x + (area.x0 - x) * across,
        y0: line + (area.y0 - line) * down,
        x1: x + (area.x1 - x) * across,
        y1: line + (area.y1 - line) * down,
    }
}

/// Draws the power sign on its `button`: a ring open at the top, with a
/// line through the gap.
pub fn draw_sign(pen: &mut Pen<'_, '_>, button: Spot, paint: Paint) {
    let (x, y) = button.centre;
    let size = button.radius * SIGN;
    let ring: Vec<(f64, f64)> = (SIGN_GAP..=360_u32.saturating_sub(SIGN_GAP))
        .step_by(SIGN_STEP)
        .map(|degrees| {
            let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
            (x + sin * size, y - cos * size)
        })
        .collect();
    let weight = button.radius * SIGN_WEIGHT;
    pen.line_width(&ring, weight, paint);
    pen.line_width(&[(x, y - size), (x, y)], weight, paint);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Area, Power, TIME, folded};

    #[test]
    fn switches_and_settles() {
        let mut power = Power::default();
        assert!(power.is_ready());
        power.switch();
        assert!(power.is_off() && power.is_moving());
        assert!(power.gone() < 1e-9, "starts from on");
        assert!(power.advance(TIME / 4));
        let before = power.gone();
        assert!((before - 0.25).abs() < 1e-9);
        power.switch();
        assert!((power.gone() - before).abs() < 1e-9, "goes back from here");
        assert!(!power.is_ready());
        assert!(!power.advance(Duration::from_secs(5)));
        assert!(power.is_ready());
        assert_eq!(Power::settled(true).gone().to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn a_hologram_folds_into_its_projector() {
        let set = Area {
            x0: 0.0,
            y0: 0.0,
            x1: 100.0,
            y1: 120.0,
        };
        let pane = Area { y1: 100.0, ..set };
        assert_eq!(folded(pane, set, 100.0, 0.0), pane);
        let end = folded(pane, set, 100.0, 1.0);
        assert!(end.y0 > 99.0 && (end.y1 - 100.0).abs() < 1e-9);
        assert!(end.x0 > 40.0 && end.x1 < 60.0);
    }
}
