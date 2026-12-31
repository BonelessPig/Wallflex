//! The sound of a record moved by hand: the last moments of what was
//! playing, read back and forth under the needle at the hand's speed.

/// How closely the needle follows the hand, per second: higher is
/// tighter. The hand's place only comes with each mouse move, so it's
/// smoothed or it would click.
const FOLLOW: f64 = 90.0;
/// The speed, as a share of the record's own, from which it's at full
/// volume. A record held still is silent.
const FULL_AT: f64 = 0.12;
/// How quickly the volume follows, per second.
const GAIN_FOLLOW: f64 = 250.0;

/// The needle on a record that's held.
#[derive(Debug, Default)]
pub struct Needle {
    /// Where it is, in samples from where it was when the record was
    /// grabbed; negative is earlier.
    at: f64,
    /// How fast it moves, in samples a second.
    speed: f64,
    /// The volume, 0 to 1.
    gain: f64,
}

impl Needle {
    /// The next sample. `sound` is what was playing, newest last, at
    /// `rate` a second, and `hand` where the hand has moved the record,
    /// in samples. `held` is false once it's let go, to fade out.
    pub fn next(
        &mut self,
        sound: &[f32],
        hand: f64,
        rate: f64,
        held: bool,
    ) -> f32 {
        let step = 1.0 / rate.max(1.0);
        // A spring that settles without swinging past.
        let pull = (hand - self.at) * FOLLOW * FOLLOW;
        self.speed += (pull - 2.0 * FOLLOW * self.speed) * step;
        self.at += self.speed * step;
        let loud = (self.speed.abs() * step / FULL_AT).min(1.0);
        let loud = if held { loud } else { 0.0 };
        self.gain += (loud - self.gain) * (GAIN_FOLLOW * step).min(1.0);
        narrow(sample(sound, self.at) * self.gain)
    }

    /// Whether it can't be heard.
    pub fn is_silent(&self) -> bool {
        self.gain < 0.001
    }
}

/// `sound` at `at` samples from its end, between two samples as needed.
/// Past either end it runs back the other way, so it's never cut off.
fn sample(sound: &[f32], at: f64) -> f64 {
    let Some(last) = sound.len().checked_sub(1).filter(|last| *last > 0) else {
        return 0.0;
    };
    let whole = u32::try_from(last).map_or(f64::MAX, f64::from);
    let around = at.abs() % (2.0 * whole);
    let back = around.min(2.0 * whole - around);
    let index = whole - back;
    let first = index_of(index);
    let part = index - index.floor();
    let get = |i: usize| sound.get(i).copied().map_or(0.0, f64::from);
    get(first) * (1.0 - part) + get(first.saturating_add(1)) * part
}

/// A place in the sound as an index.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=u32::MAX first, so it only drops the fraction"
)]
fn index_of(at: f64) -> usize {
    at.clamp(0.0, f64::from(u32::MAX)) as usize
}

/// A sample as the sound card takes it.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "samples only need f32 precision"
)]
fn narrow(sample: f64) -> f32 {
    sample.clamp(-1.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::{Needle, sample};

    #[test]
    fn runs_back_from_the_ends() {
        let sound = [0.0, 0.1, 0.2, 0.3_f32];
        let near = |at, to: f64| (sample(&sound, at) - to).abs() < 1e-6;
        assert!(near(0.0, 0.3) && near(-1.0, 0.2) && near(1.0, 0.2));
        assert!(near(-3.0, 0.0) && near(-4.0, 0.1) && near(-6.0, 0.3));
        assert!(near(-0.5, 0.25));
        assert!(sample(&[], 1.0).abs() < 1e-9);
    }

    #[test]
    fn sounds_only_while_the_hand_moves() {
        let sound: Vec<f32> = (0..4_800)
            .map(|i| if i % 40 < 20 { 0.5 } else { -0.5 })
            .collect();
        let mut needle = Needle::default();
        let mut loudest = |hand: f64, held| {
            let mut most = 0.0_f32;
            for _ in 0..4_800 {
                let next = needle.next(&sound, hand, 48_000.0, held);
                most = most.max(next.abs());
            }
            (most, needle.at, needle.is_silent())
        };
        assert!(loudest(0.0, true).0 < 0.001, "held still");
        let (most, at, _) = loudest(-3_000.0, true);
        assert!(most > 0.2 && (at + 3_000.0).abs() < 60.0, "{most} {at}");
        loudest(-3_000.0, true);
        assert!(loudest(-3_000.0, true).2, "still again");
        assert!(loudest(3_000.0, false).2, "let go");
    }
}
