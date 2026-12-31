//! Taking the tape or record out of a player and putting it back: it
//! slides or lifts out, and the player's lights go down.

use std::time::Duration;

/// How long it takes to come out or go in, in seconds.
const MOVE: f64 = 0.6;
/// How long the lights take, in seconds.
const DIM: f64 = 0.4;

/// Whether there's something in a player, and how far it is on its way.
#[derive(Clone, Copy, Debug, Default)]
pub struct Loading {
    /// It's out, or on its way there.
    ejected: bool,
    /// How far out it is, 0 to 1.
    out: f64,
    /// How dark the player is, 0 to 1.
    dark: f64,
}

impl Loading {
    /// Takes it out, or puts it back.
    pub fn switch(&mut self) {
        self.ejected = !self.ejected;
    }

    /// Whether it's out, or on its way there.
    pub fn is_ejected(self) -> bool {
        self.ejected
    }

    /// Whether it's in place, so it can play.
    pub fn is_in(self) -> bool {
        !self.ejected && self.out <= 0.0
    }

    /// Whether it's gone and the player is dark.
    pub fn is_out(self) -> bool {
        self.ejected && !self.is_moving()
    }

    /// Whether anything is still changing.
    pub fn is_moving(self) -> bool {
        let there = |at: f64| {
            if self.ejected { at >= 1.0 } else { at <= 0.0 }
        };
        !there(self.out) || !there(self.dark)
    }

    /// Moves it along by `elapsed`. It only comes out once it's `free`:
    /// a record not while the needle is on it.
    pub fn advance(&mut self, elapsed: Duration, free: bool) {
        let step = elapsed.as_secs_f64();
        let sign = if self.ejected { 1.0 } else { -1.0 };
        self.dark = (self.dark + sign * step / DIM).clamp(0.0, 1.0);
        if free || !self.ejected {
            self.out = (self.out + sign * step / MOVE).clamp(0.0, 1.0);
        }
    }

    /// How far out it shows, 0 to 1: slow to start and to stop.
    pub fn out(self) -> f64 {
        self.out * self.out * (3.0 - 2.0 * self.out)
    }

    /// How bright the player's display is, 0 to 1.
    pub fn light(self) -> f64 {
        1.0 - self.dark
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Loading;

    #[test]
    fn comes_out_once_it_is_free() {
        let mut loading = Loading::default();
        assert!(loading.is_in() && !loading.is_moving());
        loading.switch();
        loading.advance(Duration::from_secs(1), false);
        assert!(loading.out() <= 0.0 && loading.light() <= 0.0);
        assert!(loading.is_moving(), "waits for the needle");
        loading.advance(Duration::from_secs(1), true);
        assert!(loading.is_out() && !loading.is_in());
        loading.switch();
        assert!(!loading.is_out() && !loading.is_in());
        loading.advance(Duration::from_secs(1), false);
        assert!(loading.is_in() && loading.light() >= 1.0);
    }
}
