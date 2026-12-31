//! The music visualizer: [`BANDS`] bars, sized like the wallpaper's
//! (0.7vh wide, 1.104vh apart, up to 7vh tall), with frequency labels
//! underneath. Bars jump up with the music and fall back smoothly; each
//! is shaded by loudness, green at the bottom through yellow to red at
//! the top, and a dim stub marks its place. When something's playing, its
//! album art or thumbnail sits to the left and its title (scrolling when
//! it's too long) and artist underneath. It can also be a record or tape
//! player (`crate::deck`), drawn by `super::turning`, whose tape or
//! record can be taken out (`super::loading`) and scratched.

use std::rc::Rc;
use std::time::Duration;

use super::loading::Loading;
use super::meter::draw_bars;
use super::turning::{RECORD_SPEED, Turning, around};
use super::youtube::Spin;
use super::{
    Action, Align, CPU_LABEL_GAP, CPU_LABEL_SIZE, INK, Pen, QUIET, TRACK,
};
use crate::audio::{BANDS, Spectrum, band_position};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;
use crate::deck::{Button, Deck, Key, Spec};
use crate::image::Image;
use crate::media::{MediaChange, NowPlaying};
use crate::player::{PART_END, Track};
use crate::skin::Spot;

/// Bar width (0.7vh).
const BAR_W: f64 = 7.0;
/// Distance from one bar to the next (1.104vh).
const BAR_PITCH: f64 = 11.04;
/// Tallest bar (7vh).
pub const HEIGHT: f64 = 70.0;
/// The stub under each bar.
const STUB_H: f64 = 1.0;
/// Share of the way to a louder level that's left after a [`STEP`].
const RISE_LEFT: f64 = 0.4;
/// How far a bar falls in a [`STEP`], as a share of the full height.
const FALL: f64 = 0.05;
/// The time the two above are for, in seconds: a 64th.
const STEP: f64 = 1.0 / 64.0;
/// The most of those to move by at once: the first frame after a
/// silence comes long after the last one.
const STEPS_MAX: f64 = 8.0;
/// How long a player's button takes to go in and to come out again, in
/// seconds.
const PRESS: (f64, f64) = (0.06, 0.16);
/// How long after a click it starts coming out, in seconds, unless it
/// stays in.
const PRESSED: f64 = 0.18;
/// How much bigger a record looks once it's lifted off.
const LIFT: f64 = 0.1;
/// What's under a record: rings at these shares of its radius, and the
/// pin in the middle.
const PLATTER: ([f64; 4], f64) = ([0.35, 0.55, 0.75, 0.93], 0.03);
/// What's behind a tape: the size of the spindles its reels sit on, as a
/// share of a reel's radius.
const SPINDLE: f64 = 0.55;
/// The colour of both, and how solid the rings are.
const FITTINGS: (Rgb, f64) = (
    Rgb {
        r: 0xB8,
        g: 0xB8,
        b: 0xBA,
    },
    0.16,
);
/// Below this every bar counts as resting.
const RESTING: f64 = 0.002;
/// The thumbnail's gap to the bars.
const THUMB_GAP: f64 = 12.0;
/// The thumbnail's corner radius.
const THUMB_CORNER: f64 = 6.0;
/// Gap between the frequency labels and the title.
const NOW_GAP: f64 = 8.0;
/// Title text size.
const TITLE_SIZE: f64 = 10.5;
/// A line of text's height, as a share of its size.
const LINE_HEIGHT: f64 = 1.3;
/// Artist text size.
const ARTIST_SIZE: f64 = 9.0;
/// The artist's opacity on a record or tape player, next to the title's.
const ARTIST_ALPHA: f64 = 0.75;
/// From the title's baseline to the artist's.
const ARTIST_LINE: f64 = 12.0;
/// The two now-playing lines' height.
const NOW_H: f64 = NOW_GAP + TITLE_SIZE + ARTIST_LINE + 3.0;
/// How far letters reach below the baseline, as a share of the size.
const DESCENT: f64 = 0.22;
/// Approximate width of a character as a share of the text size.
const CHAR_WIDTH: f64 = 0.55;
/// How fast a long title scrolls, in units a second.
const SCROLL_SPEED: f64 = 30.0;
/// How long a long title rests at its start before scrolling.
const SCROLL_PAUSE: Duration = Duration::from_millis(1_500);
/// Gap between the end of a scrolling title and its next start.
const SCROLL_GAP: f64 = 40.0;
/// Labelled frequencies (Hz) and their labels.
const LABELS: [(f64, &str); 10] = [
    (20.0, "20"),
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1_000.0, "1K"),
    (2_000.0, "2K"),
    (5_000.0, "5K"),
    (10_000.0, "10K"),
    (20_000.0, "20K"),
];
/// The loudness colours from quiet (bottom) to loud (top), with where
/// each sits (0 = bottom, 1 = top); colours between are blended.
const SHADES: [(f64, Rgb); 4] = [
    (
        0.0,
        Rgb {
            r: 0x6E,
            g: 0xE0,
            b: 0x8F,
        },
    ),
    (
        0.5,
        Rgb {
            r: 0xE8,
            g: 0xE4,
            b: 0x6A,
        },
    ),
    (
        0.75,
        Rgb {
            r: 0xFF,
            g: 0xB0,
            b: 0x5C,
        },
    ),
    (
        1.0,
        Rgb {
            r: 0xFF,
            g: 0x5F,
            b: 0x5F,
        },
    ),
];

/// The widget's height: bars plus the labels under them.
pub fn total_height() -> f64 {
    HEIGHT + CPU_LABEL_GAP + CPU_LABEL_SIZE * 1.2
}

/// The colour for a point `height` of the way up (0 to 1): green through
/// yellow and orange to red. Also used for the network graph.
pub(super) fn shade(height: f64) -> Rgb {
    let h = height.clamp(0.0, 1.0);
    let mut below = SHADES[0];
    for stop in SHADES {
        if h <= stop.0 {
            let span = stop.0 - below.0;
            let amount = if span > 0.0 {
                (h - below.0) / span
            } else {
                1.0
            };
            return mix(stop.1, below.1, amount);
        }
        below = stop;
    }
    below.1
}

/// The bars' width.
fn width() -> f64 {
    let gaps = u32::try_from(BANDS.saturating_sub(1)).map_or(0.0, f64::from);
    gaps * BAR_PITCH + BAR_W
}

/// The bars' state.
pub struct Visualizer {
    /// Each bar's height, 0 to 1.
    levels: [f64; BANDS],
    /// The analysis, set up once.
    spectrum: Spectrum,
    /// What's playing, if anything.
    now: Option<NowPlaying>,
    /// The players in use: a look for each, `None` for one that couldn't
    /// be loaded.
    decks: Vec<Option<Rc<Deck>>>,
    /// Which of those each widget on the desktop is, from 1; `None`: one
    /// of each.
    copies: Option<Vec<u8>>,
    /// What it's shown as: plain bars first, then each widget that's a
    /// player, in the order of [`Widget::Visualizer`]'s numbers. Each
    /// moves by itself.
    ///
    /// [`Widget::Visualizer`]: super::Widget::Visualizer
    looks: Vec<Look>,
    /// The record that's held with the mouse.
    held: Option<Held>,
}

/// A record held with the mouse.
struct Held {
    /// Which look's it is.
    look: u8,
    /// The mouse going round it.
    spin: Spin,
    /// How far it has been turned, in turns.
    turned: f64,
}

/// One look, and what moves in it by itself.
#[derive(Default)]
struct Look {
    /// The record or tape player it is; `None`: plain bars.
    deck: Option<Rc<Deck>>,
    /// The player's moving parts.
    turning: Turning,
    /// How far a long title has scrolled (units).
    scrolled: f64,
    /// How long it has rested at its start.
    rested: Duration,
    /// The button that was pressed, and how many seconds ago.
    pressed: Option<(Button, f64)>,
    /// The button the mouse is down on, if its buttons spring back.
    down: Option<Button>,
    /// How far in each button is, 0 to 1, in the order of its keys.
    depths: Vec<f64>,
    /// Whether its tape or record is in.
    loading: Loading,
}

/// What the players' buttons have the TV doing, which holds one of them
/// in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// It's playing.
    pub plays: bool,
    /// It's winding: back if it's negative, 0 for not.
    pub winding: i32,
}

impl Running {
    /// Whether `button` stays in meanwhile.
    fn holds(self, button: Button) -> bool {
        match button {
            Button::Forward => self.winding > 0,
            Button::Rewind => self.winding < 0,
            Button::Play | Button::PlayStop => self.plays && self.winding == 0,
            Button::Stop => !self.plays,
            Button::Eject => false,
        }
    }
}

impl Look {
    /// Whether its buttons are only in while the mouse holds them.
    fn springs(&self) -> bool {
        self.deck.as_ref().is_some_and(|deck| deck.spec.springs)
    }

    /// Its buttons, how far in each is, and whether it's to be in while
    /// the TV is `running`. With nothing in the player, none stays in.
    fn keys(
        &self,
        running: Running,
    ) -> impl Iterator<Item = (&Key, f64, bool)> {
        let keys = self.deck.iter().flat_map(|deck| &deck.spec.keys);
        let depths = self.depths.iter().copied();
        let depths = depths.chain(std::iter::repeat(0.0));
        let loaded = !self.loading.is_ejected() && !self.springs();
        keys.zip(depths).map(move |(key, depth)| {
            let down = self.down == Some(key.button);
            let clicked = self.pressed.is_some_and(|(b, _)| b == key.button);
            let held = loaded && running.holds(key.button);
            (key, depth, down || clicked || held)
        })
    }

    /// The buttons on their way in or out.
    fn moving_keys(&self, running: Running) -> impl Iterator<Item = &Key> {
        self.keys(running)
            .filter(
                |&(_, depth, is_in)| {
                    if is_in { depth < 1.0 } else { depth > 0.0 }
                },
            )
            .map(|(key, ..)| key)
    }

    /// Moves the buttons along by `elapsed`.
    fn move_keys(&mut self, elapsed: Duration, running: Running) {
        let step = elapsed.as_secs_f64();
        let depths = self
            .keys(running)
            .map(|(_, depth, is_in)| {
                let by = if is_in {
                    step / PRESS.0
                } else {
                    -step / PRESS.1
                };
                (depth + by).clamp(0.0, 1.0)
            })
            .collect();
        self.depths = depths;
        self.pressed = self
            .pressed
            .map(|(button, since)| (button, since + step))
            .filter(|(_, since)| *since < PRESSED);
    }

    /// The title is back at its start.
    fn rewind(&mut self) {
        self.scrolled = 0.0;
        self.rested = Duration::ZERO;
    }

    /// Moves a long title along by `elapsed`, resting at its start each
    /// time round; `trip` is how far that is, `None` if it fits.
    fn scroll(&mut self, trip: Option<f64>, elapsed: Duration) {
        let Some(trip) = trip else {
            return;
        };
        if self.rested < SCROLL_PAUSE {
            self.rested = self.rested.saturating_add(elapsed);
            return;
        }
        self.scrolled += SCROLL_SPEED * elapsed.as_secs_f64();
        if self.scrolled >= trip {
            self.rewind();
        }
    }

    /// The title in its box, scrolling if it's too long.
    fn draw_title(
        &self,
        pen: &mut Pen<'_, '_>,
        line: Line,
        ink: (Rgb, f64),
        title: &str,
        clip: Area,
    ) {
        let Line { area, size } = line;
        let at = (area.x0 - self.scrolled, area.y0 + size);
        pen.text_clipped(at, size, ink, clip, title);
        if let Some(trip) = line.trip(title) {
            // The next time round, following on.
            pen.text_clipped((at.0 + trip, at.1), size, ink, clip, title);
        }
    }
}

/// Where `look`'s title goes, if it's shown; `plain` is the box under
/// the plain bars.
fn title_line(look: &Look, plain: Area) -> Option<Line> {
    if let Some(deck) = &look.deck {
        return deck.spec.title.map(Line::filling);
    }
    Some(Line {
        area: plain,
        size: TITLE_SIZE,
    })
}

/// A line of text in a box: where the box is and the text's size.
#[derive(Clone, Copy)]
struct Line {
    /// The box.
    area: Area,
    /// The text's size.
    size: f64,
}

impl Line {
    /// Text that fills the height of `area`.
    fn filling(area: Area) -> Self {
        let size = (area.y1 - area.y0) / LINE_HEIGHT;
        Self { area, size }
    }

    /// One trip round for `text` scrolling through it, or `None` if the
    /// text fits.
    fn trip(self, text: &str) -> Option<f64> {
        let wide = text_width(text, self.size);
        (wide > self.area.x1 - self.area.x0).then_some(wide + SCROLL_GAP)
    }
}

impl Default for Visualizer {
    fn default() -> Self {
        Self {
            levels: [0.0; BANDS],
            spectrum: Spectrum::default(),
            now: None,
            looks: vec![Look::default()],
            decks: Vec::new(),
            copies: None,
            held: None,
        }
    }
}

impl Visualizer {
    /// One frame, `elapsed` after the last: moves the bars toward
    /// `samples`' levels (mono, newest last, at `rate` Hz), as quickly at
    /// any frame rate.
    pub fn feed(&mut self, samples: &[f32], rate: u32, elapsed: Duration) {
        let steps = (elapsed.as_secs_f64() / STEP).clamp(1.0, STEPS_MAX);
        let (rise, fall) = (1.0 - RISE_LEFT.powf(steps), FALL * steps);
        let target = self.spectrum.bands(samples, rate);
        for (level, target) in self.levels.iter_mut().zip(target) {
            *level = if target > *level {
                *level + (target - *level) * rise
            } else {
                (*level - fall).max(target)
            };
        }
    }

    /// Takes the players the config's widgets use. One that couldn't be
    /// loaded (`None`) shows plain bars.
    pub fn set_decks(&mut self, decks: Vec<Option<Deck>>) {
        self.decks = decks.into_iter().map(|deck| deck.map(Rc::new)).collect();
        self.make_looks();
    }

    /// Takes which player each widget on the desktop is, from 1.
    pub fn set_copies(&mut self, copies: Vec<u8>) {
        self.copies = Some(copies);
        self.make_looks();
    }

    /// Makes a look for each widget. One that's the same player as before
    /// stays as it was, without its tape, say.
    fn make_looks(&mut self) {
        let mut before = std::mem::take(&mut self.looks).into_iter();
        let deck = |copy: &u8| {
            let at = usize::from(*copy).checked_sub(1)?;
            self.decks.get(at).cloned().flatten()
        };
        let decks: Vec<_> = match &self.copies {
            Some(copies) => copies.iter().map(deck).collect(),
            None => self.decks.clone(),
        };
        let looks = std::iter::once(None).chain(decks).map(|deck| {
            let old = before.next().unwrap_or_default();
            let spec = |deck: &Option<Rc<Deck>>| {
                deck.as_ref().map(|deck| deck.spec.clone())
            };
            if spec(&old.deck) == spec(&deck) {
                Look { deck, ..old }
            } else {
                Look {
                    deck,
                    ..Look::default()
                }
            }
        });
        self.looks = looks.collect();
        self.held = None;
    }

    /// Look number `number`.
    fn look(&self, number: u8) -> Option<&Look> {
        self.looks.get(usize::from(number))
    }

    /// Moves what isn't the bars on by `elapsed`: a long title and the
    /// players' parts. `track` is what's on the TV each works: a record
    /// plays on through its silences.
    pub fn advance(&mut self, elapsed: Duration, track: impl Fn(u8) -> Track) {
        let share = |part| f64::from(part) / f64::from(PART_END);
        let sound = self.levels.iter().any(|l| *l >= RESTING);
        let plain = self.title_box();
        let title = self.now.as_ref().map(|now| now.title.as_str());
        for (number, look) in (0_u8..).zip(&mut self.looks) {
            let line = title_line(look, plain);
            let trip = title.and_then(|title| line?.trip(title));
            look.scroll(trip, elapsed);
            if let Some(deck) = &look.deck {
                let track = track(number);
                let played = track.part.map(share);
                let plays = sound || track.playing;
                let plays = plays && look.loading.is_in();
                look.turning.advance(&deck.spec, (plays, played), elapsed);
            }
        }
    }

    /// Whether look `number`'s buttons are only in while the mouse holds
    /// them.
    pub fn springs(&self, number: u8) -> bool {
        self.look(number).is_some_and(Look::springs)
    }

    /// The mouse went down on a button of look `number`, whose buttons
    /// spring back.
    pub fn hold_key(&mut self, number: u8, button: Button) {
        self.let_key_go();
        if let Some(look) = self.looks.get_mut(usize::from(number))
            && look.springs()
        {
            look.down = Some(button);
        }
    }

    /// The mouse let go of it, wherever it is now.
    pub fn let_key_go(&mut self) {
        for look in &mut self.looks {
            look.down = None;
        }
    }

    /// Presses a button of look `number`. One that springs back has shown
    /// it already ([`Self::hold_key`]).
    pub fn press(&mut self, number: u8, button: Button) {
        if let Some(look) = self.looks.get_mut(usize::from(number))
            && !look.springs()
        {
            look.pressed = Some((button, 0.0));
        }
    }

    /// Whether look `number`'s tape or record is in, or on its way in.
    pub fn is_loaded(&self, number: u8) -> bool {
        self.look(number).is_some_and(|l| !l.loading.is_ejected())
    }

    /// Takes the tape or record out of look `number`, or puts it back.
    pub fn eject(&mut self, number: u8) {
        if let Some(look) = self.looks.get_mut(usize::from(number)) {
            look.loading.switch();
        }
    }

    /// Whether clicking look `number`'s record takes it off: it has no
    /// arm to click.
    pub fn record_ejects(&self, number: u8) -> bool {
        let deck = self.look(number).and_then(|look| look.deck.as_ref());
        deck.is_some_and(|deck| deck.spec.arm.is_none())
    }

    /// Whether a look has a record.
    pub fn has_records(&self) -> bool {
        let mut decks = self.looks.iter().filter_map(|l| l.deck.as_ref());
        decks.any(|deck| deck.spec.disc.is_some())
    }

    /// Takes hold of look `number`'s record. Returns whether it's there.
    pub fn hold(&mut self, number: u8) -> bool {
        let Some(look) = self.looks.get_mut(usize::from(number)) else {
            return false;
        };
        let disc = look.deck.as_ref().and_then(|deck| deck.spec.disc);
        if disc.is_none() || !look.loading.is_in() {
            return false;
        }
        look.turning.hold(true);
        self.held = Some(Held {
            look: number,
            spin: Spin::default(),
            turned: 0.0,
        });
        true
    }

    /// The mouse is at `offset` from the held record's middle. Returns
    /// how many seconds of sound it has been turned on since it was
    /// held, if one is.
    pub fn turn_held(&mut self, offset: (f64, f64)) -> Option<f64> {
        let held = self.held.as_mut()?;
        let by = held.spin.follow(offset) / 360.0;
        held.turned += by;
        if let Some(look) = self.looks.get_mut(usize::from(held.look)) {
            look.turning.turn_by(by);
        }
        Some(held.turned / RECORD_SPEED)
    }

    /// Lets go of the held record. Returns how many seconds of sound it
    /// was turned on, if there was one.
    pub fn release(&mut self) -> Option<f64> {
        let held = self.held.take()?;
        if let Some(look) = self.looks.get_mut(usize::from(held.look)) {
            look.turning.hold(false);
        }
        Some(held.turned / RECORD_SPEED)
    }

    /// Whether a button, tape or record is moving. A button that stays in
    /// while its TV is `running` isn't, once it's in.
    pub fn is_handled(&self, running: impl Fn(u8) -> Running) -> bool {
        (0_u8..).zip(&self.looks).any(|(number, look)| {
            look.pressed.is_some()
                || look.moving_keys(running(number)).next().is_some()
                || look.loading.is_moving()
        })
    }

    /// Moves them along by `elapsed`.
    pub fn advance_handled(
        &mut self,
        elapsed: Duration,
        running: impl Fn(u8) -> Running,
    ) {
        for (number, look) in (0_u8..).zip(&mut self.looks) {
            look.move_keys(elapsed, running(number));
            if look.loading.is_moving() {
                look.loading.advance(elapsed, look.turning.is_resting());
            }
        }
    }

    /// The parts of look `number` that are being handled: the buttons
    /// going in or out, the tape or record on its way and the display with it, and
    /// a held record's label.
    pub fn handled_areas(&self, number: u8, running: Running) -> Vec<Area> {
        let Some(look) = self.look(number) else {
            return Vec::new();
        };
        let Some(spec) = look.deck.as_ref().map(|deck| &deck.spec) else {
            return Vec::new();
        };
        let mut areas = Vec::new();
        areas.extend(look.moving_keys(running).map(|key| key.area));
        if look.loading.is_moving() {
            areas.extend(spec.tape);
            areas.extend(spec.disc.map(|disc| around(&lifted(disc, 1.0))));
            areas.extend([spec.bars, spec.title, spec.artist].iter().flatten());
            areas.extend(spec.lights.iter().map(|light| {
                // Its glow with it.
                let radius = light.radius * 2.0;
                around(&Spot { radius, ..*light })
            }));
        }
        if self.held.as_ref().is_some_and(|held| held.look == number) {
            areas.extend(spec.record.iter().map(around));
        }
        areas
    }

    /// What's playing changed.
    pub fn set_now_playing(&mut self, change: MediaChange) {
        match change {
            MediaChange::Nothing => self.now = None,
            MediaChange::Song(song) => {
                self.now = Some(song);
                for look in &mut self.looks {
                    look.turning.next_song();
                    look.rewind();
                }
            }
            MediaChange::Playing(playing) => {
                if let Some(now) = self.now.as_mut() {
                    now.playing = playing;
                }
            }
        }
    }

    /// Where the bars start: right of the thumbnail when there is one.
    fn bars_left(&self) -> f64 {
        let thumbnail =
            self.now.as_ref().is_some_and(|n| n.thumbnail.is_some());
        if thumbnail {
            thumb_side() + THUMB_GAP
        } else {
            0.0
        }
    }

    /// Look `number`'s size, now-playing lines and thumbnail included.
    pub fn size(&self, number: u8) -> (f64, f64) {
        if let Some(deck) = self.look(number).and_then(|l| l.deck.as_ref()) {
            return deck.spec.size;
        }
        let lines = if self.now.is_some() { NOW_H } else { 0.0 };
        (self.bars_left() + width(), total_height() + lines)
    }

    /// The areas of look `number` that frames change: the bars, and a
    /// scrolling title.
    pub fn moving_areas(&self, number: u8) -> Vec<Area> {
        let Some(look) = self.look(number) else {
            return Vec::new();
        };
        let title = self.now.as_ref().and_then(|now| {
            let line = title_line(look, self.title_box())?;
            line.trip(&now.title).map(|_| line.area)
        });
        if let Some(deck) = &look.deck {
            if look.loading.is_out() {
                return Vec::new();
            }
            let mut areas = look.turning.moving_areas(&deck.spec);
            areas.extend(deck.spec.bars);
            areas.extend(title);
            return areas;
        }
        let left = self.bars_left();
        let mut areas = vec![Area {
            x0: left,
            y0: 0.0,
            x1: left + width(),
            y1: HEIGHT,
        }];
        areas.extend(title);
        areas
    }

    /// The box the title shows in under the plain bars.
    fn title_box(&self) -> Area {
        let left = self.bars_left();
        let top = total_height() + NOW_GAP;
        Area {
            x0: left,
            y0: top,
            x1: left + width(),
            y1: top + TITLE_SIZE * LINE_HEIGHT,
        }
    }

    /// Each band's level now, 0 to 1.
    pub fn levels(&self) -> &[f64] {
        &self.levels
    }

    /// Whether every bar has come to rest (no need for more frames).
    pub fn is_resting(&self) -> bool {
        let settled =
            |look: &Look| look.deck.is_none() || look.turning.is_resting();
        self.looks.iter().all(settled)
            && self.levels.iter().all(|l| *l < RESTING)
    }

    /// Drops every bar (when the music is paused for a game, say).
    pub fn rest(&mut self) {
        self.levels = [0.0; BANDS];
        for look in &mut self.looks {
            look.turning.rest();
        }
    }

    /// Sample bars for `--preview`: a gentle hill, with a sample song
    /// (a long title and a gradient for the thumbnail).
    pub fn show_demo(&mut self) {
        let edge = 64_usize;
        let bytes: Vec<u8> = (0..edge * edge)
            .flat_map(|i| {
                let column = i.checked_rem(edge).unwrap_or(0);
                let x =
                    u8::try_from(column.saturating_mul(4)).unwrap_or(u8::MAX);
                let row = i.checked_div(edge).unwrap_or(0);
                let y = u8::try_from(row.saturating_mul(4)).unwrap_or(u8::MAX);
                [y, 0x60, x, 0xFF]
            })
            .collect();
        self.now = Some(NowPlaying {
            title: "A song with a title long enough that it scrolls across"
                .into(),
            artist: "Some Artist".into(),
            playing: true,
            thumbnail: crate::image::Image::from_pbgra(edge, edge, &bytes),
        });
        for look in &mut self.looks {
            look.turning.show_demo();
            let running = Running {
                plays: true,
                winding: 0,
            };
            look.move_keys(Duration::from_secs(1), running);
        }
        for (index, level) in (0_u32..).zip(self.levels.iter_mut()) {
            let x = f64::from(index) / 31.0;
            *level = 0.25
                + 0.75 * (x * std::f64::consts::PI).sin() * (1.0 - x * 0.4);
        }
    }

    /// Draws look `number`: the thumbnail, the bars from the bottom up, the frequency
    /// labels and what's playing.
    pub fn draw(&self, pen: &mut Pen<'_, '_>, number: u8) {
        let Some(look) = self.look(number) else {
            return;
        };
        if let Some(deck) = &look.deck {
            add_hits(pen, number, look, &deck.spec);
            self.draw_deck(pen, look, deck);
            return;
        }
        if let Some(image) =
            self.now.as_ref().and_then(|n| n.thumbnail.as_ref())
        {
            let half = thumb_side() / 2.0;
            pen.image_rounded((half, half), half, THUMB_CORNER, image);
        }
        let left = self.bars_left();
        let origin = pen.origin;
        pen.origin.0 += left;
        self.draw_bars(pen);
        draw_labels(pen);
        pen.origin = origin;
        self.draw_now_playing(pen, look);
    }

    /// Draws the record or tape player it is, with the bars, album art,
    /// title and artist on it.
    fn draw_deck(&self, pen: &mut Pen<'_, '_>, look: &Look, deck: &Deck) {
        let spec = &deck.spec;
        let (x1, y1) = spec.size;
        let all = Area {
            x0: 0.0,
            y0: 0.0,
            x1,
            y1,
        };
        let all_px = pen.px(all);
        let image = deck.image(all_px.x1 - all_px.x0);
        if let Some(image) = image {
            pen.image_area(all, image);
            // How far in they are doesn't depend on what holds them.
            for (key, depth, _) in look.keys(Running::default()) {
                pen.pressed_key(key, (image, x1), depth);
            }
        }
        let light = look.loading.light();
        if let Some(area) = spec.bars {
            let levels = self.levels.map(|level| level * light);
            draw_bars(pen, area, spec.meter, &levels);
        }
        self.draw_load(pen, look, (spec, image));
        look.turning.draw_rest(pen, spec, light);
        self.draw_song(pen, look, spec);
    }

    /// Draws the tape or record in the player, or on its way out of it.
    fn draw_load(
        &self,
        pen: &mut Pen<'_, '_>,
        look: &Look,
        (spec, image): (&Spec, Option<&Image>),
    ) {
        let art = self.now.as_ref().and_then(|now| now.thumbnail.as_ref());
        let out = look.loading.out();
        let wide = spec.size.0;
        if out <= 0.0 {
            look.turning.draw_load(pen, spec, art, (1.0, 1.0));
        } else if let Some(tape) = spec.tape {
            let paint = |color| Paint { color, alpha: 1.0 };
            pen.fill(tape, paint(spec.empty));
            for reel in &spec.reels {
                let radius = reel.radius * SPINDLE;
                pen.circle(reel.centre, radius, FITTINGS.0, FITTINGS.1 * 2.0);
            }
            if out >= 1.0 {
                return;
            }
            let up = out * (tape.y1 - tape.y0);
            let bay = super::snap_area(pen.px(tape));
            let (x, y) = pen.canvas.narrow_clip(bay);
            pen.origin.1 -= up;
            if let Some(image) = image {
                pen.image_part((tape, 0.0), tape, (image, wide), 1.0);
            }
            look.turning.draw_load(pen, spec, art, (1.0, 1.0));
            pen.origin.1 += up;
            pen.canvas.set_clip(x, y);
        } else if let Some(disc) = spec.disc {
            pen.circle(disc.centre, disc.radius, spec.empty, 1.0);
            let (rings, pin) = PLATTER;
            let (color, alpha) = FITTINGS;
            for ring in rings {
                let weight = disc.radius * pin / 2.0;
                pen.ring(disc.centre, disc.radius * ring, weight, color, alpha);
            }
            pen.circle(disc.centre, disc.radius * pin, color, 1.0);
            if out >= 1.0 {
                return;
            }
            let up = lifted(disc, out);
            if let Some(image) = image {
                let to = (around(&up), up.radius);
                let from = around(&disc);
                pen.image_part(to, from, (image, wide), 1.0 - out);
            }
            let lift = (up.radius / disc.radius, 1.0 - out);
            look.turning.draw_load(pen, spec, art, lift);
        }
    }

    /// Draws the title and artist on a player: on its display, which goes
    /// dark, or on the tape, which takes them with it.
    fn draw_song(&self, pen: &mut Pen<'_, '_>, look: &Look, spec: &Spec) {
        let Some(now) = &self.now else {
            return;
        };
        let color = spec.text.unwrap_or(INK);
        let alpha = if now.playing { 1.0 } else { QUIET };
        // How far up it is, the part that shows, and how solid.
        let place = |area: Area| {
            let holds = |tape: &Area| {
                tape.x0 <= area.x0
                    && area.x1 <= tape.x1
                    && tape.y0 <= area.y0
                    && area.y1 <= tape.y1
            };
            let Some(tape) = spec.tape.filter(holds) else {
                return (0.0, area, alpha * look.loading.light());
            };
            let up = look.loading.out() * (tape.y1 - tape.y0);
            // It goes behind the top edge of the tape's bay.
            let y0 = area.y0.max(tape.y0 + up);
            (up, Area { y0, ..area }, alpha)
        };
        if let Some(line) = spec.title.map(Line::filling) {
            let (up, clip, alpha) = place(line.area);
            if clip.y0 < clip.y1 && alpha > 0.0 {
                pen.origin.1 -= up;
                look.draw_title(pen, line, (color, alpha), &now.title, clip);
                pen.origin.1 += up;
            }
        }
        if let Some(Line { area, size }) = spec.artist.map(Line::filling) {
            let at = (area.x0, area.y0 + size);
            let (up, clip, alpha) = place(area);
            if clip.y0 < clip.y1 && alpha > 0.0 {
                let ink = (color, alpha * ARTIST_ALPHA);
                pen.origin.1 -= up;
                pen.text_clipped(at, size, ink, clip, &now.artist);
                pen.origin.1 += up;
            }
        }
    }

    /// The title (scrolling if it's too long) and artist under the
    /// labels; dimmed while paused.
    fn draw_now_playing(&self, pen: &mut Pen<'_, '_>, look: &Look) {
        let Some(now) = &self.now else {
            return;
        };
        let alpha = if now.playing { 1.0 } else { QUIET };
        let clip = self.title_box();
        let line = Line {
            area: clip,
            size: TITLE_SIZE,
        };
        look.draw_title(pen, line, (INK, alpha), &now.title, clip);
        let artist_box = Area {
            y0: clip.y1,
            y1: clip.y1 + ARTIST_LINE,
            ..clip
        };
        let artist_baseline = clip.y0 + TITLE_SIZE + ARTIST_LINE;
        pen.text_clipped(
            (clip.x0, artist_baseline),
            ARTIST_SIZE,
            (INK, QUIET),
            artist_box,
            &now.artist,
        );
    }

    /// The bars and their stubs.
    fn draw_bars(&self, pen: &mut Pen<'_, '_>) {
        for (index, level) in (0_u32..).zip(self.levels) {
            let x0 = f64::from(index) * BAR_PITCH;
            let x1 = x0 + BAR_W;
            pen.fill(
                Area {
                    x0,
                    y0: HEIGHT - STUB_H,
                    x1,
                    y1: HEIGHT,
                },
                Paint {
                    color: INK,
                    alpha: TRACK,
                },
            );
            let top = HEIGHT - level.clamp(0.0, 1.0) * HEIGHT;
            if top < HEIGHT {
                let bar = Area {
                    x0,
                    y0: top,
                    x1,
                    y1: HEIGHT,
                };
                pen.fill_shaded(bar, |y| shade((HEIGHT - y) / HEIGHT));
            }
        }
    }
}

/// Makes look `number`'s parts clickable: its tape, record and arm, and
/// over them its buttons.
fn add_hits(pen: &mut Pen<'_, '_>, number: u8, look: &Look, spec: &Spec) {
    let eject = Action::PlayerButton(number, Button::Eject);
    if let Some(tape) = spec.tape {
        pen.hit(tape, eject.clone());
    }
    if let Some(disc) = spec.disc {
        let on = look.loading.is_in();
        let on = on.then_some(Action::Record(number));
        pen.hit(around(&disc), on.unwrap_or_else(|| eject.clone()));
        for area in spec.arm.iter().flat_map(|&a| look.turning.arm_areas(a)) {
            pen.hit(area, eject.clone());
        }
    }
    for key in &spec.keys {
        pen.hit(key.area, Action::PlayerButton(number, key.button));
    }
}

/// Where a record is once it's `out` of the way off.
fn lifted(disc: Spot, out: f64) -> Spot {
    let radius = disc.radius * (1.0 + LIFT * out);
    Spot { radius, ..disc }
}

/// The thumbnail's side: from the top of the bars to the bottom of the
/// artist's name (so it lines up with both).
fn thumb_side() -> f64 {
    let artist_baseline = total_height() + NOW_GAP + TITLE_SIZE + ARTIST_LINE;
    artist_baseline + ARTIST_SIZE * DESCENT
}

/// Roughly how wide `text` is at `size`.
fn text_width(text: &str, size: f64) -> f64 {
    let chars = u32::try_from(text.chars().count()).map_or(f64::MAX, f64::from);
    chars * size * CHAR_WIDTH
}

/// The frequency labels under the bars, each under its frequency; the
/// end ones line up with the edges.
fn draw_labels(pen: &mut Pen<'_, '_>) {
    let width = width();
    let baseline = HEIGHT + CPU_LABEL_GAP + CPU_LABEL_SIZE;
    let last = LABELS.len().saturating_sub(1);
    for (index, (hz, label)) in LABELS.iter().enumerate() {
        let x = band_position(*hz) * width;
        let align = match index {
            0 => Align::Left,
            i if i == last => Align::Right,
            _ => Align::Center,
        };
        pen.text((x, baseline), CPU_LABEL_SIZE, QUIET, align, label);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{BANDS, Button, Running, SHADES, Track, Visualizer, shade};

    #[test]
    fn shades_run_green_to_red() {
        assert_eq!(shade(0.0), SHADES[0].1);
        assert_eq!(shade(1.0), SHADES[3].1);
        assert_eq!(shade(0.5), SHADES[1].1);
        let between = shade(0.25);
        assert!(between.r > SHADES[0].1.r && between.r < SHADES[1].1.r);
    }

    #[test]
    fn rises_fast_and_falls_slowly() {
        let mut bars = Visualizer {
            levels: [1.0; BANDS],
            ..Visualizer::default()
        };
        bars.feed(&[0.0; 64], 48_000, Duration::from_micros(15_625));
        assert!(bars.levels.iter().all(|l| (l - 0.95).abs() < 1e-9));
        assert!(!bars.is_resting());
        for _ in 0..30 {
            bars.feed(&[0.0; 64], 48_000, Duration::from_micros(15_625));
        }
        assert!(bars.is_resting());
    }

    /// The TV is playing.
    const PLAYS: Running = Running {
        plays: true,
        winding: 0,
    };

    /// How far in player 1's `button` is, once nothing moves any more
    /// while the TV is `running`.
    fn settled(bars: &mut Visualizer, running: Running, button: Button) -> f64 {
        for _ in 0..40 {
            bars.advance_handled(Duration::from_millis(50), |_| running);
        }
        assert!(!bars.is_handled(|_| running));
        assert_eq!(bars.handled_areas(1, running).len(), 0);
        depth(bars, button)
    }

    /// How far in player 1's `button` is.
    fn depth(bars: &Visualizer, button: Button) -> f64 {
        let mut keys = bars.look(1).unwrap().keys(PLAYS);
        keys.find(|(key, ..)| key.button == button).unwrap().1
    }

    #[test]
    fn a_button_goes_in_and_out() {
        let mut bars = playing_on("cassette");
        settled(&mut bars, PLAYS, Button::Play);
        bars.press(1, Button::Forward);
        assert!(bars.is_handled(|_| PLAYS));
        assert_eq!(bars.handled_areas(1, PLAYS).len(), 1);
        bars.advance_handled(Duration::from_millis(60), |_| PLAYS);
        assert!(depth(&bars, Button::Forward) > 0.99);
        assert!(settled(&mut bars, PLAYS, Button::Forward) <= 0.0);
        // It stays in while it winds, and play comes out.
        bars.press(1, Button::Forward);
        let winds = Running {
            winding: 1,
            ..PLAYS
        };
        assert!(settled(&mut bars, winds, Button::Forward) >= 1.0);
        assert!(depth(&bars, Button::Play) <= 0.0);
        assert!(bars.is_handled(|_| PLAYS), "let out");
    }

    #[test]
    fn play_or_stop_stays_in() {
        let mut bars = playing_on("cassette");
        let stopped = Running::default();
        assert!(bars.is_handled(|_| stopped), "stop goes in");
        assert!(settled(&mut bars, stopped, Button::Stop) >= 1.0);
        assert!(depth(&bars, Button::Play) <= 0.0);
        assert!(settled(&mut bars, PLAYS, Button::Play) >= 1.0);
        assert!(depth(&bars, Button::Stop) <= 0.0);
        // Without a tape they all come out.
        bars.eject(1);
        assert!(settled(&mut bars, PLAYS, Button::Play) <= 0.0);
        assert!(settled(&mut bars, stopped, Button::Stop) <= 0.0);
        bars.eject(1);
        assert!(settled(&mut bars, PLAYS, Button::Play) >= 1.0);
        // One button for both is in while it plays.
        let mut bars = playing_on("turntable");
        assert!(settled(&mut bars, PLAYS, Button::PlayStop) >= 1.0);
        assert!(settled(&mut bars, stopped, Button::PlayStop) <= 0.0);
    }

    #[test]
    fn a_touch_pad_only_shows_the_mouse() {
        for name in ["jelly", "brat"] {
            let mut bars = playing_on(name);
            assert!(bars.springs(1), "{name}");
            // Playing, winding or a click hold nothing in.
            bars.press(1, Button::PlayStop);
            assert!(!bars.is_handled(|_| PLAYS));
            assert!(settled(&mut bars, PLAYS, Button::PlayStop) <= 0.0);
            // Only the mouse does, for as long as it's down.
            bars.hold_key(1, Button::PlayStop);
            assert!(settled(&mut bars, PLAYS, Button::PlayStop) >= 1.0);
            assert!(depth(&bars, Button::Forward) <= 0.0);
            bars.let_key_go();
            assert!(bars.is_handled(|_| PLAYS), "on its way out");
            assert!(settled(&mut bars, PLAYS, Button::PlayStop) <= 0.0);
        }
        // The others' go in on a click.
        let mut bars = playing_on("cassette");
        assert!(!bars.springs(1));
        bars.hold_key(1, Button::Forward);
        assert!(settled(&mut bars, PLAYS, Button::Forward) <= 0.0);
    }

    /// The visualizer as this player, number 1.
    fn playing_on(name: &str) -> Visualizer {
        let choice = crate::skin::Choice::named(name);
        let spec = crate::deck::load(&choice).unwrap().spec;
        let images = Vec::new();
        let mut bars = Visualizer::default();
        bars.set_decks([Some(crate::deck::Deck { spec, images })].into());
        bars
    }

    #[test]
    fn a_record_comes_off_after_the_arm() {
        let mut bars = playing_on("turntable");
        let track = Track {
            playing: true,
            part: None,
        };
        let frames = |bars: &mut Visualizer| {
            for _ in 0..40 {
                bars.advance(Duration::from_millis(50), |_| track);
                bars.advance_handled(Duration::from_millis(50), |_| PLAYS);
            }
        };
        frames(&mut bars);
        assert!(!bars.is_resting() && bars.is_loaded(1));
        bars.eject(1);
        bars.advance_handled(Duration::from_secs(1), |_| PLAYS);
        assert!(bars.looks[1].loading.out() <= 0.0, "the arm's on it");
        assert_ne!(bars.moving_areas(1).len(), 0);
        frames(&mut bars);
        assert!(bars.is_resting() && !bars.is_loaded(1));
        assert!(bars.moving_areas(1).is_empty(), "off");
        assert!(!bars.hold(1), "nothing to scratch");
        bars.eject(1);
        assert!(!bars.moving_areas(1).is_empty(), "listens again");
        frames(&mut bars);
        assert!(!bars.is_resting() && !bars.is_handled(|_| PLAYS));
    }

    #[test]
    fn each_of_the_same_player_is_its_own() {
        let mut bars = playing_on("turntable");
        bars.set_copies(vec![1, 1]);
        bars.eject(2);
        assert!(bars.is_loaded(1) && !bars.is_loaded(2));
        // Only the second one's TV plays, but it holds no record.
        let running = |look| if look == 1 { PLAYS } else { Running::default() };
        for _ in 0..40 {
            bars.advance_handled(Duration::from_millis(50), running);
        }
        assert!(depth(&bars, Button::PlayStop) >= 1.0);
        let second = bars.look(2).unwrap().depths.clone();
        assert!(second.iter().all(|depth| *depth <= 0.0));
        // The widgets were only made again.
        bars.set_copies(vec![1, 1]);
        assert!(bars.is_loaded(1) && !bars.is_loaded(2));
    }

    #[test]
    fn scratching_turns_the_record() {
        let mut bars = playing_on("turntable");
        assert!(bars.has_records() && !playing_on("cassette").has_records());
        settled(&mut bars, PLAYS, Button::PlayStop);
        assert!(bars.turn_held((9.0, 0.0)).is_none());
        assert!(bars.hold(1));
        assert_eq!(bars.turn_held((90.0, 0.0)), Some(0.0));
        // A quarter turn back, of one that takes 1.8 seconds.
        let back = bars.turn_held((0.0, -90.0)).unwrap();
        assert!((back + 0.4545).abs() < 1e-3, "{back}");
        assert_eq!(bars.handled_areas(1, PLAYS).len(), 1);
        assert_eq!(bars.release(), Some(back));
        assert!(bars.release().is_none());
        assert!(!playing_on("cassette").hold(1), "a tape");
    }

    #[test]
    fn looks_are_their_own() {
        let mut bars = Visualizer::default();
        let deck = |name| {
            let choice = crate::skin::Choice::named(name);
            let spec = crate::deck::load(&choice).unwrap().spec;
            let images = Vec::new();
            crate::deck::Deck { spec, images }
        };
        let decks = [Some("turntable"), None, Some("portable")];
        bars.set_decks(decks.map(|name| name.map(deck)).into());
        let plain = bars.size(0);
        assert_eq!(bars.size(1).0, 400.0);
        assert_eq!(bars.size(2), plain, "one that didn't load");
        assert_eq!(bars.size(3).0, 215.0);
    }

    #[test]
    fn a_record_plays_on_through_silence() {
        let choice = crate::skin::Choice::named("turntable");
        let spec = crate::deck::load(&choice).unwrap().spec;
        let images = Vec::new();
        let mut bars = Visualizer::default();
        bars.set_decks([Some(crate::deck::Deck { spec, images })].into());
        let mut track = Track {
            playing: true,
            part: Some(500),
        };
        let mut two_seconds = |track| {
            for _ in 0..40 {
                bars.advance(Duration::from_millis(50), |_| track);
            }
            bars.is_resting()
        };
        assert!(!two_seconds(track), "silent, but playing");
        track.playing = false;
        assert!(two_seconds(track), "paused: the arm goes back");
    }
}
