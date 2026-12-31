//! What moves on a record or tape player besides its bars: the record's
//! label and the tape's reels, which turn while something plays, and the
//! arm, which swings over then and back afterwards.

use std::time::Duration;

use super::{INK, Pen};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::deck::{Arm, Spec};
use crate::image::Image;
use crate::skin::Spot;

/// Turns a second of a record: 33 1/3 a minute.
pub const RECORD_SPEED: f64 = 33.0 / 60.0;
/// Turns of a reel for each of a record.
const REEL_SPEED: f64 = 0.6;
/// Turns after which both are back where they were.
const ROUND: f64 = 5.0;
/// The longest step. Frames stop in silence, so the first one after it
/// comes long after the last.
const STEP_MAX: Duration = Duration::from_millis(100);
/// How often what turns is redrawn (~32 times a second): the bars move
/// more often, but a picture is dearer to draw.
const TURN_EVERY: f64 = 0.03;
/// How long the arm takes to swing over.
const SWING: f64 = 0.9;
/// How long it would take to cross the whole record, after skipping
/// ahead or to another track.
const CROSS: f64 = 1.5;
/// The least of the record it moves by at once: less wouldn't show, but
/// would still have to be drawn.
const CROSS_MIN: f64 = 0.004;
/// How far across the record the needle is in `--preview`.
const DEMO_ACROSS: f64 = 0.4;
/// How far up a mark on a label without album art is, and its length,
/// as shares of the radius.
const MARK: (f64, f64) = (0.62, 0.86);
/// The hole in a record's label and the pin through it, as shares of
/// the label's radius.
const PIN: (f64, f64) = (0.09, 0.06);
/// Teeth on a reel.
const TEETH: u32 = 6;
/// A tooth's ends and width, as shares of the reel's radius.
const TOOTH: (f64, f64, f64) = (0.55, 0.86, 0.17);
/// The reel's ring: its middle and width, as shares of the radius.
const REEL_RING: (f64, f64) = (0.9, 0.2);
/// A reel's colours: the ring and teeth, and the hole.
const REEL: (Rgb, Rgb) = (grey(0xE8), grey(0x12));
/// Half the width of where the arm can be clicked, as a share of its
/// length: wider than it is, as it's thin.
const GRIP: f64 = 0.045;
/// How many steps along it that takes.
const GRIPS: u8 = 12;
/// The arm's thickness as a share of its length.
const ARM_WIDTH: f64 = 0.022;
/// The headshell's length and thickness, as shares of the arm's length.
const SHELL: (f64, f64) = (0.13, 0.05);
/// How far it's bent in from the arm, in degrees.
const SHELL_BEND: f64 = 22.0;
/// The counterweight behind the pivot: from and to, and its thickness.
const WEIGHT: (f64, f64, f64) = (0.08, 0.19, 0.085);
/// The pivot's cap, as a share of the arm's length.
const CAP: f64 = 0.05;
/// How far the arm's shadow falls, as a share of its length.
const SHADOW: f64 = 0.022;
/// The shadow's opacity.
const SHADOW_ALPHA: f64 = 0.3;
/// The arm's colours: its edge, its middle, and the dark parts.
const METAL: (Rgb, Rgb, Rgb) = (grey(0x8C), grey(0xEE), grey(0x24));
/// A lit lamp's colour, and how far its glow reaches.
const LIGHT: (Rgb, f64) = (
    Rgb {
        r: 0xFF,
        g: 0x5A,
        b: 0x36,
    },
    1.7,
);
/// Opacity of a lit lamp's glow.
const LIGHT_GLOW: f64 = 0.3;

/// A grey.
const fn grey(level: u8) -> Rgb {
    Rgb {
        r: level,
        g: level,
        b: level,
    }
}

/// Where the moving parts are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turning {
    /// How far the record has turned, in turns, below [`ROUND`].
    turned: f64,
    /// Seconds since what turns was last redrawn.
    waited: f64,
    /// This frame redraws what turns.
    turns: bool,
    /// How far over the arm is, from resting (0) to playing (1).
    arm: f64,
    /// How far across the record the needle is, from its edge (0) to its
    /// label (1).
    across: f64,
    /// This frame moves the arm.
    swings: bool,
    /// Songs so far, for the lamps.
    songs: usize,
    /// A hand is on the record.
    held: bool,
}

impl Turning {
    /// Moves everything on `spec` by `elapsed`; `plays`: something does,
    /// `played`: how much of the track has, from 0 to 1, if that's known.
    pub fn advance(
        &mut self,
        spec: &Spec,
        (plays, played): (bool, Option<f64>),
        elapsed: Duration,
    ) {
        let step = elapsed.min(STEP_MAX).as_secs_f64();
        self.turns = false;
        self.swings = false;
        if self.held {
            return;
        }
        if plays {
            self.waited += step;
            if self.waited >= TURN_EVERY {
                let turned = self.turned + self.waited * RECORD_SPEED;
                self.turned = turned.rem_euclid(ROUND);
                self.waited = 0.0;
                self.turns = true;
            }
        }
        let by = if plays { step } else { -step };
        let arm = (self.arm + by / SWING).clamp(0.0, 1.0);
        let across = if self.arm <= 0.0 {
            // It swings straight over to its place.
            played.unwrap_or(0.0)
        } else if plays {
            self.cross_to(played.unwrap_or(0.0), step)
        } else {
            self.across
        };
        let moves = arm.to_bits() != self.arm.to_bits()
            || across.to_bits() != self.across.to_bits();
        self.across = across;
        self.swings = spec.arm.is_some() && moves;
        self.arm = if spec.arm.is_some() { arm } else { 0.0 };
    }

    /// Where the needle is after `step` seconds on its way to `target`.
    fn cross_to(&self, target: f64, step: f64) -> f64 {
        let left = target - self.across;
        if left.abs() < CROSS_MIN {
            return self.across;
        }
        let most = step / CROSS;
        self.across + left.clamp(-most, most)
    }

    /// Takes hold of the record, or lets go of it.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// Turns the record by hand, in turns.
    pub fn turn_by(&mut self, turns: f64) {
        self.turned = (self.turned + turns).rem_euclid(ROUND);
    }

    /// Another song started.
    pub fn next_song(&mut self) {
        self.songs = self.songs.wrapping_add(1);
    }

    /// Whether everything is back where it rests.
    pub fn is_resting(&self) -> bool {
        self.arm <= 0.0
    }

    /// Puts the arm back at once.
    pub fn rest(&mut self) {
        self.arm = 0.0;
    }

    /// As if something were playing, for `--preview`.
    pub fn show_demo(&mut self) {
        self.arm = 1.0;
        self.across = DEMO_ACROSS;
    }

    /// The parts of `spec` this frame changed.
    pub fn moving_areas(&self, spec: &Spec) -> Vec<Area> {
        let mut areas = Vec::new();
        if self.turns {
            areas.extend(spec.record.iter().chain(&spec.reels).map(around));
        }
        if let Some(arm) = spec.arm.filter(|_| self.swings) {
            // From the arm's back end to the needle, wherever it is.
            areas.push(around(&Spot {
                centre: arm.pivot,
                radius: arm.length * (1.0 + SHELL.1 + SHADOW),
            }));
        }
        areas
    }

    /// Draws what turns on `spec`, with the album `art` if there is any:
    /// what's taken out with the tape or record. `lifted` is how much
    /// bigger a record looks and how solid.
    pub fn draw_load(
        &self,
        pen: &mut Pen<'_, '_>,
        spec: &Spec,
        art: Option<&Image>,
        (grown, alpha): (f64, f64),
    ) {
        if let (Some(area), Some(art)) = (spec.cover, art) {
            pen.image_area(area, art);
        }
        let angle = self.turned * std::f64::consts::TAU;
        if let Some(label) = spec.record
            && pen.reaches(around(&label))
        {
            let radius = label.radius * grown;
            let label = Spot { radius, ..label };
            draw_label(pen, label, (angle, alpha), art);
        }
        for reel in &spec.reels {
            if pen.reaches(around(reel)) {
                draw_reel(pen, *reel, angle * REEL_SPEED);
            }
        }
    }

    /// Draws the rest of what moves on `spec`: the arm, and the lamps at
    /// `light`.
    pub fn draw_rest(&self, pen: &mut Pen<'_, '_>, spec: &Spec, light: f64) {
        if light > 0.0
            && let Some(at) = self.songs.checked_rem(spec.lights.len())
            && let Some(spot) = spec.lights.get(at)
        {
            let (color, glow) = LIGHT;
            let radius = spot.radius;
            pen.circle(spot.centre, radius * glow, color, LIGHT_GLOW * light);
            pen.circle(spot.centre, radius, color, light);
        }
        if let Some(arm) = spec.arm {
            draw_arm(pen, arm, &self.pose(arm));
        }
    }

    /// Where the arm is.
    fn pose(&self, arm: Arm) -> Pose {
        // Slow at both ends.
        let over = self.arm * self.arm * (3.0 - 2.0 * self.arm);
        Pose::new(arm, over, self.across)
    }

    /// Squares that cover the arm where it is, for clicking on it.
    pub fn arm_areas(&self, arm: Arm) -> Vec<Area> {
        let Pose { elbow, needle, .. } = self.pose(arm);
        let radius = arm.length * GRIP;
        let (x, y) = arm.pivot;
        let on_tube = (0..=GRIPS).map(|step| {
            let share = f64::from(step) / f64::from(GRIPS);
            (x + (elbow.0 - x) * share, y + (elbow.1 - y) * share)
        });
        on_tube
            .chain([needle])
            .map(|centre| around(&Spot { centre, radius }))
            .collect()
    }
}

/// The square round something round.
pub fn around(spot: &Spot) -> Area {
    let ((x, y), radius) = (spot.centre, spot.radius);
    Area {
        x0: x - radius,
        y0: y - radius,
        x1: x + radius,
        y1: y + radius,
    }
}

/// A record's label: the album art, or a mark on the picture's own label
/// so it's seen to turn.
fn draw_label(
    pen: &mut Pen<'_, '_>,
    label: Spot,
    (angle, alpha): (f64, f64),
    art: Option<&Image>,
) {
    let radius = label.radius;
    if let Some(art) = art {
        pen.image_turned(label.centre, radius, angle, (art, alpha));
    } else {
        let paint = Paint {
            color: INK,
            alpha: 0.7 * alpha,
        };
        let at = |share| spoke(label.centre, radius * share, angle);
        pen.line_width(&[at(MARK.0), at(MARK.1)], radius * PIN.1, paint);
    }
    let (_, light, dark) = METAL;
    pen.circle(label.centre, radius * PIN.0, dark, alpha);
    pen.circle(label.centre, radius * PIN.1, light, alpha);
}

/// The point `reach` from `centre`, `angle` radians clockwise from
/// straight up.
fn spoke((x, y): (f64, f64), reach: f64, angle: f64) -> (f64, f64) {
    let (sin, cos) = angle.sin_cos();
    (x + sin * reach, y - cos * reach)
}

/// A tape's reel: a hole with teeth round it.
fn draw_reel(pen: &mut Pen<'_, '_>, reel: Spot, angle: f64) {
    let Spot { centre, radius } = reel;
    let (plastic, hole) = REEL;
    pen.circle(centre, radius, hole, 1.0);
    pen.ring(
        centre,
        radius * REEL_RING.0,
        radius * REEL_RING.1,
        plastic,
        1.0,
    );
    let paint = Paint {
        color: plastic,
        alpha: 1.0,
    };
    for tooth in 0..TEETH {
        let turn = f64::from(tooth) / f64::from(TEETH);
        let at = |share| {
            let angle = angle + turn * std::f64::consts::TAU;
            spoke(centre, radius * share, angle)
        };
        pen.line_width(&[at(TOOTH.0), at(TOOTH.1)], radius * TOOTH.2, paint);
    }
}

/// Where a record player's arm is.
struct Pose {
    /// Its direction, in radians clockwise from straight up.
    angle: f64,
    /// Where it bends.
    elbow: (f64, f64),
    /// Its end.
    needle: (f64, f64),
}

impl Pose {
    /// `arm`, `over` of the way (0 to 1) to the record, to a place
    /// `across` it (0 to 1).
    fn new(arm: Arm, over: f64, across: f64) -> Self {
        let (rest, start) = arm.angles;
        let play = start + (arm.end - start) * across;
        // Straight down, then clockwise: toward the left.
        let angle = (180.0 + rest + (play - rest) * over).to_radians();
        let elbow = spoke(arm.pivot, arm.length * (1.0 - SHELL.0), angle);
        let bent = angle + SHELL_BEND.to_radians();
        let needle = spoke(elbow, arm.length * SHELL.0, bent);
        Self {
            angle,
            elbow,
            needle,
        }
    }
}

/// Draws a record player's arm.
fn draw_arm(pen: &mut Pen<'_, '_>, arm: Arm, pose: &Pose) {
    let &Pose {
        angle,
        elbow,
        needle,
    } = pose;
    let length = arm.length;
    let along = |share: f64| spoke(arm.pivot, length * share, angle);
    let (edge, light, dark) = METAL;
    let solid = |color| Paint { color, alpha: 1.0 };
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: SHADOW_ALPHA,
    };
    let fall = length * SHADOW;
    let below = |(x, y): (f64, f64)| (x + fall * 0.5, y + fall);
    let (tube, shell) = (length * ARM_WIDTH, length * SHELL.1);
    let end = along(-WEIGHT.1);
    pen.line_width(&[below(end), below(elbow), below(needle)], tube, shadow);
    pen.line_width(&[end, elbow], tube, solid(edge));
    pen.line_width(&[end, elbow], tube * 0.45, solid(light));
    pen.line_width(&[elbow, needle], shell, solid(dark));
    let weight = [along(-WEIGHT.0), end];
    pen.line_width(&weight, length * WEIGHT.2, solid(dark));
    pen.line_width(&weight, length * WEIGHT.2 * 0.3, solid(edge));
    pen.circle(arm.pivot, length * CAP, edge, 1.0);
    pen.circle(arm.pivot, length * CAP * 0.7, light, 1.0);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Turning;
    use crate::deck;
    use crate::skin::Choice;

    #[test]
    fn the_arm_swings_over_and_back() {
        let spec = deck::load(&Choice::named("turntable")).unwrap().spec;
        let mut turning = Turning::default();
        assert!(turning.is_resting());
        let frame = Duration::from_millis(50);
        turning.advance(&spec, (true, None), Duration::from_secs(60));
        assert!(!turning.is_resting() && turning.arm < 0.5, "no jump");
        assert_eq!(turning.moving_areas(&spec).len(), 2, "label and arm");
        for _ in 0..30 {
            turning.advance(&spec, (true, None), frame);
        }
        assert_eq!(turning.moving_areas(&spec).len(), 1, "just the label");
        for _ in 0..30 {
            turning.advance(&spec, (false, None), frame);
        }
        assert!(turning.is_resting());
        assert_eq!(turning.moving_areas(&spec).len(), 0);
    }

    #[test]
    fn the_needle_follows_the_track() {
        let spec = deck::load(&Choice::named("turntable")).unwrap().spec;
        let mut turning = Turning::default();
        let frame = Duration::from_millis(50);
        turning.advance(&spec, (true, Some(0.5)), frame);
        assert!((turning.across - 0.5).abs() < 1e-9, "straight there");
        for _ in 0..30 {
            turning.advance(&spec, (true, Some(0.5)), frame);
        }
        turning.advance(&spec, (true, Some(0.501)), frame);
        assert_eq!(turning.moving_areas(&spec).len(), 1, "too little");
        turning.advance(&spec, (true, Some(0.6)), frame);
        assert_eq!(turning.moving_areas(&spec).len(), 2);
        assert!(turning.across < 0.6, "on its way");
        // Another track: back to the edge.
        for _ in 0..60 {
            turning.advance(&spec, (true, None), frame);
        }
        assert!(turning.across < 0.01);
    }
}
