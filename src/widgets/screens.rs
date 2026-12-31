//! The power of the computer monitors that show the panel. Each has its
//! own, kept by where it is.

use std::collections::BTreeSet;
use std::time::Duration;

use super::youtube::power::Power;

/// Every panel's power.
#[derive(Default)]
pub struct Screens {
    /// The panels on the desktop: where each is, and its power.
    list: Vec<(String, Power)>,
    /// Where the ones that are off are, on the desktop or not.
    off: BTreeSet<String>,
}

impl Screens {
    /// Takes where the ones that were left off are.
    pub fn set_off(&mut self, off: BTreeSet<String>) {
        self.off = off;
    }

    /// Where the ones that are off are.
    pub fn off(&self) -> &BTreeSet<String> {
        &self.off
    }

    /// Takes where the panels on the desktop are, in their order.
    pub fn set_places(&mut self, places: Vec<String>) {
        let power = |place: &String| Power::settled(self.off.contains(place));
        self.list = places
            .into_iter()
            .map(|place| {
                let power = power(&place);
                (place, power)
            })
            .collect();
    }

    /// The power of panel number `at`; one that isn't on the desktop (in
    /// a preview, say) is on.
    pub fn at(&self, at: u8) -> Power {
        let found = self.list.get(usize::from(at));
        found.map_or_else(Power::default, |(_, power)| *power)
    }

    /// Starts turning panel number `at` on or off.
    pub fn switch(&mut self, at: u8) {
        let Some((place, power)) = self.list.get_mut(usize::from(at)) else {
            return;
        };
        power.switch();
        if power.is_off() {
            self.off.insert(place.clone());
        } else {
            self.off.remove(place);
        }
    }

    /// Moves those that are turning on or off along by `elapsed`. Returns
    /// whether there's more.
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        // Every one moves, whatever the others do.
        self.list.iter_mut().fold(false, |more, (_, power)| {
            let moves = power.advance(elapsed);
            more || moves
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Screens;

    #[test]
    fn each_has_its_own_power() {
        let places = || vec!["A".to_owned(), "B".to_owned()];
        let mut screens = Screens::default();
        screens.set_places(places());
        screens.switch(1);
        assert!(screens.at(0).is_ready() && screens.at(1).is_moving());
        assert!(!screens.advance(Duration::MAX));
        // It stays off while its monitor is away, and after a restart.
        screens.set_places(vec!["A".to_owned()]);
        let mut next = Screens::default();
        next.set_off(screens.off().clone());
        next.set_places(places());
        assert!(!next.at(0).is_off() && next.at(1).is_off());
        next.switch(1);
        assert_eq!(next.off().len(), 0);
        assert!(next.at(9).is_ready(), "none there");
    }
}
