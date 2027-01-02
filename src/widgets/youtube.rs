//! The `YouTube` widget: the video's still picture (or the channel's
//! name) with a play button, a row of icon buttons and the channel and
//! volume dials, usually on a TV (`crate::tv`). While a
//! video plays, the player's window (`wallflex-player.exe`), cut to the
//! screen's shape, covers the picture; the rest stays, so nothing is
//! ever drawn over the video. The app acts on the clicks; this only
//! draws.

/// The list of channels to pick from.
pub(super) mod guide;
/// The buttons' icons.
mod icons;
/// Turning the TV on and off.
pub(super) mod power;
pub(super) mod remote;
/// Dragging the dials, and what moves when they're turned.
mod tuning;

use std::rc::Rc;
use std::time::Duration;

use self::icons::Icon;
use self::power::Power;
pub(super) use self::tuning::Spin;
use self::tuning::{CardTime, Drag};
use super::meter::draw_bars;
use super::visualizer::Running;
use super::weather::board::draw_channel;
use super::{Action, Align, Colors, HEAD_SIZE, INK, Pen, QUIET};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::deck::{Button, Controls, Stop, Wind};
use crate::image::Image;
use crate::logo::{Card, Logo};
use crate::player::{Command, Track, VOLUME_MAX};
use crate::skin::Spot;
use crate::source::{Channel, Place, Source, Tuned};
use crate::tv::{Buttons, Tv};
use crate::weather::Weather;

/// The video's width, in units, unless the config says otherwise.
pub const DEFAULT_WIDTH: u16 = 400;
/// Widths the config may ask for. `YouTube` wants its player at least
/// 200 pixels each way, which the smallest is at 1080p and up.
pub const WIDTH_RANGE: std::ops::RangeInclusive<u16> = 330..=1_700;
/// A video's height as a share of its width.
const ASPECT: f64 = 9.0 / 16.0;
/// Height of the button row.
const ROW_H: f64 = 24.0;
/// Half a capital's height, as a share of the text size.
const CAP_HALF: f64 = 0.36;
/// How far the buttons' text may shrink or grow to suit a TV's own
/// place for them.
const TEXT_RANGE: (f64, f64) = (0.85, 2.0);
/// Opacity of the dark strip behind the buttons, which keeps them
/// readable over a busy picture.
const STRIP: f64 = 0.6;
/// Approximate width of a capital as a share of the text size.
const CHAR_WIDTH: f64 = 0.68;
/// Room at the ends of the row, and beside its text.
const BUTTON_PAD: f64 = 8.0;
/// Opacity of the empty video area.
const EMPTY: f64 = 0.08;
/// The play button's radius.
const DISC: f64 = 24.0;
/// The play triangle's size: from its middle to each side.
const MARK: f64 = 5.5;
/// Opacity of the play button's disc at rest and under the pointer.
const DISC_ALPHA: (f64, f64) = (0.6, 0.85);
/// Shown before there's anything to play.
const HINT: &str = "SEARCH FOR SOMETHING TO WATCH";
/// Shown when the channel dial has nowhere to go.
const NO_CHANNELS: &str = "ADD CHANNELS IN THE SETTINGS";
/// The buttons for a TV without that dial.
const TURN_BUTTONS: [(Icon, Knob, Turn); 4] = [
    (Icon::Down, Knob::Channel, Turn::Down),
    (Icon::Up, Knob::Channel, Turn::Up),
    (Icon::Quieter, Knob::Volume, Turn::Down),
    (Icon::Louder, Knob::Volume, Turn::Up),
];
/// How much one step of the volume dial changes it.
const VOLUME_STEP: u8 = 5;
/// How many seconds rewind and fast forward skip.
const SKIP_SECONDS: i32 = 10;
/// How far a dial turns to each side of straight up, in degrees.
const SWEEP: f64 = 135.0;
/// Where the channel dial points when what's on isn't a channel.
const OFF_CHANNEL: f64 = -165.0;
/// A dial's pointer: from and to, as shares of the dial's radius.
const POINTER: (f64, f64) = (0.12, 0.38);
/// The middle of a dial, which is a button, as a share of its radius: the
/// channel dial's opens the guide, the volume dial's mutes.
const CAP: f64 = 0.45;
/// How solid the light on it is under the pointer.
const CAP_LIGHT: f64 = 0.3;
/// The volume that unmuting goes to when the dial was turned to nothing.
const UNMUTED: u8 = 25;
/// The pointer's width, as a share of the dial's radius.
const POINTER_WIDTH: f64 = 0.1;
/// The pointer's colour, at rest and under the mouse.
const POINTER_COLOR: (Rgb, Rgb) = (
    Rgb {
        r: 0x5a,
        g: 0x1d,
        b: 0x12,
    },
    Rgb {
        r: 0xd0,
        g: 0x35,
        b: 0x18,
    },
);
/// What glows on a TV whose bars have no colour of their own.
const LAMP: Rgb = Rgb {
    r: 0xe8,
    g: 0xb0,
    b: 0x5a,
};
/// How bright a hologram's projector is while it's off.
const PROJECTOR_OFF: f64 = 0.45;
/// How far below the play button the channel's name is.
const NAME_DROP: f64 = 28.0;
/// The channel name's size on the screen.
const NAME_SIZE: f64 = 16.0;
/// How big a new channel's logo is, from its middle to each side.
const LOGO: f64 = 34.0;
/// The size of the letter on a logo that has one, as a share of that.
const LOGO_LETTER: f64 = 1.1;
/// How dark a still picture gets behind a logo.
const LOGO_BACKING: f64 = 0.6;

/// Something that can be turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    /// Goes through the channels.
    Channel,
    /// Sets the volume.
    Volume,
}

/// Which way it's turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// To the previous channel, or quieter.
    Down,
    /// To the next channel, or louder.
    Up,
}

/// Whether a video is open in the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Video {
    /// None is.
    #[default]
    None,
    /// None is yet: it plays as soon as the TV is on.
    Waiting,
    /// One is.
    Open,
}

/// Whether the player is on one of `YouTube`'s own websites, to choose
/// what to watch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Shelf {
    /// It isn't, or it went straight to one video.
    #[default]
    None,
    /// Results or suggestions are showing.
    Open,
    /// A video chosen there is playing.
    Picked,
    /// `YouTube` TV's streams are showing.
    Streams,
    /// One of them, at this address, is playing.
    Stream(String),
}

/// What the button for `action` does, in words.
fn name(action: &Action) -> Option<&'static str> {
    Some(match action {
        Action::YoutubePaste => "PLAY COPIED LINK",
        Action::YoutubeSearch => "SEARCH",
        Action::YoutubeBrowse => "BROWSE YOUTUBE",
        Action::YoutubeBack => "BACK",
        Action::YoutubeClose => "STOP",
        Action::YoutubeSignIn => "SIGN IN",
        Action::YoutubeMirror => "MIRROR ALL TVS",
        Action::YoutubeGuide => "CHANNEL GUIDE",
        Action::YoutubeRemote => "REMOTE CONTROL",
        Action::YoutubeMute => "MUTE",
        _ => return None,
    })
}

/// What a press of a player's button does to the TV.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// Turns it on, to play what it's set to.
    TurnOn,
    /// Plays what it's set to.
    Play,
    /// Tells the player to do this.
    Tell(Command),
    /// Stops it.
    Stop,
    /// Nothing: it already does that.
    Nothing,
}

/// Whether a TV shows the same as another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Link {
    /// It doesn't.
    #[default]
    Alone,
    /// Another shows what this one does.
    Leads,
    /// It shows what another does, which is this.
    Follows(Option<Source>),
}

/// One TV's state.
#[derive(Default)]
pub struct YoutubeUi {
    /// What the play button plays.
    source: Option<Source>,
    /// The channel dial's channels.
    channels: Vec<Channel>,
    /// The volume, 0 to [`VOLUME_MAX`]; the other TV's while it shows the
    /// same as that.
    volume: u8,
    /// Its own volume meanwhile.
    own_volume: Option<u8>,
    /// While it's muted, which leaves `volume` at 0: what it was.
    unmuted: Option<u8>,
    /// Whether it shows the same as another.
    link: Link,
    /// What it was set to before it was set to show the same, and whether
    /// it played.
    before: (Option<Source>, bool),
    /// The still picture and its address.
    picture: Option<(String, Rc<Image>)>,
    /// The picture address last asked for.
    asked: Option<String>,
    /// Whether a video is open in the player.
    player: Video,
    /// How far along it is.
    track: Track,
    /// It was playing and has stopped, though it's still open.
    paused: bool,
    /// Which way it's winding, as [`Command::Wind`] says.
    winding: i32,
    /// A record that plays it is held still, so its pausing doesn't
    /// count.
    held: bool,
    /// Whether videos to choose from are showing.
    shelf: Shelf,
    /// What went wrong with the last click.
    note: Option<&'static str>,
    /// The button under the pointer.
    hover: Option<Action>,
    /// The TV round the video.
    tv: Option<Rc<Tv>>,
    /// Whether it's on, if it has a power button.
    power: Power,
    /// It only goes off once the player, which covers its screen, has
    /// closed.
    waits: bool,
    /// The dial being dragged.
    drag: Option<Drag>,
    /// Where its remote is, if it has one.
    remote_at: remote::Place,
    /// Where the channel and volume dials' pointers are, in degrees, on
    /// their way to where they're set.
    shown: (f64, f64),
    /// How much longer a new channel's logo shows on the still screen.
    card: CardTime,
}

impl YoutubeUi {
    /// Changes what the play button plays.
    pub fn set_source(&mut self, source: Option<Source>) {
        self.source = source;
        self.note = None;
        self.shelf = Shelf::None;
        self.card = CardTime::default();
        self.forget_track();
    }

    /// The player went to `YouTube`'s website, to choose a video.
    pub fn open_shelf(&mut self) {
        self.shelf = Shelf::Open;
    }

    /// The player's website went to `place`. Returns whether something
    /// else is on now.
    pub fn arrive(&mut self, place: Place) -> bool {
        let next = match place {
            Place::Video(next) => return self.arrive_at(next),
            Place::Shelf => Shelf::Open,
            Place::Streams => Shelf::Streams,
            Place::Stream(address) => Shelf::Stream(address),
        };
        if !matches!(next, Shelf::Stream(_)) {
            self.forget_track();
        }
        // The channel stays what it was: next time, it starts with the
        // choice again.
        self.shelf = next;
        false
    }

    /// The player's website went to the page of the video `next`. Returns
    /// whether that's something else than what was on.
    fn arrive_at(&mut self, next: Source) -> bool {
        if self.shelf == Shelf::Open {
            self.shelf = Shelf::Picked;
        }
        if self.source.as_ref().is_some_and(|on| on.is_same(&next)) {
            return false;
        }
        self.source = Some(next);
        self.note = None;
        self.forget_track();
        true
    }

    /// The colour of what glows on the TV: its buttons, and the search
    /// box's highlights.
    pub fn accent(&self) -> Rgb {
        let own = self.tv.as_ref().map(|tv| tv.spec.meter.color);
        own.map_or(INK, |own| own.unwrap_or(LAMP))
    }

    /// What the play button plays.
    pub fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    /// Sets what plays, the volume and whether it's on.
    pub fn set_tuned(&mut self, tuned: &Tuned) {
        self.volume = tuned.volume;
        self.unmuted = None;
        self.own_volume = None;
        self.power = Power::settled(tuned.off);
        self.set_source(tuned.source.clone());
        self.settle_dials();
    }

    /// What plays, the volume and whether it's on.
    pub fn tuned(&self) -> Tuned {
        Tuned {
            source: self.source.clone(),
            // It isn't muted any more next time.
            volume: self.own_volume.or(self.unmuted).unwrap_or(self.volume),
            off: self.power.is_off(),
        }
    }

    /// The volume it plays at.
    pub fn volume(&self) -> u8 {
        self.volume
    }

    /// Whether it's set to show what another TV does.
    pub fn is_mirror(&self) -> bool {
        self.source == Some(Source::Mirror)
    }

    /// Sets it to show what another TV does, until [`Self::go_back`].
    pub fn go_mirror(&mut self) {
        let played = self.player != Video::None;
        self.before = (self.source.take(), played);
        self.set_source(Some(Source::Mirror));
    }

    /// Sets it back to what it was on before, or its first channel if
    /// that's not known. It [waits](Self::is_waiting) if it played then.
    pub fn go_back(&mut self) {
        let (before, played) = std::mem::take(&mut self.before);
        let mut own = self.channels.iter().map(|c| &c.source);
        let first = own.find(|&source| *source != Source::Mirror).cloned();
        self.set_source(before.or(first));
        if played {
            self.play_later();
        } else {
            self.set_playing(false);
        }
    }

    /// Takes over from `other`, whose player closes: it was showing the
    /// same all along.
    pub fn take_over(&mut self, other: &mut Self) {
        self.source = other.source.replace(Source::Mirror);
        self.before = (None, false);
        self.own_volume = None;
        self.unmuted = other.unmuted;
        self.track = other.track;
        self.paused = other.paused;
        self.shelf = std::mem::take(&mut other.shelf);
        other.set_playing(false);
    }

    /// Shows the same as `leader`, volume included.
    pub fn follow(&mut self, leader: &Self) {
        self.link = Link::Follows(leader.source.clone());
        if self.own_volume.is_none() {
            let own = self.unmuted.take().unwrap_or(self.volume);
            self.own_volume = Some(own);
        }
        self.volume = leader.volume;
    }

    /// Shows its own, which others do too if it `leads`.
    pub fn stop_following(&mut self, leads: bool) {
        self.link = if leads { Link::Leads } else { Link::Alone };
        if let Some(own) = self.own_volume.take() {
            self.volume = own;
        }
    }

    /// Sets the volume, as the other TV that shows the same was.
    pub fn share_volume(&mut self, volume: u8) {
        self.change_volume(volume);
    }

    /// Changes the volume, which unmutes it. Returns whether it's new.
    fn change_volume(&mut self, volume: u8) -> bool {
        if volume > 0 {
            self.unmuted = None;
        }
        std::mem::replace(&mut self.volume, volume) != volume
    }

    /// Mutes it, or goes back to the volume it had.
    pub fn switch_mute(&mut self) {
        if self.volume > 0 {
            self.unmuted = Some(self.volume);
            self.volume = 0;
        } else {
            self.volume = self.unmuted.take().unwrap_or(UNMUTED);
        }
    }

    /// What's on its screen: another TV's, if it shows the same.
    fn on_screen(&self) -> Option<&Source> {
        match &self.link {
            Link::Follows(source) => source.as_ref(),
            _ => self.source.as_ref(),
        }
    }

    /// Whether it's set to the weather channel.
    pub fn is_weather(&self) -> bool {
        self.on_screen() == Some(&Source::Weather)
    }

    /// Whether the weather can be seen on it.
    pub fn shows_weather(&self) -> bool {
        self.is_weather() && !self.is_playing() && !self.is_off()
    }

    /// The address the TVs that mirror it are to show. While a video is
    /// being chosen, only the TV it's chosen on shows that.
    pub fn mirrored_address(&self) -> Option<String> {
        if !self.is_playing() || self.is_choosing() {
            return None;
        }
        if let Shelf::Stream(address) = &self.shelf {
            return Some(address.clone());
        }
        self.source.as_ref().map(Source::play_url)
    }

    /// Whether what to watch is still to be chosen.
    fn is_choosing(&self) -> bool {
        matches!(self.shelf, Shelf::Open | Shelf::Streams)
    }

    /// Whether going back is to its channel's own choice of streams.
    pub fn is_on_stream(&self) -> bool {
        matches!(self.shelf, Shelf::Stream(_))
    }

    /// Its power; one without a power button is always on.
    fn power(&self) -> Power {
        let button = self.tv.as_ref().is_some_and(|tv| tv.spec.has_power());
        if button { self.power } else { Power::default() }
    }

    /// Whether it's off, or on its way there.
    pub fn is_off(&self) -> bool {
        self.power().is_off()
    }

    /// Whether it's on, and has finished turning on.
    pub fn is_ready(&self) -> bool {
        self.power().is_ready()
    }

    /// Whether it's turning on or off.
    pub fn is_switching(&self) -> bool {
        self.power().is_moving()
    }

    /// Starts turning it on or off.
    pub fn switch_power(&mut self) {
        self.power.switch();
        self.waits = false;
        self.note = None;
        self.drag = None;
        self.card = CardTime::default();
    }

    /// Has turning it off wait for its player to close, or not any more.
    pub fn wait(&mut self, waits: bool) {
        self.waits = waits;
    }

    /// Moves its turning on or off along by `elapsed`. Returns whether
    /// there's more.
    pub fn advance_power(&mut self, elapsed: Duration) -> bool {
        !self.waits && self.power.advance(elapsed)
    }

    /// The part that changes while it turns on or off, in the
    /// widget's units.
    pub fn power_area(&self, width: u16) -> Area {
        let frame = self.frame(width);
        frame.line.map_or(frame.video, |line| Area {
            y1: line,
            ..frame.set
        })
    }

    /// Where bars move with the sound now, in the widget's units.
    pub fn bars_area(&self, width: u16) -> Option<Area> {
        let tv = self.tv.as_ref()?;
        tv.spec.bars(width).filter(|_| self.is_ready())
    }

    /// Notes how far along the video is.
    pub fn set_track(&mut self, track: Track) {
        if self.is_playing() && !self.held {
            if self.track.playing && !track.playing {
                self.winding = 0;
            }
            self.paused = !track.playing && (self.paused || self.track.playing);
            self.track = track;
        }
    }

    /// Forgets how far along the last video was.
    fn forget_track(&mut self) {
        self.track = Track::default();
        self.paused = false;
        self.winding = 0;
        self.held = false;
    }

    /// Whether it shows a music service's website with nothing playing.
    fn is_idle(&self) -> bool {
        let music = self.source.as_ref().is_some_and(Source::is_music);
        music && self.is_playing() && !self.track.playing
    }

    /// What it's doing, as the players' buttons show it.
    pub fn running(&self) -> Running {
        let waits = self.is_choosing() || self.paused || self.is_idle();
        let plays = self.is_playing() && !waits;
        Running {
            plays: plays || (self.is_waiting() && !self.is_off()),
            winding: self.winding,
        }
    }

    /// The record that plays it is held, or was let go.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// Rewinds, or goes `forward`, as `wind` says.
    fn wind(&mut self, forward: bool, wind: Wind) -> Press {
        if !self.is_playing() || self.is_choosing() {
            return Press::Nothing;
        }
        let way = if forward { 1 } else { -1 };
        Press::Tell(match wind {
            Wind::Skip => Command::Skip(SKIP_SECONDS.saturating_mul(way)),
            Wind::Video => {
                self.winding = 0;
                Command::Step(way)
            }
            Wind::Fast => {
                // Pressing it again lets it out.
                self.winding = if self.winding == way { 0 } else { way };
                Command::Wind(self.winding)
            }
        })
    }

    /// What a player's `button` should do to it now.
    /// `controls` is what they're set to do.
    pub fn press(&mut self, button: Button, controls: Controls) -> Press {
        let Controls { wind, stop, .. } = controls;
        let stops = match button {
            Button::Eject => return Press::Nothing,
            Button::Rewind => return self.wind(false, wind),
            Button::Forward => return self.wind(true, wind),
            Button::Play => false,
            Button::Stop => true,
            // One that's still turning on is on its way to playing.
            Button::PlayStop => {
                let plays = self.is_playing() || !self.is_ready();
                plays && !self.paused && !self.is_idle() && !self.is_off()
            }
        };
        if self.is_off() {
            if stops {
                return Press::Nothing;
            }
            self.player = Video::Waiting;
            Press::TurnOn
        } else if stops {
            self.stop(stop)
        } else if !self.is_ready() {
            // It plays once it's on.
            Press::Nothing
        } else if !self.is_playing() || self.is_choosing() {
            Press::Play
        } else if self.paused || self.winding != 0 || self.is_idle() {
            self.winding = 0;
            // The player will say so in a moment.
            self.paused = false;
            self.track.playing = true;
            Press::Tell(Command::Resume)
        } else {
            Press::Nothing
        }
    }

    /// Stops what's on, as `stop` says.
    fn stop(&mut self, stop: Stop) -> Press {
        // There's only something to pause once it has started.
        let started = self.is_playing() && !self.is_choosing();
        if stop == Stop::Close || !started {
            return Press::Stop;
        }
        if self.paused {
            return Press::Nothing;
        }
        if !self.track.playing {
            return Press::Stop;
        }
        self.paused = true;
        self.winding = 0;
        Press::Tell(Command::Pause)
    }

    /// Whether it plays as soon as it's on.
    pub fn is_waiting(&self) -> bool {
        self.player == Video::Waiting
    }

    /// Has it play as soon as it's on (again).
    pub fn play_later(&mut self) {
        self.set_playing(false);
        self.player = Video::Waiting;
    }

    /// How far along the video is.
    pub fn track(&self) -> Track {
        self.track
    }

    /// The volume was changed on the website itself. Returns whether it's
    /// new.
    pub fn set_volume(&mut self, percent: u8) -> bool {
        self.change_volume(percent.min(VOLUME_MAX))
    }

    /// Whether a video is open.
    pub fn is_playing(&self) -> bool {
        self.player == Video::Open
    }

    /// Changes the channel dial's channels.
    pub fn set_channels(&mut self, channels: Vec<Channel>) {
        self.channels = channels;
        self.drag = None;
        self.settle_dials();
    }

    /// Points the dials where they're set, at once.
    fn settle_dials(&mut self) {
        self.shown = (self.angle(Knob::Channel), self.angle(Knob::Volume));
    }

    /// Takes hold of a dial with the mouse. Returns whether there's one
    /// to turn.
    pub fn grab(&mut self, knob: Knob) -> bool {
        let dials = self.tv.as_ref().map(|tv| tv.spec.dials(DEFAULT_WIDTH));
        let there = dials.is_some_and(|(channel, volume)| match knob {
            Knob::Channel => channel.is_some(),
            Knob::Volume => volume.is_some(),
        });
        if !there {
            return false;
        }
        if knob == Knob::Channel && self.channels.is_empty() {
            self.note = Some(NO_CHANNELS);
            return false;
        }
        self.note = None;
        self.drag = Some(Drag::new(knob, self.angle(knob)));
        true
    }

    /// The mouse holding a dial is at `offset` from its middle, in
    /// pixels. The volume follows step by step; the channel only shows
    /// which it would be. Returns whether either changed.
    pub fn drag(&mut self, offset: (f64, f64)) -> bool {
        let Some(drag) = &mut self.drag else {
            return false;
        };
        let turned = drag.turn(offset);
        match drag.knob {
            Knob::Volume => {
                let steps = (0..=VOLUME_MAX).step_by(VOLUME_STEP.into());
                let share = |v: u8| f64::from(v) / f64::from(VOLUME_MAX);
                let volume = nearest(steps, turned, share);
                let volume = volume.unwrap_or(self.volume);
                self.change_volume(volume)
            }
            Knob::Channel => {
                let count = self.channels.len();
                let share = |at| channel_share(at, count);
                let channel = nearest(0..count, turned, share);
                std::mem::replace(&mut drag.channel, channel) != channel
            }
        }
    }

    /// Lets go of the dial. Returns which it was if it's set to
    /// something else now.
    pub fn release(&mut self) -> Option<Knob> {
        let drag = self.drag.take()?;
        let changed = match (drag.knob, drag.channel) {
            (Knob::Volume, _) => true,
            (Knob::Channel, Some(at)) => {
                self.tuned_channel() != Some(at) && self.change_channel(at)
            }
            (Knob::Channel, None) => false,
        };
        changed.then_some(drag.knob)
    }

    /// Whether a dial's pointer or a new channel's logo is still moving.
    pub fn is_tuning(&self) -> bool {
        let there = |shown: f64, knob| (shown - self.angle(knob)).abs() <= 0.0;
        self.card.is_on()
            || !there(self.shown.0, Knob::Channel)
            || !there(self.shown.1, Knob::Volume)
    }

    /// Moves the dials' pointers and the logo along by `elapsed`;
    /// without `glides` the pointers jump.
    pub fn advance_tuning(&mut self, elapsed: Duration, glides: bool) {
        self.card.advance(elapsed);
        if glides {
            let to =
                |shown, knob| tuning::glide(shown, self.angle(knob), elapsed);
            self.shown = (
                to(self.shown.0, Knob::Channel),
                to(self.shown.1, Knob::Volume),
            );
        } else {
            self.settle_dials();
        }
    }

    /// The parts that move while [`Self::is_tuning`], in the widget's
    /// units.
    pub fn tuning_areas(&self, width: u16) -> Vec<Area> {
        let frame = self.frame(width);
        let screen = self.card.is_on().then_some(frame.video);
        let dials = [frame.dials.0, frame.dials.1];
        let dials = dials.into_iter().flatten().map(square);
        screen.into_iter().chain(dials).collect()
    }

    /// What the video player shows for the channel that's on.
    pub fn card(&self) -> Option<Card> {
        let channel = self.channels.get(self.tuned_channel()?)?;
        Some(channel.card(self.station()?))
    }

    /// Changes to channel `at`, counting from 0. Returns whether
    /// something else is on now.
    fn change_channel(&mut self, at: usize) -> bool {
        let Some(channel) = self.channels.get(at) else {
            self.note = Some(NO_CHANNELS);
            return false;
        };
        let source = Some(channel.source.clone());
        let away = self.shelf != Shelf::None;
        let changed = away || source != self.source;
        if source != Some(Source::Mirror) {
            self.set_source(source);
        } else if changed {
            self.go_mirror();
        }
        // While something plays, the player covers the screen and shows
        // it instead.
        if changed && !self.is_playing() {
            self.card = CardTime::start();
        }
        changed
    }

    /// Turns a dial `steps` steps. The channels go round; the volume
    /// stops at its ends. Returns whether it changed anything.
    pub fn turn(&mut self, knob: Knob, turn: Turn, steps: u8) -> bool {
        match knob {
            Knob::Volume => {
                let by = VOLUME_STEP.saturating_mul(steps);
                // Muted, it carries on from what it was.
                let from = self.unmuted.unwrap_or(self.volume);
                self.change_volume(match turn {
                    Turn::Down => from.saturating_sub(by),
                    Turn::Up => from.saturating_add(by).min(VOLUME_MAX),
                })
            }
            Knob::Channel => {
                // One channel at a time, however fast it's turned: each
                // is a page to load.
                let last = self.channels.len().saturating_sub(1);
                let next = match (self.tuned_channel(), turn) {
                    (None, Turn::Up) => 0,
                    (None | Some(0), Turn::Down) => last,
                    (Some(at), Turn::Down) => at.saturating_sub(1),
                    (Some(at), Turn::Up) if at >= last => 0,
                    (Some(at), Turn::Up) => at.saturating_add(1),
                };
                self.change_channel(next)
            }
        }
    }

    /// The channel that's `YouTube` itself, if there's one. Every video
    /// that isn't a channel of its own is on it.
    fn youtube_channel(&self) -> Option<usize> {
        self.channels.iter().position(|c| c.source.is_youtube())
    }

    /// Which channel is on, counting from 0.
    fn tuned_channel(&self) -> Option<usize> {
        let is_on = |c: &Channel| Some(&c.source) == self.source.as_ref();
        let own = self.channels.iter().position(is_on);
        if matches!(self.shelf, Shelf::Open | Shelf::Picked) {
            return self.youtube_channel().or(own);
        }
        let is_video = matches!(self.source, Some(Source::Youtube(_)));
        own.or_else(|| self.youtube_channel().filter(|_| is_video))
    }

    /// What's on, in words: `CH 2 NEWS`.
    fn station(&self) -> Option<String> {
        if self.shelf == Shelf::Open && self.youtube_channel().is_none() {
            return Some("YOUTUBE".to_owned());
        }
        let channel = self.tuned_channel().and_then(|at| self.name_of(at));
        channel.or_else(|| Some(self.source.as_ref()?.label().to_uppercase()))
    }

    /// Channel `at`, counting from 0, in words.
    fn name_of(&self, at: usize) -> Option<String> {
        let name = self.channels.get(at)?.name.to_uppercase();
        Some(format!("CH {} {name}", at.saturating_add(1)))
    }

    /// Notes whether a video is open.
    pub fn set_playing(&mut self, playing: bool) {
        self.player = if playing { Video::Open } else { Video::None };
        self.forget_track();
        self.shelf = Shelf::None;
        self.card = CardTime::default();
    }

    /// Shows a problem next to the buttons (`None` clears it).
    pub fn set_note(&mut self, note: Option<&'static str>) {
        self.note = note;
    }

    /// Notes the button under the pointer. Returns whether to repaint.
    pub fn set_hover(&mut self, hover: Option<&Action>) -> bool {
        let hover = hover
            .filter(|action| {
                matches!(
                    action,
                    Action::YoutubePlay
                        | Action::YoutubePower
                        | Action::YoutubeTurn(..)
                ) || name(action).is_some()
            })
            .cloned();
        let changed = hover != self.hover;
        if changed && self.note == Some(NO_CHANNELS) {
            self.note = None;
        }
        self.hover = hover;
        changed
    }

    /// The still picture's address, the first time it's needed.
    pub fn wanted_image(&mut self) -> Option<String> {
        let url = self.on_screen()?.thumbnail_url()?;
        if self.asked.as_ref() == Some(&url) {
            return None;
        }
        self.asked = Some(url.clone());
        Some(url)
    }

    /// Takes a downloaded picture if it's this TV's. Returns whether it
    /// is.
    pub fn add_image(&mut self, url: &str, image: &Rc<Image>) -> bool {
        let wanted = self.asked.as_deref() == Some(url);
        if wanted {
            self.picture = Some((url.to_owned(), Rc::clone(image)));
        }
        wanted
    }

    /// Puts the video in a TV, or takes it out (`None`).
    pub fn set_tv(&mut self, tv: Option<Rc<Tv>>) {
        self.tv = tv;
    }

    /// The widget's size in design units, for a video `width` wide.
    pub fn size(&self, width: u16) -> (f64, f64) {
        let frame = self.frame(width);
        (frame.set.x1, frame.set.y1.max(frame.row.y1))
    }

    /// Where the video goes, in the widget's units.
    pub fn video_area(&self, width: u16) -> Area {
        self.frame(width).video
    }

    /// The parts that change with the button under the pointer: the
    /// play button, the row, the dials and the power button, in the
    /// widget's units.
    pub fn highlight_areas(&self, width: u16) -> Vec<Area> {
        let frame = self.frame(width);
        let (x, y) = middle(frame.video);
        let play = Area {
            x0: x - DISC,
            y0: y - DISC,
            x1: x + DISC,
            y1: y + DISC,
        };
        let dials = [frame.dials.0, frame.dials.1, frame.power];
        let dials = dials.into_iter().flatten().map(square);
        let mut areas = vec![play, frame.row];
        areas.extend(dials.chain(frame.remote));
        areas
    }

    /// Where everything goes, in the widget's units.
    fn frame(&self, width: u16) -> Frame {
        let (set, video, controls) = if let Some(tv) = &self.tv {
            let (x1, y1) = tv.spec.units(width);
            let set = Area {
                x0: 0.0,
                y0: 0.0,
                x1,
                y1,
            };
            (set, tv.spec.screen(width), tv.spec.controls(width))
        } else {
            let video = plain_video(width);
            (video, video, None)
        };
        let below = Area {
            y0: set.y1,
            y1: set.y1 + ROW_H,
            ..set
        };
        Frame {
            set,
            video,
            row: controls.unwrap_or(below),
            strip: controls.is_none(),
            dials: self
                .tv
                .as_ref()
                .map_or((None, None), |tv| tv.spec.dials(width)),
            remote: self.tv.as_ref().and_then(|tv| tv.spec.remote(width)),
            power: self.tv.as_ref().and_then(|tv| tv.spec.power(width)),
            line: self.tv.as_ref().and_then(|tv| tv.spec.folds_into(width)),
        }
    }

    /// Draws it, for a video `width` units wide. `levels` is how loud
    /// each band of the sound is, for a TV with bars; `weather` is the
    /// weather, and whether times have AM and PM.
    pub(super) fn draw(
        &self,
        pen: &mut Pen<'_, '_>,
        width: u16,
        levels: &[f64],
        weather: (&Weather, bool),
    ) {
        let frame = self.frame(width);
        let power = self.power();
        if let Some(tv) = &self.tv {
            self.draw_tv(pen, tv, &frame, power);
        } else if self.is_weather() {
            draw_channel(pen, frame.video, weather, false);
        } else {
            // An empty area shows as a faint box.
            let (color, alpha) = (INK, EMPTY);
            pen.fill(frame.video, Paint { color, alpha });
            if let Some(image) = self.still() {
                pen.image_area(widescreen(frame.video), image);
            }
        }
        if power.is_ready() {
            if let Some(tv) = self.tv.as_ref().filter(|_| self.is_weather()) {
                let glows = tv.spec.backing < 1.0;
                draw_channel(pen, frame.video, weather, glows);
                // The screen's edges and glare are over it.
                if !glows {
                    pen.image_area(frame.set, &tv.image);
                }
            }
            self.draw_buttons(pen, &frame);
        }
        if let Some(tv) = &self.tv
            && let Some(area) = self.bars_area(width)
        {
            draw_bars(pen, area, tv.spec.meter, levels);
        }
        // A hologram's dials are gone while it's off.
        if power.is_ready() || frame.line.is_none() {
            let dials = [
                (frame.dials.0, Knob::Channel),
                (frame.dials.1, Knob::Volume),
            ];
            for (dial, knob) in dials {
                if let Some(dial) = dial {
                    self.draw_dial(pen, dial, knob, power.is_ready());
                }
            }
        }
        if let Some(remote) = frame.remote {
            if self.remote_at == remote::Place::Base {
                let hovered = self.hover == Some(Action::YoutubeRemote);
                pen.colors = self.colors();
                remote::draw_lying(pen, remote, self.gel(), hovered);
            }
            // Also while the TV is off: the remote turns it on.
            pen.hit(remote, Action::YoutubeRemote);
        }
        if let Some(button) = frame.power {
            let color = self.pointer(self.hover == Some(Action::YoutubePower));
            power::draw_sign(pen, button, Paint { color, alpha: 1.0 });
            pen.hit(square(button), Action::YoutubePower);
        }
    }

    /// Draws the TV and what's on its screen, however far off it is.
    fn draw_tv(
        &self,
        pen: &mut Pen<'_, '_>,
        tv: &Tv,
        frame: &Frame,
        power: Power,
    ) {
        let set = frame.set;
        let gone = power.gone();
        // The screen is black behind the picture (or partly, for a
        // hologram).
        let backing = Paint {
            color: Rgb::BLACK,
            alpha: tv.spec.backing,
        };
        let picture = widescreen(frame.video);
        let Some(line) = frame.line else {
            pen.fill(frame.video, backing);
            power::draw_tube(pen, picture, self.still(), gone);
            pen.image_area(set, &tv.image);
            return;
        };
        let at = |area| power::folded(area, set, line, gone);
        if gone < 1.0 {
            pen.fill(at(frame.video), backing);
            if let Some(image) = self.still() {
                pen.image_area(at(picture), image);
            }
        }
        if power.is_ready() {
            pen.image_area(set, &tv.image);
            return;
        }
        let share = line / set.y1;
        if gone < 1.0 {
            let pane = Area { y1: line, ..set };
            pen.image_rows(at(pane), &tv.image, (0.0, share), 1.0);
        }
        let base = Area { y0: line, ..set };
        // It stays lit until the hologram is gone; the frames in between
        // don't repaint it.
        let dark = power.is_off() && !power.is_moving();
        let light = if dark { PROJECTOR_OFF } else { 1.0 };
        pen.image_rows(base, &tv.image, (share, 1.0), light);
    }

    /// The colour of the dials' pointers and the power sign.
    fn pointer(&self, hovered: bool) -> Rgb {
        let own = self.tv.as_ref().and_then(|tv| tv.spec.pointer);
        let (rest, lit) = own.map_or(POINTER_COLOR, |own| (own, INK));
        if hovered { lit } else { rest }
    }

    /// Draws the play button and the row, while the TV is on.
    fn draw_buttons(&self, pen: &mut Pen<'_, '_>, frame: &Frame) {
        let video = frame.video;
        let middle = middle(video);
        if self.is_weather() {
            // There's nothing to start: it's on already.
            if self.card.is_on() {
                self.draw_logo(pen, video, self.card.alpha());
            }
        } else if self.source.is_some() {
            // A new channel's logo turns into the play button.
            let logo = self.card.alpha();
            let button = 1.0 - logo;
            let hovered = self.hover == Some(Action::YoutubePlay);
            let alpha = if hovered { DISC_ALPHA.1 } else { DISC_ALPHA.0 };
            pen.circle(middle, DISC, Rgb::BLACK, alpha * button);
            pen.play_mark(middle, MARK, button);
            pen.hit(video, Action::YoutubePlay);
            let named = if self.still().is_none() { 1.0 } else { logo };
            if self.card.is_on() {
                self.draw_logo(pen, video, logo);
            }
            if named > 0.0
                && let Some(station) = self.station()
            {
                let at = (middle.0, middle.1 + DISC + NAME_DROP);
                let text = fit(&station, NAME_SIZE, video.x1 - video.x0);
                pen.text(at, NAME_SIZE, named, Align::Center, &text);
            }
        } else {
            pen.text(middle, HEAD_SIZE, QUIET, Align::Center, HINT);
        }
        if frame.strip {
            pen.fill(
                frame.row,
                Paint {
                    color: Rgb::BLACK,
                    alpha: STRIP,
                },
            );
        }
        self.draw_row(pen, frame);
    }

    /// Draws the logo of the channel that's on in the middle of `video`.
    fn draw_logo(&self, pen: &mut Pen<'_, '_>, video: Area, alpha: f64) {
        let Some(Card { logo, .. }) = self.card() else {
            return;
        };
        if self.still().is_some() || self.is_weather() {
            let (color, alpha) = (Rgb::BLACK, LOGO_BACKING * alpha);
            pen.fill(widescreen(video), Paint { color, alpha });
        }
        draw_mark(pen, logo, middle(video), LOGO, alpha);
    }

    /// How far a dial is turned, in degrees clockwise from straight up.
    fn angle(&self, knob: Knob) -> f64 {
        let share = match knob {
            Knob::Volume => f64::from(self.volume) / f64::from(VOLUME_MAX),
            Knob::Channel => {
                let held = self.drag.and_then(|drag| drag.channel);
                let Some(at) = held.or_else(|| self.tuned_channel()) else {
                    return OFF_CHANNEL;
                };
                channel_share(at, self.channels.len())
            }
        };
        (share * 2.0 - 1.0) * SWEEP
    }

    /// A dial's pointer (the TV's picture has the rest), and its halves
    /// to click while the TV is on: left for down, right for up.
    fn draw_dial(
        &self,
        pen: &mut Pen<'_, '_>,
        dial: Spot,
        knob: Knob,
        turns: bool,
    ) {
        let (x, y) = dial.centre;
        let shown = match knob {
            Knob::Channel => self.shown.0,
            Knob::Volume => self.shown.1,
        };
        let (sin, cos) = shown.to_radians().sin_cos();
        let at = |share: f64| {
            let reach = dial.radius * share;
            (x + sin * reach, y - cos * reach)
        };
        let hovered = matches!(
            self.hover,
            Some(Action::YoutubeTurn(over, _)) if over == knob
        ) || self.drag.is_some_and(|drag| drag.knob == knob);
        let color = self.pointer(hovered);
        pen.line_width(
            &[at(POINTER.0), at(POINTER.1)],
            dial.radius * POINTER_WIDTH,
            Paint { color, alpha: 1.0 },
        );
        if !turns {
            return;
        }
        let whole = square(dial);
        let left = Area { x1: x, ..whole };
        let right = Area { x0: x, ..whole };
        pen.hit(left, Action::YoutubeTurn(knob, Turn::Down));
        pen.hit(right, Action::YoutubeTurn(knob, Turn::Up));
        // On top of the halves.
        let cap = Spot {
            radius: dial.radius * CAP,
            ..dial
        };
        let action = match knob {
            Knob::Channel => Action::YoutubeGuide,
            Knob::Volume => Action::YoutubeMute,
        };
        if self.hover.as_ref() == Some(&action) {
            pen.circle(cap.centre, cap.radius, INK, CAP_LIGHT);
        }
        pen.hit(square(cap), action);
    }

    /// The current video's still picture, once it's here.
    fn still(&self) -> Option<&Image> {
        let url = self.on_screen()?.thumbnail_url()?;
        let (of, image) = self.picture.as_ref()?;
        (*of == url).then_some(image.as_ref())
    }

    /// The buttons, and between them any note, what's under the pointer,
    /// or what's on. With a remote there's only the text.
    fn draw_row(&self, pen: &mut Pen<'_, '_>, frame: &Frame) {
        let row = frame.row;
        let height = row.y1 - row.y0;
        let (mut x, mut end) =
            (row.x0 + BUTTON_PAD / 2.0, row.x1 - BUTTON_PAD / 2.0);
        if frame.remote.is_none() {
            let wide = icons::width(height);
            for (icon, action) in self.left_buttons(frame) {
                let x1 = x + wide;
                self.button(pen, Area { x0: x, x1, ..row }, icon, action);
                x = x1;
            }
            if let Some((icon, action)) = self.last_button() {
                let x0 = end - wide;
                self.button(pen, Area { x0, x1: end, ..row }, icon, action);
                end = x0;
            }
        }
        if let Some(text) = self.row_text() {
            let size =
                (height / ROW_H).clamp(TEXT_RANGE.0, TEXT_RANGE.1) * HEAD_SIZE;
            let x = x + BUTTON_PAD;
            let text = fit(&text, size, end - BUTTON_PAD - x);
            let alpha = if self.note.is_some() { 1.0 } else { QUIET };
            let baseline = baseline(row, size);
            pen.text((x, baseline), size, alpha, Align::Left, &text);
        }
    }

    /// The buttons at the start of the row.
    fn left_buttons(&self, frame: &Frame) -> Vec<(Icon, Action)> {
        let mut left = vec![
            (Icon::Search, Action::YoutubeSearch),
            (Icon::Browse, Action::YoutubeBrowse),
            (Icon::Paste, Action::YoutubePaste),
        ];
        for (icon, knob, turn) in TURN_BUTTONS {
            let missing = match knob {
                Knob::Channel => {
                    frame.dials.0.is_none() && !self.channels.is_empty()
                }
                Knob::Volume => frame.dials.1.is_none(),
            };
            if missing {
                left.push((icon, Action::YoutubeTurn(knob, turn)));
            }
        }
        if self.offers_mirror() {
            left.push((Icon::Mirror, Action::YoutubeMirror));
        }
        // Last, so the others stay put when it comes and goes.
        if self.goes_back() {
            left.push((Icon::Back, Action::YoutubeBack));
        }
        left
    }

    /// The button at its end, if there's one now.
    fn last_button(&self) -> Option<(Icon, Action)> {
        if self.is_playing() {
            return Some((Icon::Stop, Action::YoutubeClose));
        }
        self.signs_in()
            .then_some((Icon::SignIn, Action::YoutubeSignIn))
    }

    /// Whether the TVs can mirror each other.
    fn offers_mirror(&self) -> bool {
        self.channels.iter().any(|c| c.source == Source::Mirror)
    }

    /// Whether there's something to go back to.
    fn goes_back(&self) -> bool {
        matches!(self.shelf, Shelf::Picked | Shelf::Stream(_))
    }

    /// Whether what's on has an account to sign in to.
    fn signs_in(&self) -> bool {
        self.source.as_ref().is_some_and(Source::has_sign_in)
    }

    /// What the row says.
    fn row_text(&self) -> Option<String> {
        if let Some(note) = self.note {
            return Some(note.to_owned());
        }
        if let Some(drag) = self.drag {
            return match (drag.knob, drag.channel) {
                (Knob::Volume, _) => Some(format!("VOLUME {}", self.volume)),
                (Knob::Channel, Some(at)) => self.name_of(at),
                (Knob::Channel, None) => self.station(),
            };
        }
        if self.link != Link::Alone && self.hover == Some(Action::YoutubeMirror)
        {
            return Some("STOP MIRRORING".to_owned());
        }
        if self.volume == 0 && self.hover == Some(Action::YoutubeMute) {
            return Some("UNMUTE".to_owned());
        }
        if let Some(name) = self.hover.as_ref().and_then(name) {
            return Some(name.to_owned());
        }
        let Some(Action::YoutubeTurn(knob, turn)) = self.hover else {
            let muted = self.unmuted.map(|_| "MUTED".to_owned());
            return muted.or_else(|| self.station());
        };
        let text = match knob {
            Knob::Volume => format!("VOLUME {}", self.volume),
            Knob::Channel => self.station().unwrap_or_default(),
        };
        Some(match turn {
            Turn::Down => format!("- {text}"),
            Turn::Up => format!("+ {text}"),
        })
    }

    /// The colours the TV has instead of its look's own.
    fn colors(&self) -> Colors {
        self.tv
            .as_deref()
            .map_or_else(Colors::default, |tv| tv.colors)
    }

    /// One button in `area`, in the TV's style.
    fn button(
        &self,
        pen: &mut Pen<'_, '_>,
        area: Area,
        icon: Icon,
        action: Action,
    ) {
        // Mirroring stays lit while it's on.
        let lit = self.link != Link::Alone && action == Action::YoutubeMirror;
        let hovered = lit || self.hover.as_ref() == Some(&action);
        let spec = self.tv.as_ref().map(|tv| &tv.spec);
        let buttons = spec.map_or(Buttons::Plain, |spec| spec.buttons);
        let style = (buttons, self.accent(), hovered);
        pen.colors = self.colors();
        icons::draw(pen, area, icon, style);
        pen.hit(area, action);
    }
}

/// Where the parts of the widget go, in its units.
struct Frame {
    /// The whole TV, or just the video without one.
    set: Area,
    /// The video.
    video: Area,
    /// The buttons.
    row: Area,
    /// The buttons need a dark strip of their own behind them.
    strip: bool,
    /// The channel and volume dials, if the TV has them.
    dials: (Option<Spot>, Option<Spot>),
    /// Where the remote lies, which has all the buttons then.
    remote: Option<Area>,
    /// The power button, if the TV has one.
    power: Option<Spot>,
    /// The height a hologram folds into.
    line: Option<f64>,
}

/// How far round the dial channel `at` is, of `count`, from 0 to 1.
fn channel_share(at: usize, count: usize) -> f64 {
    let last = count.saturating_sub(1).max(1);
    super::count_to_f64(at) / super::count_to_f64(last)
}

/// Which of a dial's `stops` is nearest to `turned`, `share` being how
/// far round each is.
fn nearest<T: Copy>(
    stops: impl Iterator<Item = T>,
    turned: f64,
    share: impl Fn(T) -> f64,
) -> Option<T> {
    let away = |stop: T| (share(stop) - turned).abs();
    stops.min_by(|&a, &b| away(a).total_cmp(&away(b)))
}

/// Where the video goes when there's no TV round it.
fn plain_video(width: u16) -> Area {
    let width = f64::from(width);
    Area {
        x0: 0.0,
        y0: 0.0,
        x1: width,
        y1: width * ASPECT,
    }
}

/// The 16:9 middle of a taller `screen`, where `YouTube` puts a video
/// (black above and below).
fn widescreen(screen: Area) -> Area {
    let spare = screen.y1 - screen.y0 - (screen.x1 - screen.x0) * ASPECT;
    let bar = (spare / 2.0).max(0.0);
    Area {
        y0: screen.y0 + bar,
        y1: screen.y1 - bar,
        ..screen
    }
}

/// The middle of `area`.
fn middle(area: Area) -> (f64, f64) {
    (
        f64::midpoint(area.x0, area.x1),
        f64::midpoint(area.y0, area.y1),
    )
}

/// The baseline that centres text of `size` in `row`.
fn baseline(row: Area, size: f64) -> f64 {
    f64::midpoint(row.y0, row.y1) + size * CAP_HALF
}

/// Roughly how wide `text` is, in capitals of `size`.
fn text_width(text: &str, size: f64) -> f64 {
    super::count_to_f64(text.chars().count()) * size * CHAR_WIDTH
}

/// `text`, cut off with an ellipsis if it's wider than `width`; empty if
/// not even a few letters fit.
fn fit(text: &str, size: f64, width: f64) -> String {
    /// Fewest letters worth showing.
    const FEWEST: usize = 4;
    if text_width(text, size) <= width {
        return text.to_owned();
    }
    let letters =
        |n: &usize| super::count_to_f64(*n) * size * CHAR_WIDTH <= width;
    let most = (0..text.chars().count()).take_while(letters).last();
    let most = most.unwrap_or(0);
    if most < FEWEST {
        return String::new();
    }
    let kept = text.chars().take(most.saturating_sub(1));
    let kept: String = kept.collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// The square a dial is in.
fn square(dial: Spot) -> Area {
    let (x, y) = dial.centre;
    Area {
        x0: x - dial.radius,
        y0: y - dial.radius,
        x1: x + dial.radius,
        y1: y + dial.radius,
    }
}

/// Draws `logo`, `size` units from its middle to each side.
fn draw_mark(
    pen: &mut Pen<'_, '_>,
    logo: Logo,
    (x, y): (f64, f64),
    size: f64,
    alpha: f64,
) {
    for part in logo.parts() {
        let corners: Vec<_> = part
            .points
            .into_iter()
            .map(|(right, down)| (x + right * size, y + down * size))
            .collect();
        let (red, green, blue) = part.color;
        let color = Rgb {
            r: red,
            g: green,
            b: blue,
        };
        pen.polygon(&corners, Paint { color, alpha });
    }
    if let Some(letter) = logo.letter() {
        let size = size * LOGO_LETTER;
        let at = (x, y + size * CAP_HALF);
        pen.text(at, size, alpha, Align::Center, &letter.to_string());
    }
}

#[cfg(test)]
mod tests {
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::deck::Button;
    use crate::image::Image;
    use crate::player::{Shape, Track};
    use crate::skin::Choice;
    use crate::source::{Channel, Place, Source};
    use crate::tv::{self, Tv};
    use crate::widgets::{Action, Dashboard, Drawing, Knob, Turn, Widget};

    #[test]
    fn a_players_buttons_work_the_tv() {
        use super::{Command, Controls, Press, Stop};
        use std::time::Duration;

        let mut dashboard = Dashboard::default();
        let tv = dashboard.tvs.at_mut(0);
        let close = Controls {
            stop: Stop::Close,
            ..Controls::default()
        };
        let all = |tv: &mut super::YoutubeUi| {
            let buttons = [Button::Play, Button::Stop, Button::PlayStop];
            buttons.map(|button| tv.press(button, close))
        };
        let spec = tv::load(&Choice::named("vintage")).unwrap().spec;
        tv.set_tv(Some(std::rc::Rc::new(Tv {
            colors: crate::widgets::Colors::default(),
            spec,
            image: Image::from_pbgra(1, 1, &[0; 4]).unwrap(),
        })));
        assert_eq!(all(tv), [Press::Play, Press::Stop, Press::Play]);
        let track = |playing| Track {
            playing,
            part: None,
        };
        tv.set_playing(true);
        tv.set_track(track(false));
        let on = [Press::Nothing, Press::Stop, Press::Stop];
        assert_eq!(all(tv), on, "still loading");
        tv.set_track(track(true));
        assert_eq!(all(tv), on);
        tv.set_track(track(false));
        tv.set_track(track(false));
        let resume = Press::Tell(Command::Resume);
        // It counts as playing again from the first press.
        let paused = [resume, Press::Stop, Press::Stop];
        assert_eq!(all(tv), paused);
        tv.set_playing(false);
        tv.switch_power();
        tv.advance_power(Duration::MAX);
        let off = [Press::TurnOn, Press::Nothing, Press::TurnOn];
        assert_eq!(all(tv), off);
        tv.switch_power();
        let starting = [Press::Nothing, Press::Stop, Press::Stop];
        assert_eq!(all(tv), starting);
    }

    #[test]
    fn rewind_and_fast_forward() {
        use super::{Command, Controls, Press, Wind};

        let to = |wind| Controls {
            wind,
            ..Controls::default()
        };
        let mut dashboard = Dashboard::default();
        let tv = dashboard.tvs.at_mut(0);
        let track = |playing| Track {
            playing,
            part: None,
        };
        let back = Button::Rewind;
        assert_eq!(tv.press(back, to(Wind::Skip)), Press::Nothing, "not on");
        tv.set_playing(true);
        tv.set_track(track(true));
        let tell = Press::Tell;
        assert_eq!(tv.press(back, to(Wind::Skip)), tell(Command::Skip(-10)));
        assert_eq!(tv.press(back, to(Wind::Video)), tell(Command::Step(-1)));
        let on = Button::Forward;
        assert_eq!(tv.press(on, to(Wind::Fast)), tell(Command::Wind(1)));
        assert_eq!(tv.press(back, to(Wind::Fast)), tell(Command::Wind(-1)));
        assert_eq!(tv.press(back, to(Wind::Fast)), tell(Command::Wind(0)));
        tv.press(on, to(Wind::Fast));
        let play = tv.press(Button::Play, to(Wind::Fast));
        assert_eq!((play, tv.winding), (tell(Command::Resume), 0));
        tv.press(on, to(Wind::Fast));
        tv.set_track(track(false));
        assert_eq!(tv.winding, 0, "it ran out");
        // Holding the record pauses it, but it still counts as playing.
        tv.set_track(track(true));
        tv.hold(true);
        tv.set_track(track(false));
        assert!(tv.track().playing);
    }

    #[test]
    fn stop_pauses() {
        use super::{Command, Controls, Press};

        let mut dashboard = Dashboard::default();
        let tv = dashboard.tvs.at_mut(0);
        let track = |playing| Track {
            playing,
            part: None,
        };
        let usual = Controls::default();
        tv.set_playing(true);
        let stop = Button::Stop;
        assert_eq!(tv.press(stop, usual), Press::Stop, "still loading");
        for button in [stop, Button::PlayStop] {
            tv.set_track(track(true));
            let pause = Press::Tell(Command::Pause);
            assert!(tv.running().plays);
            assert_eq!(tv.press(button, usual), pause);
            // Before the player has said so, and after.
            for _ in 0..2 {
                assert!(!tv.running().plays);
                assert_eq!(tv.press(stop, usual), Press::Nothing);
                let play = tv.press(Button::PlayStop, usual);
                assert_eq!(play, Press::Tell(Command::Resume));
                assert!(tv.running().plays);
                tv.set_track(track(false));
            }
        }
    }

    /// The widget drawn at one pixel a unit.
    const WIDGET: Widget = Widget::Youtube(400, 0);
    /// Its size in pixels.
    const SIZE: (usize, usize) = (400, 249);
    /// Its pixel count.
    const PIXELS: usize = SIZE.0 * SIZE.1;
    /// A pixel near the corner, clear of the play button.
    const CORNER: usize = SIZE.0 * 5 + 5;

    /// Draws the widget, returning its pixels and what came with them.
    fn render(dashboard: &Dashboard) -> (Vec<u32>, Drawing) {
        let mut pixels = vec![0_u32; PIXELS];
        let drawing = {
            let mut canvas = Canvas::new(SIZE.0, SIZE.1, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            dashboard.draw(WIDGET, &mut canvas, 1.0, Rgb::BLACK)
        };
        (pixels, drawing)
    }

    /// What can be clicked.
    fn actions(dashboard: &Dashboard) -> Vec<Action> {
        let (_, drawing) = render(dashboard);
        drawing.hits.into_iter().map(|hit| hit.action).collect()
    }

    #[test]
    fn offers_the_buttons_that_apply() {
        let mut dashboard = Dashboard::default();
        assert_eq!(dashboard.size(WIDGET), (400.0, 249.0));
        let volume = |turn| Action::YoutubeTurn(Knob::Volume, turn);
        let (down, up) = (volume(Turn::Down), volume(Turn::Up));
        let buttons = [
            Action::YoutubeSearch,
            Action::YoutubeBrowse,
            Action::YoutubePaste,
            down,
            up,
        ];
        assert_eq!(actions(&dashboard), buttons);
        dashboard
            .tvs
            .at_mut(0)
            .set_source(Source::parse("youtu.be/abc"));
        let shown = actions(&dashboard);
        assert_eq!(shown.first(), Some(&Action::YoutubePlay));
        assert_eq!(shown[1..], buttons);
        dashboard
            .tvs
            .at_mut(0)
            .set_source(Source::parse("kick.com/abc"));
        assert!(actions(&dashboard).contains(&Action::YoutubeSignIn));
        dashboard.tvs.at_mut(0).set_playing(true);
        let shown = actions(&dashboard);
        assert!(shown.contains(&Action::YoutubeClose));
        assert!(!shown.contains(&Action::YoutubeSignIn));
    }

    #[test]
    fn choosing_a_video_can_be_undone() {
        let place = |path: &str| {
            Place::of(&format!("https://www.youtube.com/{path}")).unwrap()
        };
        let mut dashboard = Dashboard::default();
        let has_back = |dashboard: &Dashboard| {
            actions(dashboard).contains(&Action::YoutubeBack)
        };
        let on = Source::parse("youtu.be/abc");
        dashboard.tvs.at_mut(0).set_source(on.clone());
        dashboard.tvs.at_mut(0).set_playing(true);
        // The page of what's on: there's nothing to go back to.
        assert!(!dashboard.tvs.at_mut(0).arrive(place("watch?v=abc&t=5")));
        assert_eq!(dashboard.tvs.at_mut(0).source(), on.as_ref());
        assert!(!has_back(&dashboard));
        assert!(
            !dashboard
                .tvs
                .at_mut(0)
                .arrive(place("results?search_query=x"))
        );
        assert_eq!(
            dashboard.tvs.at_mut(0).source(),
            on.as_ref(),
            "until picked"
        );
        assert_eq!(dashboard.tvs.at_mut(0).station().unwrap(), "YOUTUBE");
        assert!(!has_back(&dashboard));
        assert!(dashboard.tvs.at_mut(0).arrive(place("watch?v=other")));
        assert!(has_back(&dashboard));
        assert_eq!(
            dashboard.tvs.at_mut(0).source(),
            Source::parse("youtu.be/other").as_ref()
        );
        dashboard.tvs.at_mut(0).set_playing(false);
        assert!(!has_back(&dashboard));
    }

    #[test]
    fn a_stream_is_chosen_first() {
        let place = |path: &str| {
            Place::of(&format!("https://tv.youtube.com/{path}")).unwrap()
        };
        let mut dashboard = Dashboard::default();
        let has_back = |dashboard: &Dashboard| {
            actions(dashboard).contains(&Action::YoutubeBack)
        };
        let front = Source::parse("https://tv.youtube.com/?a=b");
        let tv = dashboard.tvs.at_mut(0);
        let channel = |name: &str, link| Channel {
            name: name.to_owned(),
            source: Source::parse(link).unwrap(),
        };
        tv.set_channels(vec![
            channel("YouTube", "https://www.youtube.com/"),
            channel("Live", "https://tv.youtube.com/?a=b"),
        ]);
        tv.set_source(front.clone());
        tv.set_playing(true);
        assert!(!tv.arrive(place("")));
        assert_eq!(tv.mirrored_address(), None, "nothing's chosen");
        assert!(!tv.running().plays);
        assert!(!has_back(&dashboard));
        let tv = dashboard.tvs.at_mut(0);
        tv.arrive(place("watch/abc"));
        assert_eq!(tv.source(), front.as_ref(), "still that channel");
        assert_eq!(tv.station().unwrap(), "CH 2 LIVE");
        let address = "https://tv.youtube.com/watch/abc";
        assert_eq!(tv.mirrored_address().as_deref(), Some(address));
        assert!(tv.running().plays && tv.is_on_stream());
        assert!(has_back(&dashboard));
        dashboard.tvs.at_mut(0).arrive(place("live"));
        assert!(!has_back(&dashboard));
    }

    #[test]
    fn the_dials_middles_are_buttons() {
        let dashboard = in_a_tv(0);
        let (_, whole) = render(&dashboard);
        let spec = tv::load(&Choice::named("vintage")).unwrap().spec;
        let (channel, volume) = spec.dials(400);
        for (dial, action) in [
            (channel, Action::YoutubeGuide),
            (volume, Action::YoutubeMute),
        ] {
            let (x, y) = dial.unwrap().centre;
            let on_top = whole.hits.iter().rev().find(|hit| {
                let a = hit.area;
                (a.x0..a.x1).contains(&x) && (a.y0..a.y1).contains(&y)
            });
            assert_eq!(on_top.unwrap().action, action);
        }
    }

    #[test]
    fn muting_keeps_the_volume() {
        let mut dashboard = in_a_tv(0);
        let tv = dashboard.tvs.at_mut(0);
        tv.set_volume(60);
        tv.switch_mute();
        assert_eq!((tv.volume(), tv.tuned().volume), (0, 60));
        assert_eq!(tv.row_text().unwrap(), "MUTED");
        tv.switch_mute();
        assert_eq!(tv.volume(), 60);
        tv.switch_mute();
        assert!(tv.turn(Knob::Volume, Turn::Up, 1), "unmutes it");
        assert_eq!((tv.volume(), tv.unmuted), (65, None));
        tv.set_volume(0);
        tv.switch_mute();
        assert_eq!(tv.volume(), super::UNMUTED);
    }

    #[test]
    fn a_dial_leaves_the_results() {
        let mut dashboard = in_a_tv(0);
        let tv = dashboard.tvs.at_mut(0);
        tv.set_channels(channels(&["a"]));
        assert!(tv.turn(Knob::Channel, Turn::Up, 1));
        assert!(!tv.turn(Knob::Channel, Turn::Up, 1), "the only one");
        tv.open_shelf();
        assert!(tv.turn(Knob::Channel, Turn::Up, 1), "back to it");
    }

    #[test]
    fn another_video_starts_from_its_beginning() {
        let mut dashboard = Dashboard::default();
        let tv = dashboard.tvs.at_mut(0);
        let halfway = Track {
            playing: true,
            part: Some(500),
        };
        tv.set_track(halfway);
        assert_eq!(tv.track(), Track::default(), "nothing's playing");
        tv.set_playing(true);
        tv.set_track(halfway);
        assert_eq!(tv.track(), halfway);
        tv.set_source(Source::parse("youtu.be/abc"));
        assert_eq!(tv.track(), Track::default());
        assert!(tv.set_volume(30) && !tv.set_volume(30));
    }

    /// Channels on Kick with these names.
    fn channels(names: &[&str]) -> Vec<Channel> {
        let channel = |name: &&str| Channel {
            name: (*name).to_owned(),
            source: Source::parse(&format!("kick.com/{name}")).unwrap(),
        };
        names.iter().map(channel).collect()
    }

    #[test]
    fn the_channel_dial_goes_round() {
        let mut dashboard = in_a_tv(0);
        let tv = dashboard.tvs.at_mut(0);
        assert!(!tv.turn(Knob::Channel, Turn::Up, 1), "no channels");
        tv.set_channels(channels(&["a", "b", "c"]));
        let mut turn = |turn| {
            assert!(tv.turn(Knob::Channel, turn, 9));
            tv.station().unwrap()
        };
        assert_eq!(turn(Turn::Up), "CH 1 A");
        assert_eq!(turn(Turn::Down), "CH 3 C");
        assert_eq!(turn(Turn::Down), "CH 2 B");
        assert_eq!(turn(Turn::Up), "CH 3 C");
        assert_eq!(turn(Turn::Up), "CH 1 A");
        let tv = dashboard.tvs.at_mut(0);
        assert!((tv.angle(Knob::Channel) + 135.0).abs() < 1e-9);
        tv.set_source(Source::parse("youtu.be/abc"));
        assert_eq!(tv.station().unwrap(), "YOUTUBE");
        assert!(tv.turn(Knob::Channel, Turn::Down, 1));
        assert!((tv.angle(Knob::Channel) - 135.0).abs() < 1e-9);
    }

    #[test]
    fn the_volume_dial_stops_at_its_ends() {
        let mut dashboard = Dashboard::default();
        let tv = dashboard.tvs.at_mut(0);
        assert!(!tv.turn(Knob::Volume, Turn::Down, 1));
        assert!(tv.turn(Knob::Volume, Turn::Up, 2));
        assert_eq!(tv.tuned().volume, 10);
        assert!(tv.turn(Knob::Volume, Turn::Up, 200));
        assert_eq!(tv.tuned().volume, 100);
        assert!(!tv.turn(Knob::Volume, Turn::Up, 1));
    }

    #[test]
    fn dragging_the_volume_goes_in_steps() {
        let mut dashboard = in_a_tv(0);
        let tv = dashboard.tvs.at_mut(0);
        assert!(tv.grab(Knob::Volume));
        assert!(!tv.drag((-20.0, 20.0)), "taking hold changes nothing");
        assert!(tv.drag((-20.0, -20.0)), "a quarter turn");
        assert_eq!(tv.tuned().volume, 35);
        assert!(!tv.drag((-20.2, -20.0)), "not a whole step");
        assert_eq!(tv.row_text().unwrap(), "VOLUME 35");
        assert!(tv.is_tuning(), "the pointer is on its way");
        tv.advance_tuning(std::time::Duration::from_secs(5), true);
        assert!(!tv.is_tuning());
        assert_eq!(tv.release(), Some(Knob::Volume));
        assert_eq!(tv.release(), None);
        dashboard.tvs.at_mut(0).set_tv(None);
        assert!(!dashboard.tvs.at_mut(0).grab(Knob::Volume), "no dial");
    }

    #[test]
    fn dragging_the_channel_changes_it_on_letting_go() {
        let mut dashboard = in_a_tv(0);
        let tv = dashboard.tvs.at_mut(0);
        assert!(!tv.grab(Knob::Channel), "no channels");
        tv.set_channels(channels(&["a", "b"]));
        tv.set_source(Source::parse("kick.com/a"));
        assert!(tv.grab(Knob::Channel));
        tv.drag((-20.0, 20.0));
        assert!(tv.drag((0.0, -20.0)) || tv.drag((20.0, 0.0)));
        assert_eq!(tv.row_text().unwrap(), "CH 2 B");
        assert_eq!(tv.station().unwrap(), "CH 1 A", "not yet");
        assert_eq!(tv.release(), Some(Knob::Channel));
        assert_eq!(tv.station().unwrap(), "CH 2 B");
        assert!(tv.grab(Knob::Channel));
        assert_eq!(tv.release(), None, "not turned");
    }

    #[test]
    fn videos_are_on_the_youtube_channel() {
        let mut dashboard = in_a_tv(0);
        let tv = dashboard.tvs.at_mut(0);
        let mut all = channels(&["a"]);
        all.push(Channel {
            name: "YouTube".to_owned(),
            source: Source::parse("youtube.com").unwrap(),
        });
        tv.set_channels(all);
        tv.set_source(Source::parse("youtu.be/abc"));
        assert_eq!(tv.station().unwrap(), "CH 2 YOUTUBE");
        tv.set_source(Source::parse("kick.com/a"));
        assert_eq!(tv.station().unwrap(), "CH 1 A");
        tv.open_shelf();
        assert_eq!(tv.station().unwrap(), "CH 2 YOUTUBE");
        assert!(tv.turn(Knob::Channel, Turn::Down, 1), "back to the other");
        assert_eq!(tv.station().unwrap(), "CH 1 A");
    }

    #[test]
    fn a_new_channel_shows_its_logo() {
        let mut dashboard = in_a_tv(0);
        dashboard.tvs.at_mut(0).set_channels(channels(&["a", "b"]));
        assert!(dashboard.tvs.at_mut(0).turn(Knob::Channel, Turn::Up, 1));
        let green = |dashboard: &Dashboard| {
            let mut pixels = vec![0_u32; 625 * 475];
            let mut canvas = Canvas::new(625, 475, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            dashboard.draw(WIDGET, &mut canvas, 1.0, Rgb::BLACK);
            let kick = pixels.iter().filter(|p| **p & 0xFF_FFFF == 0x53_FC18);
            kick.count()
        };
        assert!(green(&dashboard) > 1_000);
        let tv = dashboard.tvs.at_mut(0);
        assert_eq!(tv.tuning_areas(400).len(), 3, "the screen and dials");
        tv.advance_tuning(std::time::Duration::from_secs(5), true);
        assert!(!tv.is_tuning());
        assert_eq!(green(&dashboard), 0, "it's gone");
        // The player shows it while something plays.
        let tv = dashboard.tvs.at_mut(0);
        tv.set_playing(true);
        assert!(tv.turn(Knob::Channel, Turn::Up, 1));
        assert_eq!(tv.tuning_areas(400).len(), 2);
        assert_eq!(tv.card().unwrap().to_string(), "kick CH 2 B");
    }

    #[test]
    fn a_tv_with_dials_needs_no_buttons_for_them() {
        let dashboard = in_a_tv(0);
        let turns: Vec<_> = actions(&dashboard)
            .into_iter()
            .filter(|a| matches!(a, Action::YoutubeTurn(..)))
            .collect();
        assert_eq!(turns.len(), 4, "two halves each");
    }

    #[test]
    fn a_remote_has_the_buttons_instead() {
        for name in ["jelly", "brat"] {
            let mut dashboard = in_a_tv(0);
            let tv = Tv {
                colors: crate::widgets::Colors::default(),
                spec: tv::load(&Choice::named(name)).unwrap().spec,
                image: Image {
                    width: 1,
                    height: 1,
                    pixels: vec![0xFF00_FF00],
                },
            };
            dashboard.tvs.set_tv(Some(tv));
            let on = [Action::YoutubeRemote, Action::YoutubePower];
            assert_eq!(actions(&dashboard), on);
            let tv = dashboard.tvs.at_mut(0);
            assert!(tv.remote().is_some());
            let picture = |dashboard: &Dashboard| {
                let mut pixels = vec![0_u32; 625 * 475];
                let mut canvas = Canvas::new(625, 475, &mut pixels).unwrap();
                canvas.fill(Rgb::BLACK);
                dashboard.draw(WIDGET, &mut canvas, 1.0, Rgb::BLACK);
                pixels
            };
            let lying = picture(&dashboard);
            dashboard.tvs.at_mut(0).set_remote_out(true);
            assert!(picture(&dashboard) != lying, "it's taken away");
            switch(&mut dashboard);
            assert_eq!(actions(&dashboard), on, "to turn it on with");
        }
        assert!(in_a_tv(0).tvs.at(0).remote().is_none());
    }

    /// Turns the TV on or off and waits until it has.
    fn switch(dashboard: &mut Dashboard) {
        dashboard.tvs.at_mut(0).switch_power();
        let time = std::time::Duration::from_secs(5);
        assert!(!dashboard.tvs.at_mut(0).advance_power(time));
    }

    #[test]
    fn a_music_site_waits_for_a_pick() {
        use super::{Command, Press, YoutubeUi};
        use crate::deck::{Button, Controls};
        let mut tv = YoutubeUi::default();
        tv.set_source(Source::parse("https://open.spotify.com/"));
        tv.set_playing(true);
        assert!(!tv.running().plays, "nothing picked yet");
        let usual = Controls::default();
        let resume = Press::Tell(Command::Resume);
        assert_eq!(tv.press(Button::PlayStop, usual), resume);
        let track = |playing| Track {
            playing,
            part: Some(1),
        };
        tv.set_track(track(true));
        assert!(tv.running().plays);
        let pause = Press::Tell(Command::Pause);
        assert_eq!(tv.press(Button::PlayStop, usual), pause);
        tv.set_track(track(false));
        assert!(!tv.running().plays);

        tv.set_source(Source::parse("https://vimeo.com/1"));
        tv.set_playing(true);
        assert!(tv.running().plays, "a video starts by itself");
    }

    #[test]
    fn only_the_power_button_works_while_off() {
        let mut dashboard = in_a_tv(0);
        dashboard
            .tvs
            .at_mut(0)
            .set_source(Source::parse("youtu.be/abc"));
        assert!(actions(&dashboard).len() > 1);
        dashboard.tvs.at_mut(0).switch_power();
        assert_eq!(actions(&dashboard), [Action::YoutubePower], "at once");
        switch(&mut dashboard);
        assert!(!dashboard.tvs.at_mut(0).is_off());
        switch(&mut dashboard);
        assert_eq!(actions(&dashboard), [Action::YoutubePower]);
        assert!(dashboard.tvs.at_mut(0).tuned().off);
        // Without a power button there'd be no way back on.
        dashboard.tvs.at_mut(0).set_tv(None);
        assert!(!dashboard.tvs.at_mut(0).is_off());
        assert!(actions(&dashboard).contains(&Action::YoutubePlay));
    }

    #[test]
    fn a_hologram_has_bars_and_only_its_base_when_off() {
        let mut dashboard = in_a_tv(0);
        dashboard.tvs.set_tv(Some(Tv {
            colors: crate::widgets::Colors::default(),
            spec: tv::load(&Choice::named("hologram")).unwrap().spec,
            image: Image {
                width: 1,
                height: 1,
                pixels: vec![0xFF00_FF00],
            },
        }));
        assert_eq!(dashboard.visualizer_areas(WIDGET).len(), 1);
        switch(&mut dashboard);
        assert_eq!(dashboard.visualizer_areas(WIDGET).len(), 0);
        let mut pixels = vec![0_u32; 625 * 475];
        let mut canvas = Canvas::new(625, 475, &mut pixels).unwrap();
        canvas.fill(Rgb::BLACK);
        dashboard.draw(WIDGET, &mut canvas, 1.0, Rgb::BLACK);
        let green = |row: usize| (pixels[625 * row + 5] >> 8) & 0xFF;
        assert_eq!(green(400), 0, "folded away");
        assert_eq!(green(450), 115, "dimmed");
    }

    #[test]
    fn long_names_are_cut_off() {
        assert_eq!(super::fit("ABC", 10.0, 100.0), "ABC");
        assert_eq!(super::fit("ABCDEFGHIJ", 10.0, 40.0), "ABCD\u{2026}");
        assert_eq!(super::fit("ABCDEFGHIJ", 10.0, 10.0), "");
    }

    #[test]
    fn shows_the_picture_of_its_own_link() {
        let mut dashboard = Dashboard::default();
        dashboard
            .tvs
            .at_mut(0)
            .set_source(Source::parse("youtu.be/abc"));
        let url = dashboard.wanted_images().pop().unwrap();
        assert!(dashboard.wanted_images().is_empty(), "asked twice");
        let red = Image {
            width: 1,
            height: 1,
            pixels: vec![0xFFFF_0000],
        };
        dashboard.add_image(url, red);
        assert_eq!(render(&dashboard).0[CORNER] & 0xFF_FFFF, 0xFF_0000);
        dashboard
            .tvs
            .at_mut(0)
            .set_source(Source::parse("youtu.be/other"));
        assert_ne!(render(&dashboard).0[CORNER] & 0xFF_FFFF, 0xFF_0000);
    }

    #[test]
    fn highlights_only_its_own_buttons() {
        let mut dashboard = Dashboard::default();
        let widget = dashboard.tvs.at_mut(0);
        assert!(widget.set_hover(Some(&Action::YoutubePaste)));
        assert!(!widget.set_hover(Some(&Action::YoutubePaste)));
        assert!(widget.set_hover(None));
        assert!(!widget.set_hover(Some(&Action::OpenGuides)));
        assert!(widget.set_hover(Some(&Action::YoutubeSearch)));
        assert_eq!(widget.row_text().unwrap(), "SEARCH", "says what it is");
    }

    /// A widget in the built-in TV, whose picture is all `pixel`.
    fn in_a_tv(pixel: u32) -> Dashboard {
        let mut dashboard = Dashboard::default();
        dashboard.tvs.set_tv(Some(Tv {
            colors: crate::widgets::Colors::default(),
            spec: tv::load(&tv::default_choice()).unwrap().spec,
            image: Image {
                width: 1,
                height: 1,
                pixels: vec![pixel],
            },
        }));
        dashboard
    }

    #[test]
    fn a_tv_goes_round_the_video() {
        let mut dashboard = in_a_tv(0);
        let (width, height) = dashboard.size(WIDGET);
        assert_eq!((width, height), (625.0, 475.0));
        let video = dashboard.tvs.at_mut(0).video_area(400);
        assert!((video.x1 - video.x0 - 400.0).abs() < 1e-9);
        assert!(video.x0 > 0.0 && video.x1 < width);
        assert!(video.y0 > 0.0 && video.y1 < height);
        assert_ne!(dashboard.tvs.shape(), Shape::default());
        dashboard.tvs.set_tv(None);
        assert_eq!(dashboard.size(WIDGET), (400.0, 249.0));
        assert_eq!(dashboard.tvs.shape(), Shape::default());
    }

    #[test]
    fn a_tv_is_drawn_over_the_still_picture() {
        let green = in_a_tv(0xFF00_FF00);
        let mut pixels = vec![0_u32; 625 * 475];
        let mut canvas = Canvas::new(625, 475, &mut pixels).unwrap();
        green.draw(WIDGET, &mut canvas, 1.0, Rgb::BLACK);
        // All above the buttons but the dials' pointers and the level
        // meter.
        let above = pixels[..625 * 365].iter();
        let other = above.filter(|p| **p & 0xFF_FFFF != 0xFF00);
        assert!(other.count() < 3_000);
    }
}
