//! Turning the TV's dials by dragging them, their pointers gliding to
//! where they're set, and how long a new channel's logo shows.

use std::time::Duration;

use super::{Knob, SWEEP};

/// How long a new channel's logo shows before it fades.
const CARD_HOLD: Duration = Duration::from_millis(1_000);
/// How long it takes to fade.
const CARD_FADE: Duration = Duration::from_millis(500);
/// How quickly the pointers glide: after this long, they've gone about
/// two thirds of the way.
const GLIDE: Duration = Duration::from_millis(60);
/// Close enough to have arrived, in degrees.
const ARRIVED: f64 = 0.5;
/// This near a dial's middle, in pixels, the mouse has no clear
/// direction from it.
const DEAD_ZONE: f64 = 4.0;

/// How far the mouse goes round something's middle, wherever it was
/// taken hold of.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spin {
    /// The mouse's direction from the middle when last seen.
    bearing: Option<f64>,
}

impl Spin {
    /// The mouse is `dx` right of and `dy` below the middle, in pixels.
    /// Returns how far round it went, in degrees clockwise.
    pub fn follow(&mut self, (dx, dy): (f64, f64)) -> f64 {
        if dx.hypot(dy) < DEAD_ZONE {
            self.bearing = None;
            return 0.0;
        }
        let bearing = dx.atan2(-dy).to_degrees();
        self.bearing.replace(bearing).map_or(0.0, |last| {
            // The short way round.
            (bearing - last + 180.0).rem_euclid(360.0) - 180.0
        })
    }
}

/// A dial held with the mouse. It turns as far as the mouse goes round
/// its middle, wherever it was taken hold of.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    /// Which dial.
    pub knob: Knob,
    /// How far it would be turned if it didn't click into place, in
    /// degrees from straight up.
    angle: f64,
    /// The mouse going round it.
    spin: Spin,
    /// The channel it's at; it's only changed to on letting go.
    pub channel: Option<usize>,
}

impl Drag {
    /// Takes hold of `knob`, which is turned to `angle`.
    pub fn new(knob: Knob, angle: f64) -> Self {
        Self {
            knob,
            angle: angle.clamp(-SWEEP, SWEEP),
            spin: Spin::default(),
            channel: None,
        }
    }

    /// The mouse is `dx` right of and `dy` below the dial's middle, in
    /// pixels. Returns how far it's turned now, from 0 to 1.
    pub fn turn(&mut self, offset: (f64, f64)) -> f64 {
        let by = self.spin.follow(offset);
        self.angle = (self.angle + by).clamp(-SWEEP, SWEEP);
        f64::midpoint(self.angle / SWEEP, 1.0)
    }
}

/// Moves a pointer at `shown` degrees toward `target` for `elapsed`.
pub fn glide(shown: f64, target: f64, elapsed: Duration) -> f64 {
    let left = (-elapsed.as_secs_f64() / GLIDE.as_secs_f64()).exp();
    let next = target + (shown - target) * left;
    if (next - target).abs() < ARRIVED {
        target
    } else {
        next
    }
}

/// How much longer a new channel's logo shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardTime(Duration);

impl CardTime {
    /// It starts to show.
    pub fn start() -> Self {
        Self(CARD_HOLD.saturating_add(CARD_FADE))
    }

    /// Whether it's still showing.
    pub fn is_on(self) -> bool {
        !self.0.is_zero()
    }

    /// Moves on by `elapsed`.
    pub fn advance(&mut self, elapsed: Duration) {
        self.0 = self.0.saturating_sub(elapsed);
    }

    /// How solid it is, 0 to 1.
    pub fn alpha(self) -> f64 {
        (self.0.as_secs_f64() / CARD_FADE.as_secs_f64()).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{CARD_HOLD, CardTime, Drag, Knob, glide};

    /// Whether `a` is about `b`.
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn follows_the_mouse_round() {
        // Straight up is halfway.
        let mut drag = Drag::new(Knob::Volume, 0.0);
        assert!(near(drag.turn((-20.0, 0.0)), 0.5), "no jump to the mouse");
        assert!(near(drag.turn((0.0, -20.0)), 5.0 / 6.0), "a quarter turn");
        assert!(near(drag.turn((50.0, 0.0)), 1.0), "stops at its end");
        assert!(drag.turn((40.0, -40.0)) < 0.9, "and comes back at once");
        let before = drag.turn((1.0, 1.0));
        assert!(near(drag.turn((0.0, 20.0)), before), "through the middle");
        // Over the bottom, where the angle wraps round.
        let mut drag = Drag::new(Knob::Volume, 0.0);
        drag.turn((10.0, 100.0));
        assert!((0.5..0.6).contains(&drag.turn((-10.0, 100.0))));
    }

    #[test]
    fn pointers_glide_and_arrive() {
        let frame = Duration::from_millis(15);
        let mut at = 0.0;
        let mut frames = 0;
        while !near(at, 90.0) && frames < 100 {
            let next = glide(at, 90.0, frame);
            assert!(next > at && next <= 90.0);
            at = next;
            frames += 1;
        }
        assert!((5..40).contains(&frames), "{frames} frames");
    }

    #[test]
    fn the_logo_holds_then_fades() {
        let mut time = CardTime::start();
        time.advance(CARD_HOLD);
        assert!(near(time.alpha(), 1.0));
        time.advance(Duration::from_millis(250));
        assert!(near(time.alpha(), 0.5) && time.is_on());
        time.advance(Duration::from_secs(9));
        assert!(!time.is_on() && near(time.alpha(), 0.0));
    }
}
