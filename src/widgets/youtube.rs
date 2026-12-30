//! The `YouTube` widget: the video's still picture (or the channel's
//! name) with a play button, a row of text buttons and the channel and
//! volume dials, usually on a TV (`crate::tv`). While a
//! video plays, the player's window (`wallflex-player.exe`), cut to the
//! screen's shape, covers the picture; the rest stays, so nothing is
//! ever drawn over the video. The app acts on the clicks; this only
//! draws.

/// Turning the TV on and off.
mod power;

use std::time::Duration;

use self::power::Power;
use super::{Action, Align, HEAD_SIZE, INK, Pen, QUIET, visualizer};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::image::Image;
use crate::player::{Shape, VOLUME_MAX};
use crate::source::{Channel, Source, Tuned};
use crate::tv::{Dial, Spec, Tv};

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
/// Clickable room either side of a button's text.
const BUTTON_PAD: f64 = 8.0;
/// Opacity of the empty video area.
const EMPTY: f64 = 0.08;
/// The play button's radius.
const DISC: f64 = 24.0;
/// The play triangle's size: from its middle to each side.
const MARK: f64 = 5.5;
/// Opacity of the play button's disc at rest and under the pointer.
const DISC_ALPHA: (f64, f64) = (0.6, 0.85);
/// The button that plays the link on the clipboard.
const PASTE: &str = "PASTE LINK";
/// The button that closes the player.
const CLOSE: &str = "CLOSE";
/// The button that opens the channel's website, to sign in there.
const SIGN_IN: &str = "SIGN IN";
/// Shown before there's anything to play.
const HINT: &str = "COPY A VIDEO LINK, THEN CLICK PASTE LINK";
/// Shown when the channel dial has nowhere to go.
const NO_CHANNELS: &str = "ADD CHANNELS IN THE SETTINGS";
/// The buttons for a TV without that dial.
const TURN_BUTTONS: [(&str, Knob, Turn); 4] = [
    ("CH-", Knob::Channel, Turn::Down),
    ("CH+", Knob::Channel, Turn::Up),
    ("VOL-", Knob::Volume, Turn::Down),
    ("VOL+", Knob::Volume, Turn::Up),
];
/// How much one step of the volume dial changes it.
const VOLUME_STEP: u8 = 5;
/// How far a dial turns to each side of straight up, in degrees.
const SWEEP: f64 = 135.0;
/// Where the channel dial points when what's on isn't a channel.
const OFF_CHANNEL: f64 = -165.0;
/// A dial's pointer: from and to, as shares of the dial's radius.
const POINTER: (f64, f64) = (0.12, 0.38);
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
/// How bright a hologram's projector is while it's off.
const PROJECTOR_OFF: f64 = 0.45;
/// Bars that move with the sound.
const BARS: usize = 12;
/// A bar's width as a share of the distance from one to the next.
const BAR_SHARE: f64 = 0.6;
/// The lowest a bar gets, as a share of the tallest.
const BAR_LOW: f64 = 0.06;
/// A one-coloured bar's opacity at its lowest and tallest.
const BAR_ALPHA: (f64, f64) = (0.4, 1.0);
/// A lamp's height as a share of the distance from one to the next.
const LAMP_SHARE: f64 = 0.7;
/// Opacity of a lamp that's off.
const LAMP_OFF: f64 = 0.16;
/// How far below the play button the channel's name is.
const NAME_DROP: f64 = 28.0;
/// The channel name's size on the screen.
const NAME_SIZE: f64 = 16.0;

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

/// The widget's state.
#[derive(Default)]
pub struct YoutubeUi {
    /// What the play button plays.
    source: Option<Source>,
    /// The channel dial's channels.
    channels: Vec<Channel>,
    /// The volume, 0 to [`VOLUME_MAX`].
    volume: u8,
    /// The still picture and its address.
    picture: Option<(String, Image)>,
    /// The picture address last asked for.
    asked: Option<String>,
    /// A video is open in the player.
    playing: bool,
    /// What went wrong with the last click.
    note: Option<&'static str>,
    /// The button under the pointer.
    hover: Option<Action>,
    /// The TV round the video.
    tv: Option<Tv>,
    /// Whether the TV is on, if it has a power button.
    power: Power,
}

impl YoutubeUi {
    /// Changes what the play button plays.
    pub fn set_source(&mut self, source: Option<Source>) {
        self.source = source;
        self.note = None;
    }

    /// What the play button plays.
    pub fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    /// Sets what plays and the volume.
    pub fn set_tuned(&mut self, tuned: Tuned) {
        self.volume = tuned.volume;
        self.power = Power::settled(tuned.off);
        self.set_source(tuned.source);
    }

    /// What plays and the volume.
    pub fn tuned(&self) -> Tuned {
        Tuned {
            source: self.source.clone(),
            volume: self.volume,
            off: self.power.is_off(),
        }
    }

    /// The TV's power; one without a power button is always on.
    fn power(&self) -> Power {
        let button = self.tv.as_ref().is_some_and(|tv| tv.spec.has_power());
        if button { self.power } else { Power::default() }
    }

    /// Whether the TV is off, or on its way there.
    pub fn is_off(&self) -> bool {
        self.power().is_off()
    }

    /// Starts turning the TV on or off.
    pub fn switch_power(&mut self) {
        self.power.switch();
        self.note = None;
    }

    /// Moves the TV's turning on or off along by `elapsed`. Returns
    /// whether there's more.
    pub fn advance_power(&mut self, elapsed: Duration) -> bool {
        self.power.advance(elapsed)
    }

    /// The part that changes while the TV turns on or off, in the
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
        tv.spec.bars(width).filter(|_| self.power().is_ready())
    }

    /// Whether a video is open.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Changes the channel dial's channels.
    pub fn set_channels(&mut self, channels: Vec<Channel>) {
        self.channels = channels;
    }

    /// Turns a dial `steps` steps. The channels go round; the volume
    /// stops at its ends. Returns whether it changed anything.
    pub fn turn(&mut self, knob: Knob, turn: Turn, steps: u8) -> bool {
        match knob {
            Knob::Volume => {
                let by = VOLUME_STEP.saturating_mul(steps);
                let volume = match turn {
                    Turn::Down => self.volume.saturating_sub(by),
                    Turn::Up => self.volume.saturating_add(by).min(VOLUME_MAX),
                };
                let changed = volume != self.volume;
                self.volume = volume;
                changed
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
                let Some(channel) = self.channels.get(next) else {
                    self.note = Some(NO_CHANNELS);
                    return false;
                };
                let source = Some(channel.source.clone());
                let changed = source != self.source;
                self.set_source(source);
                changed
            }
        }
    }

    /// Which channel is on, counting from 0.
    fn tuned_channel(&self) -> Option<usize> {
        let source = self.source.as_ref()?;
        self.channels.iter().position(|c| c.source == *source)
    }

    /// What's on, in words: `CH 2 NEWS`.
    fn station(&self) -> Option<String> {
        let source = self.source.as_ref()?;
        let at = self.tuned_channel();
        let Some((at, channel)) = at.and_then(|at| {
            let channel = self.channels.get(at)?;
            Some((at, channel))
        }) else {
            return Some(source.label().to_uppercase());
        };
        let number = at.saturating_add(1);
        Some(format!("CH {number} {}", channel.name.to_uppercase()))
    }

    /// Notes whether a video is open.
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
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
                        | Action::YoutubePaste
                        | Action::YoutubeClose
                        | Action::YoutubeSignIn
                        | Action::YoutubePower
                        | Action::YoutubeTurn(..)
                )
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
        let url = self.source.as_ref()?.thumbnail_url()?;
        if self.asked.as_ref() == Some(&url) {
            return None;
        }
        self.asked = Some(url.clone());
        Some(url)
    }

    /// Takes a downloaded picture if it's this widget's; else gives it
    /// back.
    pub fn add_image(
        &mut self,
        url: String,
        image: Image,
    ) -> Option<(String, Image)> {
        if self.asked.as_ref() == Some(&url) {
            self.picture = Some((url, image));
            None
        } else {
            Some((url, image))
        }
    }

    /// Puts the video in a TV, or takes it out (`None`).
    pub fn set_tv(&mut self, tv: Option<Tv>) {
        self.tv = tv;
    }

    /// The shape the video is cut to.
    pub fn shape(&self) -> Shape {
        self.tv.as_ref().map(|tv| tv.spec.shape).unwrap_or_default()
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
        [play, frame.row].into_iter().chain(dials).collect()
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
            power: self.tv.as_ref().and_then(|tv| tv.spec.power(width)),
            line: self.tv.as_ref().and_then(|tv| tv.spec.folds_into(width)),
        }
    }

    /// Draws the widget, for a video `width` units wide. `levels` is how
    /// loud each band of the sound is, for a TV with bars.
    pub(super) fn draw(
        &self,
        pen: &mut Pen<'_, '_>,
        width: u16,
        levels: &[f64],
    ) {
        let frame = self.frame(width);
        let power = self.power();
        if let Some(tv) = &self.tv {
            self.draw_tv(pen, tv, &frame);
        } else {
            // An empty area shows as a faint box.
            let (color, alpha) = (INK, EMPTY);
            pen.fill(frame.video, Paint { color, alpha });
            if let Some(image) = self.still() {
                pen.image_area(widescreen(frame.video), image);
            }
        }
        if power.is_ready() {
            self.draw_buttons(pen, &frame);
        }
        if let Some(tv) = &self.tv
            && let Some(area) = self.bars_area(width)
        {
            draw_bars(pen, area, &tv.spec, levels);
        }
        // A hologram's dials are gone while it's off.
        if power.is_ready() || frame.line.is_none() {
            let dials = [
                (frame.dials.0, Knob::Channel),
                (frame.dials.1, Knob::Volume),
            ];
            for (dial, knob) in dials {
                if let Some(dial) = dial {
                    self.draw_dial(pen, dial, knob);
                }
            }
        }
        if let Some(button) = frame.power {
            let color = self.pointer(self.hover == Some(Action::YoutubePower));
            power::draw_sign(pen, button, Paint { color, alpha: 1.0 });
            pen.hit(square(button), Action::YoutubePower);
        }
    }

    /// Draws the TV and what's on its screen, however far off it is.
    fn draw_tv(&self, pen: &mut Pen<'_, '_>, tv: &Tv, frame: &Frame) {
        let (set, power) = (frame.set, self.power());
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
        if self.source.is_some() {
            let hovered = self.hover == Some(Action::YoutubePlay);
            let alpha = if hovered { DISC_ALPHA.1 } else { DISC_ALPHA.0 };
            pen.circle(middle, DISC, Rgb::BLACK, alpha);
            pen.play_mark(middle, MARK);
            pen.hit(video, Action::YoutubePlay);
            if self.still().is_none()
                && let Some(station) = self.station()
            {
                let at = (middle.0, middle.1 + DISC + NAME_DROP);
                let text = fit(&station, NAME_SIZE, video.x1 - video.x0);
                pen.text(at, NAME_SIZE, 1.0, Align::Center, &text);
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

    /// How far a dial is turned, in degrees clockwise from straight up.
    fn angle(&self, knob: Knob) -> f64 {
        let share = match knob {
            Knob::Volume => f64::from(self.volume) / f64::from(VOLUME_MAX),
            Knob::Channel => {
                let Some(at) = self.tuned_channel() else {
                    return OFF_CHANNEL;
                };
                let last = self.channels.len().saturating_sub(1).max(1);
                super::count_to_f64(at) / super::count_to_f64(last)
            }
        };
        (share * 2.0 - 1.0) * SWEEP
    }

    /// A dial's pointer (the TV's picture has the rest), and its halves
    /// to click while the TV is on: left for down, right for up.
    fn draw_dial(&self, pen: &mut Pen<'_, '_>, dial: Dial, knob: Knob) {
        let (x, y) = dial.centre;
        let (sin, cos) = self.angle(knob).to_radians().sin_cos();
        let at = |share: f64| {
            let reach = dial.radius * share;
            (x + sin * reach, y - cos * reach)
        };
        let hovered = matches!(
            self.hover,
            Some(Action::YoutubeTurn(over, _)) if over == knob
        );
        let color = self.pointer(hovered);
        pen.line_width(
            &[at(POINTER.0), at(POINTER.1)],
            dial.radius * POINTER_WIDTH,
            Paint { color, alpha: 1.0 },
        );
        if !self.power().is_ready() {
            return;
        }
        let whole = square(dial);
        let left = Area { x1: x, ..whole };
        let right = Area { x0: x, ..whole };
        pen.hit(left, Action::YoutubeTurn(knob, Turn::Down));
        pen.hit(right, Action::YoutubeTurn(knob, Turn::Up));
    }

    /// The current video's still picture, once it's here.
    fn still(&self) -> Option<&Image> {
        let url = self.source.as_ref()?.thumbnail_url()?;
        let (of, image) = self.picture.as_ref()?;
        (*of == url).then_some(image)
    }

    /// The buttons, and between them any note, what the dial under the
    /// pointer does, or what's on; all sized to the row.
    fn draw_row(&self, pen: &mut Pen<'_, '_>, frame: &Frame) {
        let row = frame.row;
        let size = ((row.y1 - row.y0) / ROW_H)
            .clamp(TEXT_RANGE.0, TEXT_RANGE.1)
            * HEAD_SIZE;
        let left = row.x0 + BUTTON_PAD;
        self.button(pen, row, (left, size), PASTE, Action::YoutubePaste);
        let mut x = left + text_width(PASTE, size) + BUTTON_PAD * 2.0;
        let mut end = row.x1;
        let signs_in = self.source.as_ref().is_some_and(Source::has_sign_in);
        let last = if self.playing {
            Some((CLOSE, Action::YoutubeClose))
        } else {
            signs_in.then_some((SIGN_IN, Action::YoutubeSignIn))
        };
        if let Some((text, action)) = last {
            let at = row.x1 - text_width(text, size) - BUTTON_PAD;
            self.button(pen, row, (at, size), text, action);
            end = at - BUTTON_PAD;
        }
        if self.note.is_none() {
            for (text, knob, turn) in TURN_BUTTONS {
                let missing = match knob {
                    Knob::Channel => {
                        frame.dials.0.is_none() && !self.channels.is_empty()
                    }
                    Knob::Volume => frame.dials.1.is_none(),
                };
                if missing {
                    let action = Action::YoutubeTurn(knob, turn);
                    self.button(pen, row, (x, size), text, action);
                    x += text_width(text, size) + BUTTON_PAD * 2.0;
                }
            }
        }
        if let Some(text) = self.row_text() {
            let text = fit(&text, size, end - x);
            let alpha = if self.note.is_some() { 1.0 } else { QUIET };
            let baseline = baseline(row, size);
            pen.text((x, baseline), size, alpha, Align::Left, &text);
        }
    }

    /// What the row says.
    fn row_text(&self) -> Option<String> {
        if let Some(note) = self.note {
            return Some(note.to_owned());
        }
        let Some(Action::YoutubeTurn(knob, turn)) = self.hover else {
            return self.station();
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

    /// One text button in `row`, starting at `x`, brighter under the
    /// pointer.
    fn button(
        &self,
        pen: &mut Pen<'_, '_>,
        row: Area,
        (x, size): (f64, f64),
        text: &str,
        action: Action,
    ) {
        let hovered = self.hover.as_ref() == Some(&action);
        let alpha = if hovered { 1.0 } else { QUIET };
        pen.text((x, baseline(row, size)), size, alpha, Align::Left, text);
        pen.hit(
            Area {
                x0: x - BUTTON_PAD,
                x1: x + text_width(text, size) + BUTTON_PAD,
                ..row
            },
            action,
        );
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
    dials: (Option<Dial>, Option<Dial>),
    /// The power button, if the TV has one.
    power: Option<Dial>,
    /// The height a hologram folds into.
    line: Option<f64>,
}

/// Draws bars as tall as the sound is loud in `area`, low sounds on the
/// left, in the TV's style: in one colour or shaded like the
/// visualizer's, and plain or stacks of lamps.
fn draw_bars(pen: &mut Pen<'_, '_>, area: Area, spec: &Spec, levels: &[f64]) {
    let count = super::count_to_f64(BARS);
    let pitch = (area.x1 - area.x0) / (count - 1.0 + BAR_SHARE);
    let tall = area.y1 - area.y0;
    // Several bands share a bar; it follows the loudest.
    let band = |bar: usize| {
        let bands = bar.saturating_mul(levels.len());
        bands.checked_div(BARS).unwrap_or(0)
    };
    for bar in 0..BARS {
        let bands = levels.get(band(bar)..band(bar.saturating_add(1)));
        let bands = bands.unwrap_or_default().iter().copied();
        let level = bands.fold(0.0, f64::max);
        let x0 = area.x0 + super::count_to_f64(bar) * pitch;
        let whole = Area {
            x0,
            x1: x0 + pitch * BAR_SHARE,
            ..area
        };
        if let Some(lamps) = spec.bars_lamps {
            draw_lamps(pen, whole, (lamps, spec.bars_color), level);
            continue;
        }
        let level = level.max(BAR_LOW);
        let bar = Area {
            y0: area.y1 - tall * level,
            ..whole
        };
        if let Some(color) = spec.bars_color {
            let (low, high) = BAR_ALPHA;
            let alpha = low + (high - low) * level;
            pen.fill(bar, Paint { color, alpha });
        } else {
            pen.fill_shaded(bar, |y| visualizer::shade((area.y1 - y) / tall));
        }
    }
}

/// Draws one bar as a stack of `lamps`, like an old level meter's: lit
/// from the bottom up to `level`, the rest faint.
fn draw_lamps(
    pen: &mut Pen<'_, '_>,
    bar: Area,
    (lamps, color): (u8, Option<Rgb>),
    level: f64,
) {
    let count = f64::from(lamps);
    let pitch = (bar.y1 - bar.y0) / (count - 1.0 + LAMP_SHARE);
    for lamp in (0..lamps).map(f64::from) {
        let y1 = bar.y1 - lamp * pitch;
        let area = Area {
            y0: y1 - pitch * LAMP_SHARE,
            y1,
            ..bar
        };
        // A lamp comes on once the sound is halfway up it.
        let lit = level * count > lamp + 0.5;
        let alpha = if lit { 1.0 } else { LAMP_OFF };
        let shade = || visualizer::shade(lamp / (count - 1.0));
        let color = color.unwrap_or_else(shade);
        pen.fill(area, Paint { color, alpha });
    }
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
fn square(dial: Dial) -> Area {
    let (x, y) = dial.centre;
    Area {
        x0: x - dial.radius,
        y0: y - dial.radius,
        x1: x + dial.radius,
        y1: y + dial.radius,
    }
}

#[cfg(test)]
mod tests {
    use crate::canvas::{Area, Canvas};
    use crate::color::Rgb;
    use crate::image::Image;
    use crate::player::Shape;
    use crate::source::{Channel, Source};
    use crate::tv::{Choice, Tv};
    use crate::widgets::{Action, Dashboard, Drawing, Knob, Pen, Turn, Widget};

    /// The widget drawn at one pixel a unit.
    const WIDGET: Widget = Widget::Youtube(400);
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
        let buttons = [Action::YoutubePaste, down, up];
        assert_eq!(actions(&dashboard), buttons);
        dashboard.youtube.set_source(Source::parse("youtu.be/abc"));
        let shown = actions(&dashboard);
        assert_eq!(shown.first(), Some(&Action::YoutubePlay));
        assert_eq!(shown[1..], buttons);
        dashboard.youtube.set_source(Source::parse("kick.com/abc"));
        assert!(actions(&dashboard).contains(&Action::YoutubeSignIn));
        dashboard.youtube.set_playing(true);
        let shown = actions(&dashboard);
        assert!(shown.contains(&Action::YoutubeClose));
        assert!(!shown.contains(&Action::YoutubeSignIn));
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
        let tv = &mut dashboard.youtube;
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
        let tv = &mut dashboard.youtube;
        assert!((tv.angle(Knob::Channel) + 135.0).abs() < 1e-9);
        tv.set_source(Source::parse("youtu.be/abc"));
        assert_eq!(tv.station().unwrap(), "YOUTUBE");
        assert!(tv.turn(Knob::Channel, Turn::Down, 1));
        assert!((tv.angle(Knob::Channel) - 135.0).abs() < 1e-9);
    }

    #[test]
    fn the_volume_dial_stops_at_its_ends() {
        let mut dashboard = Dashboard::default();
        let tv = &mut dashboard.youtube;
        assert!(!tv.turn(Knob::Volume, Turn::Down, 1));
        assert!(tv.turn(Knob::Volume, Turn::Up, 2));
        assert_eq!(tv.tuned().volume, 10);
        assert!(tv.turn(Knob::Volume, Turn::Up, 200));
        assert_eq!(tv.tuned().volume, 100);
        assert!(!tv.turn(Knob::Volume, Turn::Up, 1));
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

    /// Turns the TV on or off and waits until it has.
    fn switch(dashboard: &mut Dashboard) {
        dashboard.youtube.switch_power();
        let time = std::time::Duration::from_secs(5);
        assert!(!dashboard.youtube.advance_power(time));
    }

    #[test]
    fn only_the_power_button_works_while_off() {
        let mut dashboard = in_a_tv(0);
        dashboard.youtube.set_source(Source::parse("youtu.be/abc"));
        assert!(actions(&dashboard).len() > 1);
        dashboard.youtube.switch_power();
        assert_eq!(actions(&dashboard), [Action::YoutubePower], "at once");
        switch(&mut dashboard);
        assert!(!dashboard.youtube.is_off());
        switch(&mut dashboard);
        assert_eq!(actions(&dashboard), [Action::YoutubePower]);
        assert!(dashboard.youtube.tuned().off);
        // Without a power button there'd be no way back on.
        dashboard.youtube.set_tv(None);
        assert!(!dashboard.youtube.is_off());
        assert!(actions(&dashboard).contains(&Action::YoutubePlay));
    }

    #[test]
    fn a_hologram_has_bars_and_only_its_base_when_off() {
        let mut dashboard = in_a_tv(0);
        dashboard.youtube.set_tv(Some(Tv {
            spec: Choice::new("hologram").unwrap().load().unwrap().spec,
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
    fn lamps_light_from_the_bottom() {
        let mut pixels = vec![0_u32; 10 * 90];
        let mut lit = |level: f64| {
            let mut canvas = Canvas::new(10, 90, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            let area = Area {
                x0: 0.0,
                y0: 0.0,
                x1: 10.0,
                y1: 90.0,
            };
            let mut pen = Pen {
                canvas: &mut canvas,
                scale: 1.0,
                background: Rgb::BLACK,
                origin: (0.0, 0.0),
                labels: Vec::new(),
                hits: Vec::new(),
            };
            super::draw_lamps(&mut pen, area, (3, Some(super::INK)), level);
            // The middles of the lamps, bottom first.
            [77, 44, 12].map(|row| pixels[row * 10 + 5] & 0xFF > 0x80)
        };
        assert_eq!(lit(0.0), [false; 3]);
        assert_eq!(lit(0.5), [true, false, false]);
        assert_eq!(lit(1.0), [true; 3]);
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
        dashboard.youtube.set_source(Source::parse("youtu.be/abc"));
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
            .youtube
            .set_source(Source::parse("youtu.be/other"));
        assert_ne!(render(&dashboard).0[CORNER] & 0xFF_FFFF, 0xFF_0000);
    }

    #[test]
    fn highlights_only_its_own_buttons() {
        let mut dashboard = Dashboard::default();
        let widget = &mut dashboard.youtube;
        assert!(widget.set_hover(Some(&Action::YoutubePaste)));
        assert!(!widget.set_hover(Some(&Action::YoutubePaste)));
        assert!(widget.set_hover(None));
        assert!(!widget.set_hover(Some(&Action::OpenGuides)));
    }

    /// A widget in the built-in TV, whose picture is all `pixel`.
    fn in_a_tv(pixel: u32) -> Dashboard {
        let mut dashboard = Dashboard::default();
        dashboard.youtube.set_tv(Some(Tv {
            spec: Choice::default().load().unwrap().spec,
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
        let video = dashboard.youtube.video_area(400);
        assert!((video.x1 - video.x0 - 400.0).abs() < 1e-9);
        assert!(video.x0 > 0.0 && video.x1 < width);
        assert!(video.y0 > 0.0 && video.y1 < height);
        assert_ne!(dashboard.youtube.shape(), Shape::default());
        dashboard.youtube.set_tv(None);
        assert_eq!(dashboard.size(WIDGET), (400.0, 249.0));
        assert_eq!(dashboard.youtube.shape(), Shape::default());
    }

    #[test]
    fn a_tv_is_drawn_over_the_still_picture() {
        let green = in_a_tv(0xFF00_FF00);
        let mut pixels = vec![0_u32; 625 * 475];
        let mut canvas = Canvas::new(625, 475, &mut pixels).unwrap();
        green.draw(WIDGET, &mut canvas, 1.0, Rgb::BLACK);
        // All but the dials' pointers and the level meter.
        let other = pixels.iter().filter(|p| **p & 0xFF_FFFF != 0xFF00);
        assert!(other.count() < 3_000);
    }
}
