//! The power of the computer monitors that show the panel, and which page
//! they show. Each has its own, kept by where it is.

use std::collections::BTreeSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::youtube::power::Power;

/// What's kept of the monitors for next time: where each one is that isn't
/// as it comes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The ones that are off.
    pub off: BTreeSet<String>,
    /// The ones that show the weather.
    pub weather: BTreeSet<String>,
}

impl Kept {
    /// Reads what was kept. Up to 0.7 it was only the ones that are off.
    pub fn read(text: &[u8]) -> Self {
        serde_json::from_slice(text).unwrap_or_else(|_| Self {
            off: serde_json::from_slice(text).unwrap_or_default(),
            ..Self::default()
        })
    }
}

/// Every panel's power and page.
#[derive(Default)]
pub struct Screens {
    /// The panels on the desktop: where each is, and its power.
    list: Vec<(String, Power)>,
    /// Which are off, and which show the weather, on the desktop or not.
    kept: Kept,
}

impl Screens {
    /// Takes how they were left.
    pub fn set_kept(&mut self, kept: Kept) {
        self.kept = kept;
    }

    /// How they are, for next time.
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// Whether panel number `at` shows the weather, not the readings.
    pub fn shows_weather(&self, at: u8) -> bool {
        let found = self.list.get(usize::from(at));
        found.is_some_and(|(place, _)| self.kept.weather.contains(place))
    }

    /// Turns panel number `at` to its other page.
    pub fn turn_page(&mut self, at: u8) {
        if let Some((place, _)) = self.list.get(usize::from(at))
            && !self.kept.weather.remove(place)
        {
            self.kept.weather.insert(place.clone());
        }
    }

    /// Takes where the panels on the desktop are, in their order.
    pub fn set_places(&mut self, places: Vec<String>) {
        let power =
            |place: &String| Power::settled(self.kept.off.contains(place));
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
            self.kept.off.insert(place.clone());
        } else {
            self.kept.off.remove(place);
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

    use super::{Kept, Screens};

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
        next.set_kept(screens.kept().clone());
        next.set_places(places());
        assert!(!next.at(0).is_off() && next.at(1).is_off());
        next.switch(1);
        assert_eq!(next.kept(), &Kept::default());
        assert!(next.at(9).is_ready(), "none there");
    }

    #[test]
    fn each_has_its_own_page() {
        let mut screens = Screens::default();
        screens.set_places(vec!["A".to_owned(), "B".to_owned()]);
        screens.turn_page(1);
        screens.turn_page(9);
        assert!(!screens.shows_weather(0) && screens.shows_weather(1));
        let kept = serde_json::to_vec(screens.kept()).unwrap();
        assert_eq!(&Kept::read(&kept), screens.kept());
        screens.turn_page(1);
        assert_eq!(screens.kept(), &Kept::default());
        // As 0.7 wrote it.
        assert!(Kept::read(b"[\"A\"]").off.contains("A"));
        assert_eq!(Kept::read(b"?"), Kept::default());
    }
}
