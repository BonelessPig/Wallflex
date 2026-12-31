//! The TVs on the desktop. Each has its own channel, volume and power, and
//! one can be set to mirror another: then it shows the same, at the same
//! volume. The security camera is a channel on them too, while its widget
//! is on the desktop.

use std::rc::Rc;
use std::time::Duration;

use super::Action;
use super::youtube::YoutubeUi;
use crate::image::Image;
use crate::player::Shape;
use crate::source::{Channel, Source, Tunings};
use crate::tv::Tv;

/// The PC's camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Camera {
    /// There's no widget to turn it on with.
    #[default]
    Absent,
    /// It's off, as it is whenever Wallflex starts.
    Off,
    /// It may be shown.
    On,
}

/// Every TV.
#[derive(Default)]
pub struct Tvs {
    /// The ones on the desktop, monitor by monitor, by place.
    list: Vec<(String, YoutubeUi)>,
    /// The ones whose monitors have gone, in case they come back.
    away: Vec<(String, YoutubeUi)>,
    /// Stands in for one that isn't there: in previews, say.
    spare: YoutubeUi,
    /// What they were set to last time.
    tunings: Tunings,
    /// The config's channels.
    channels: Vec<Channel>,
    /// The PC's camera.
    camera: Camera,
    /// How they look.
    tv: Option<Rc<Tv>>,
    /// The one that was used last.
    last: usize,
}

impl Tvs {
    /// How many there are.
    pub fn count(&self) -> usize {
        self.list.len()
    }

    /// TV number `at`.
    pub fn at(&self, at: usize) -> &YoutubeUi {
        self.list.get(at).map_or(&self.spare, |(_, tv)| tv)
    }

    /// TV number `at`.
    pub fn at_mut(&mut self, at: usize) -> &mut YoutubeUi {
        match self.list.get_mut(at) {
            Some((_, tv)) => tv,
            None => &mut self.spare,
        }
    }

    /// Every TV on the desktop, else the one that stands in.
    fn all(&self) -> impl Iterator<Item = &YoutubeUi> {
        let spare = self.list.is_empty().then_some(&self.spare);
        self.list.iter().map(|(_, tv)| tv).chain(spare)
    }

    /// Likewise, to change them.
    fn all_mut(&mut self) -> impl Iterator<Item = &mut YoutubeUi> {
        let spare = self.list.is_empty().then_some(&mut self.spare);
        self.list.iter_mut().map(|(_, tv)| tv).chain(spare)
    }

    /// Takes where the TVs on the desktop are, in their order. One that was
    /// there before stays as it was, and one that comes back plays on.
    /// Returns the new number of each earlier one, `None` if it's gone.
    pub fn set_places(&mut self, places: Vec<String>) -> Vec<Option<usize>> {
        let moved = |(name, _): &(String, YoutubeUi)| {
            places.iter().position(|place| place == name)
        };
        let numbers: Vec<_> = self.list.iter().map(moved).collect();
        let mut known = std::mem::take(&mut self.list);
        known.append(&mut self.away);
        for place in places {
            let at = known.iter().position(|(name, _)| *name == place);
            let tv = if let Some(at) = at {
                known.remove(at).1
            } else {
                let mut tv = YoutubeUi::default();
                tv.set_tuned(self.tunings.of(&place));
                tv
            };
            self.list.push((place, tv));
        }
        for (_, tv) in &mut known {
            // Its player closes.
            if tv.is_playing() && !tv.is_mirror() {
                tv.play_later();
            } else if tv.is_playing() {
                tv.set_playing(false);
            }
            tv.wait(false);
            tv.advance_power(Duration::MAX);
        }
        self.away = known;
        self.last = numbers.get(self.last).copied().flatten().unwrap_or(0);
        self.offer_channels();
        self.set_looks();
        numbers
    }

    /// Takes what they were set to last time.
    pub fn set_tunings(&mut self, tunings: Tunings) {
        for (place, tv) in self.list.iter_mut().chain(&mut self.away) {
            tv.set_tuned(tunings.of(place));
        }
        self.spare.set_tuned(&tunings.usual);
        self.tunings = tunings;
    }

    /// What they're set to now.
    pub fn tunings(&self) -> Tunings {
        let mut now = self.tunings.clone();
        for (place, tv) in self.away.iter().chain(&self.list) {
            now.set(place, tv.tuned());
        }
        now
    }

    /// Takes the config's channels.
    pub fn set_channels(&mut self, channels: Vec<Channel>) {
        self.channels = channels;
        self.offer_channels();
    }

    /// Gives each TV its channels: the config's, then the weather, the
    /// camera, and the mirror if there's more than one TV.
    fn offer_channels(&mut self) {
        let mut channels = self.channels.clone();
        let own = [
            (Source::Weather, true),
            (Source::Camera, self.camera != Camera::Absent),
            (Source::Mirror, self.list.len() > 1),
        ];
        for (source, there) in own {
            let listed = channels.iter().any(|c| c.source == source);
            if there && !listed {
                let name = source.label();
                channels.push(Channel { name, source });
            }
        }
        for tv in self.all_mut() {
            tv.set_channels(channels.clone());
        }
    }

    /// Puts the videos in a TV, or takes them out (`None`).
    pub fn set_tv(&mut self, tv: Option<Tv>) {
        self.tv = tv.map(Rc::new);
        self.set_looks();
    }

    /// Gives every one the look they share.
    fn set_looks(&mut self) {
        let tv = self.tv.clone();
        for each in self.all_mut() {
            each.set_tv(tv.clone());
        }
    }

    /// The shape the videos are cut to.
    pub fn shape(&self) -> Shape {
        let tv = self.tv.as_ref();
        tv.map(|tv| tv.spec.shape).unwrap_or_default()
    }

    /// Notes whether there's a widget to turn the camera on with.
    pub fn set_camera_there(&mut self, there: bool) {
        let camera = match (there, self.camera) {
            (false, _) => Camera::Absent,
            (true, Camera::Absent) => Camera::Off,
            (true, now) => now,
        };
        if camera != self.camera {
            self.camera = camera;
            self.offer_channels();
        }
    }

    /// Whether the camera is on.
    pub fn camera_is_on(&self) -> bool {
        self.camera == Camera::On
    }

    /// Turns the camera on or off.
    pub fn switch_camera(&mut self) {
        self.camera = match self.camera {
            Camera::Absent => Camera::Absent,
            Camera::Off => Camera::On,
            Camera::On => Camera::Off,
        };
    }

    /// Whether TV number `at` is set to the camera while that's off.
    pub fn lacks_camera(&self, at: usize) -> bool {
        let shows = self.at(at).source() == Some(&Source::Camera);
        shows && !self.camera_is_on()
    }

    /// Whether TV number `at` has something open, or will once it's on.
    fn plays(&self, at: usize) -> bool {
        let tv = self.at(at);
        tv.is_playing() || tv.running().plays
    }

    /// The TV that number `at` shows the same as, if it's set to mirror:
    /// the last used of those that play, else of those that are on.
    pub fn leader(&self, at: usize) -> Option<usize> {
        if !self.at(at).is_mirror() {
            return None;
        }
        let others = (0..self.count()).filter(|&n| !self.at(n).is_mirror());
        others.max_by_key(|&n| {
            let on = !self.at(n).is_off();
            // The first of equals.
            (self.plays(n), on, n == self.last, std::cmp::Reverse(n))
        })
    }

    /// The TV that what's done to number `at` is for: the one it mirrors,
    /// else itself.
    pub fn acts_on(&self, at: usize) -> usize {
        self.leader(at).unwrap_or(at)
    }

    /// The TVs that mirror number `at`.
    pub fn mirrors(&self, at: usize) -> Vec<usize> {
        let same = |&n: &usize| self.leader(n) == Some(at);
        (0..self.count()).filter(same).collect()
    }

    /// Has the ones that mirror another take on what's on it.
    pub fn follow_along(&mut self) {
        for at in 0..self.count() {
            let leads = !self.mirrors(at).is_empty();
            let Some(leader) = self.leader(at) else {
                self.at_mut(at).stop_following(leads);
                continue;
            };
            let [Some(tv), Some(leader)] =
                self.list.get_disjoint_mut([at, leader]).map_or_else(
                    |_| [None, None],
                    |tvs| tvs.map(|(_, tv)| Some(tv)),
                )
            else {
                continue;
            };
            tv.follow(leader);
        }
    }

    /// The mirror button of TV number `at`: has every other TV show the
    /// same, or if they do, go back to what they were on.
    pub fn press_mirror(&mut self, at: usize) {
        if self.at(at).is_mirror() {
            self.at_mut(at).go_back();
            return;
        }
        let mirrors = self.mirrors(at);
        if !mirrors.is_empty() {
            for other in mirrors {
                self.at_mut(other).go_back();
            }
            return;
        }
        self.last = at;
        for other in (0..self.count()).filter(|&other| other != at) {
            if !self.at(other).is_mirror() {
                self.at_mut(other).go_mirror();
            }
        }
    }

    /// TV number `at` is going off while others show the same: one of them
    /// takes over, and it mirrors that from now on. Returns which.
    pub fn hand_over(&mut self, at: usize) -> Option<usize> {
        let mirrors = self.mirrors(at);
        let heir = mirrors.into_iter().find(|&n| self.at(n).is_playing())?;
        let [(_, from), (_, to)] =
            self.list.get_disjoint_mut([at, heir]).ok()?;
        to.take_over(from);
        self.last = heir;
        Some(heir)
    }

    /// The volume of TV number `at` was changed: the ones that show the
    /// same follow.
    pub fn share_volume(&mut self, at: usize) {
        let volume = self.at(at).volume();
        let leader = self.acts_on(at);
        self.at_mut(leader).share_volume(volume);
        for mirror in self.mirrors(leader) {
            self.at_mut(mirror).share_volume(volume);
        }
    }

    /// Notes that TV number `at` is being used.
    pub fn note_used(&mut self, at: usize) {
        self.last = at;
    }

    /// The TV that a record or tape player without one on its own monitor
    /// works: the last used, unless only another plays.
    pub fn current(&self) -> usize {
        let last = self.acts_on(self.last);
        if self.plays(last) {
            return last;
        }
        let playing = (0..self.count()).find(|&at| self.plays(at));
        playing.map_or(last, |at| self.acts_on(at))
    }

    /// A record that plays one was let go.
    pub fn let_go(&mut self) {
        for tv in self.all_mut() {
            tv.hold(false);
        }
    }

    /// Notes the button under the pointer, on TV number `on`. Returns
    /// whether to repaint.
    pub fn set_hover(
        &mut self,
        on: Option<usize>,
        hover: Option<&Action>,
    ) -> bool {
        let tvs = self.list.iter_mut().enumerate();
        tvs.fold(false, |changed, (at, (_, tv))| {
            let its = hover.filter(|_| on == Some(at));
            tv.set_hover(its) || changed
        })
    }

    /// Whether a dial or logo of any is moving.
    pub fn is_tuning(&self) -> bool {
        self.all().any(YoutubeUi::is_tuning)
    }

    /// Moves those along by `elapsed`; without `glides` the dials jump.
    pub fn advance_tuning(&mut self, elapsed: Duration, glides: bool) {
        for tv in self.all_mut() {
            tv.advance_tuning(elapsed, glides);
        }
    }

    /// Moves those that are turning on or off along by `elapsed`. Returns
    /// whether there's more.
    pub fn advance_power(&mut self, elapsed: Duration) -> bool {
        // Every one moves, whatever the others do.
        self.all_mut().fold(false, |more, tv| {
            let moves = tv.advance_power(elapsed);
            more || moves
        })
    }

    /// The still pictures they need, each the first time.
    pub fn wanted_images(&mut self) -> Vec<String> {
        let mut wanted: Vec<_> =
            self.all_mut().filter_map(YoutubeUi::wanted_image).collect();
        wanted.sort();
        wanted.dedup();
        wanted
    }

    /// Takes a downloaded picture if it's any one's; else gives it back.
    pub fn add_image(
        &mut self,
        url: String,
        image: Image,
    ) -> Option<(String, Image)> {
        let image = Rc::new(image);
        let mut taken = false;
        for tv in self.all_mut() {
            taken |= tv.add_image(&url, &image);
        }
        if taken {
            return None;
        }
        // Nobody else has it, so it comes back out.
        Rc::try_unwrap(image).ok().map(|image| (url, image))
    }
}

#[cfg(test)]
mod tests {
    use super::Tvs;
    use crate::source::{Channel, Source, Tunings};

    /// This many TVs, on monitors A, B and so on.
    fn tvs(count: usize) -> Tvs {
        let mut tvs = Tvs::default();
        let names = ["A", "B", "C"].iter().take(count);
        tvs.set_places(names.map(|&name| name.into()).collect());
        tvs
    }

    /// A Kick channel.
    fn kick(name: &str) -> Source {
        Source::Kick(name.into())
    }

    /// Has TV number `at` play a channel.
    fn play(tvs: &mut Tvs, at: usize, name: &str) {
        let tv = tvs.at_mut(at);
        tv.set_source(Some(kick(name)));
        tv.set_playing(true);
        tvs.note_used(at);
        tvs.follow_along();
    }

    #[test]
    fn each_has_its_own_channel_and_volume() {
        let mut tvs = tvs(2);
        play(&mut tvs, 0, "one");
        play(&mut tvs, 1, "two");
        tvs.at_mut(1).share_volume(5);
        tvs.share_volume(1);
        assert_ne!(tvs.at(0).volume(), 5);
        assert_eq!(tvs.at(0).source(), Some(&kick("one")));
        // Unplugged and back, the other way round.
        assert_eq!(tvs.set_places(vec!["A".into()]), [Some(0), None]);
        let kept = tvs.tunings();
        assert_eq!(kept.of("B").volume, 5, "kept meanwhile");
        let places = vec!["B".into(), "A".into()];
        assert_eq!(tvs.set_places(places.clone()), [Some(1)]);
        assert_eq!(tvs.at(0).source(), Some(&kick("two")));
        assert!(!tvs.at(0).is_playing() && tvs.at(1).is_playing());
        // As the next start finds them.
        let mut next = Tvs::default();
        next.set_tunings(kept);
        next.set_places(places);
        assert_eq!(next.at(0).volume(), 5);
        assert_eq!(next.at(1).source(), Some(&kick("one")));
    }

    #[test]
    fn one_can_mirror_another() {
        let mut tvs = tvs(3);
        play(&mut tvs, 0, "one");
        let own = tvs.at(1).volume();
        tvs.at_mut(0).share_volume(80);
        tvs.at_mut(1).set_source(Some(kick("two")));
        tvs.press_mirror(0);
        tvs.follow_along();
        assert_eq!(tvs.mirrors(0), [1, 2]);
        assert_eq!(tvs.at(1).volume(), 80, "the same volume");
        assert_eq!(tvs.at(1).tuned().volume, own);
        // Either's dial turns both.
        tvs.at_mut(2).share_volume(10);
        tvs.share_volume(2);
        assert_eq!([0, 1].map(|at| tvs.at(at).volume()), [10, 10]);
        // Back to what it was on.
        tvs.press_mirror(0);
        tvs.follow_along();
        assert_eq!(tvs.at(1).source(), Some(&kick("two")));
        assert_eq!(tvs.at(1).volume(), own);
        assert_eq!(tvs.acts_on(1), 1);
    }

    #[test]
    fn going_back_plays_only_what_played() {
        let mut tvs = tvs(3);
        play(&mut tvs, 1, "two");
        play(&mut tvs, 0, "one");
        tvs.press_mirror(0);
        tvs.press_mirror(0);
        assert!(tvs.at(1).is_waiting() && !tvs.at(2).is_waiting());
        assert!(!tvs.at(1).is_mirror() && tvs.at(0).is_playing());
        // One set to mirror since the last start goes to a channel.
        let name = "News".to_owned();
        let source = kick("news");
        tvs.set_channels(vec![Channel { name, source }]);
        tvs.at_mut(2).set_source(Some(Source::Mirror));
        tvs.press_mirror(2);
        assert_eq!(tvs.at(2).source(), Some(&kick("news")));
    }

    #[test]
    fn one_whose_monitor_is_back_plays_on() {
        let mut tvs = tvs(2);
        play(&mut tvs, 1, "two");
        tvs.set_places(vec!["A".into()]);
        tvs.set_places(vec!["A".into(), "B".into()]);
        assert!(tvs.at(1).is_waiting() && !tvs.at(0).is_waiting());
    }

    #[test]
    fn a_mirror_takes_over() {
        let mut tvs = tvs(2);
        play(&mut tvs, 0, "one");
        tvs.press_mirror(0);
        assert_eq!(tvs.hand_over(0), None, "it isn't showing yet");
        tvs.at_mut(1).set_playing(true);
        tvs.follow_along();
        assert_eq!(tvs.hand_over(0), Some(1));
        tvs.follow_along();
        assert!(tvs.at(0).is_mirror() && !tvs.at(0).is_playing());
        assert_eq!(tvs.at(1).source(), Some(&kick("one")));
        assert_eq!((tvs.leader(0), tvs.current()), (Some(1), 1));
    }

    #[test]
    fn the_camera_is_off_until_its_turned_on() {
        let mut tvs = tvs(1);
        tvs.switch_camera();
        assert!(!tvs.camera_is_on(), "there's none");
        tvs.set_camera_there(true);
        assert!(!tvs.camera_is_on());
        tvs.at_mut(0).set_source(Some(Source::Camera));
        assert!(tvs.lacks_camera(0));
        tvs.switch_camera();
        tvs.set_camera_there(true);
        assert!(!tvs.lacks_camera(0));
        tvs.set_camera_there(false);
        assert!(tvs.lacks_camera(0));
    }

    #[test]
    fn a_new_one_is_as_usual() {
        let mut tvs = Tvs::default();
        let mut tunings = Tunings::default();
        tunings.usual.volume = 35;
        tvs.set_tunings(tunings);
        tvs.set_places(vec!["A".into()]);
        assert_eq!(tvs.at(0).volume(), 35);
    }
}
