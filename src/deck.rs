//! The record and tape players the music visualizer can be: pictures
//! with a description of what's where (`crate::skin`). The widget draws
//! what moves: the bars, a record's label, a tonearm, a tape's reels.

use std::borrow::Cow;
use std::path::Path;

use serde::Deserialize;

use crate::canvas::Area;
use crate::color::Rgb;
use crate::image::Image;
use crate::skin::{self, Choice, Kind, Meter, Spot, area, color, scaled, spot};

/// The players' kind.
const KIND: Kind = Kind {
    what: "player",
    folder: "Players",
    built_in: &BUILT_IN,
};
/// The built-in players: name, description file and picture.
const BUILT_IN: [skin::BuiltIn; 12] = [
    (
        "turntable",
        include_str!("../assets/players/turntable.toml"),
        include_bytes!("../assets/players/turntable.png"),
    ),
    (
        "portable",
        include_str!("../assets/players/portable.toml"),
        include_bytes!("../assets/players/portable.png"),
    ),
    (
        "cassette",
        include_str!("../assets/players/cassette.toml"),
        include_bytes!("../assets/players/cassette.png"),
    ),
    (
        "eight-track",
        include_str!("../assets/players/eight-track.toml"),
        include_bytes!("../assets/players/eight-track.png"),
    ),
    (
        "hologram",
        include_str!("../assets/players/hologram.toml"),
        include_bytes!("../assets/players/hologram.png"),
    ),
    (
        "jelly",
        include_str!("../assets/players/jelly.toml"),
        include_bytes!("../assets/players/jelly.png"),
    ),
    (
        "brat",
        include_str!("../assets/players/brat.toml"),
        include_bytes!("../assets/players/brat.png"),
    ),
    (
        "cd-player",
        include_str!("../assets/players/cd-player.toml"),
        include_bytes!("../assets/players/cd-player.png"),
    ),
    (
        "deco",
        include_str!("../assets/players/deco.toml"),
        include_bytes!("../assets/players/deco.png"),
    ),
    (
        "pirate",
        include_str!("../assets/players/pirate.toml"),
        include_bytes!("../assets/players/pirate.png"),
    ),
    (
        "west",
        include_str!("../assets/players/west.toml"),
        include_bytes!("../assets/players/west.png"),
    ),
    (
        "beach",
        include_str!("../assets/players/beach.toml"),
        include_bytes!("../assets/players/beach.png"),
    ),
];
/// What's behind a tape or record unless the description says.
const EMPTY: Rgb = Rgb {
    r: 0x14,
    g: 0x14,
    b: 0x15,
};
/// Widths a player may have, in design units.
const WIDTH_RANGE: std::ops::RangeInclusive<u16> = 100..=1_000;

/// A player's description and its picture file, not yet decoded.
#[derive(Debug)]
pub struct Source {
    /// The description, in design units.
    pub spec: Spec,
    /// The PNG file.
    pub png: Cow<'static, [u8]>,
}

/// What's where on a player, in design units.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// What to call it in the settings app.
    pub label: String,
    /// The picture's width and height in pixels.
    pixels: (u32, u32),
    /// Its width and height.
    pub size: (f64, f64),
    /// Where the bars go.
    pub bars: Option<Area>,
    /// How they look.
    pub meter: Meter,
    /// Where the song's title and artist go.
    pub title: Option<Area>,
    /// Where the artist goes.
    pub artist: Option<Area>,
    /// The colour of both.
    pub text: Option<Rgb>,
    /// Where the album art goes, on a tape.
    pub cover: Option<Area>,
    /// A record's label: the album art, turning.
    pub record: Option<Spot>,
    /// A tape's reels, turning.
    pub reels: Vec<Spot>,
    /// A record player's arm.
    pub arm: Option<Arm>,
    /// Lamps of which one is lit, the next one with each song.
    pub lights: Vec<Spot>,
    /// Its buttons.
    pub keys: Vec<Key>,
    /// Where the tape is that can be taken out.
    pub tape: Option<Area>,
    /// The record that can be taken off or scratched.
    pub disc: Option<Spot>,
    /// The colour of what's behind either.
    pub empty: Rgb,
}

/// What one of a player's buttons does to the TV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Plays what it's set to.
    Play,
    /// Stops it.
    Stop,
    /// Stops it if it's playing, else plays it.
    PlayStop,
    /// Goes back in it, as [`Wind`] says.
    Rewind,
    /// Goes on in it, likewise.
    Forward,
    /// Takes the player's own tape or record out, or puts it back.
    Eject,
}

/// What rewind and fast forward do to what's on the TV.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wind {
    /// Skip a few seconds.
    #[default]
    Skip,
    /// Wind until it's pressed again, as a tape does.
    Fast,
    /// Go to the video before or after.
    Video,
}

/// What stopping does to what's on the TV.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stop {
    /// Pauses it, so playing carries on from there.
    #[default]
    Pause,
    /// Closes it, so playing starts it again.
    Close,
}

/// What the players' buttons do, where there's a choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    /// Rewind and fast forward.
    pub wind: Wind,
    /// Stop, and the button that both plays and stops.
    pub stop: Stop,
}

/// Where a button is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    /// What it does.
    pub button: Button,
    /// The part of the picture that's pressed in.
    pub area: Area,
    /// How round its corners are.
    pub corner: f64,
}

/// A record player's arm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    /// What it turns about.
    pub pivot: (f64, f64),
    /// From there to the needle.
    pub length: f64,
    /// Where it rests and where it plays, in degrees from straight down
    /// toward the left.
    pub angles: (f64, f64),
    /// Where it is at the end of a record; the same as where it plays if
    /// it stays there.
    pub end: f64,
}

/// A player ready to draw.
pub struct Deck {
    /// What's where.
    pub spec: Spec,
    /// Its picture, once for each width it's shown at, so frames only
    /// copy pixels: scaling it for each one cost over 1% of the CPU.
    pub images: Vec<Image>,
}

impl Deck {
    /// The picture closest to `width` pixels wide.
    pub fn image(&self, width: f64) -> Option<&Image> {
        skin::closest(&self.images, width)
    }
}

impl Spec {
    /// Whether it has a button that stops.
    pub fn stops(&self) -> bool {
        let stops =
            |key: &Key| matches!(key.button, Button::Stop | Button::PlayStop);
        self.keys.iter().any(stops)
    }

    /// Whether it has a rewind or fast forward button.
    pub fn winds(&self) -> bool {
        let winds =
            |key: &Key| matches!(key.button, Button::Rewind | Button::Forward);
        self.keys.iter().any(winds)
    }

    /// The size to decode the picture at when the player is shown
    /// `pixels` wide: no bigger than it is.
    pub fn decode_size(&self, pixels: u32) -> (u32, u32) {
        skin::decode_size(self.pixels, pixels)
    }
}

/// Reads a player's description and picture file.
///
/// # Errors
///
/// What's wrong with it, ready to show the user.
pub fn load(choice: &Choice) -> Result<Source, String> {
    choice.load(&KIND, |text, png| {
        let spec = parse(text, &png)?;
        Ok(Source { spec, png })
    })
}

/// The players to choose from: the built-in ones, then the working ones
/// in the `Players` folder in `dir`, by name.
pub fn list(dir: Option<&Path>) -> Vec<(String, Spec)> {
    skin::list(&KIND, dir)
        .into_iter()
        .filter_map(|choice| {
            let spec = load(&choice).ok()?.spec;
            Some((choice.name().to_owned(), spec))
        })
        .collect()
}

/// A player's TOML file, as written. Places are in picture pixels: left,
/// top, width and height, or middle (across, down) and radius.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDeck {
    /// What to call it in the settings app.
    name: String,
    /// How wide it's shown, in design units.
    width: u16,
    /// The bars that move with the sound.
    bars: Option<[u32; 4]>,
    /// How many there are.
    bars_count: Option<u8>,
    /// How many lamps make up each (plain bars if left out).
    bars_lamps: Option<u8>,
    /// Their colour, `"#RRGGBB"`.
    bars_color: Option<String>,
    /// The song's title.
    title: Option<[u32; 4]>,
    /// Its artist.
    artist: Option<[u32; 4]>,
    /// The colour of both, `"#RRGGBB"`.
    text: Option<String>,
    /// The album art on a tape.
    cover: Option<[u32; 4]>,
    /// A record's label.
    record: Option<[u32; 3]>,
    /// A tape's reels.
    #[serde(default)]
    reels: Vec<[u32; 3]>,
    /// A record player's arm: its pivot (across, down) and length.
    arm: Option<[u32; 3]>,
    /// Where the arm rests and plays, in degrees from straight down
    /// toward the left.
    #[serde(default)]
    arm_angles: [i16; 2],
    /// Where the arm is at the end of a record.
    arm_end: Option<i16>,
    /// Lamps of which one is lit.
    #[serde(default)]
    lights: Vec<[u32; 3]>,
    /// The button that plays the TV.
    play: Option<[u32; 4]>,
    /// The one that stops it.
    stop: Option<[u32; 4]>,
    /// One that does both.
    play_stop: Option<[u32; 4]>,
    /// The one that goes back.
    rewind: Option<[u32; 4]>,
    /// The one that goes on.
    forward: Option<[u32; 4]>,
    /// The one that takes the tape out.
    eject: Option<[u32; 4]>,
    /// The tape that can be taken out.
    tape: Option<[u32; 4]>,
    /// The record that can be taken off or scratched.
    disc: Option<[u32; 3]>,
    /// The colour behind either, `"#RRGGBB"`.
    empty: Option<String>,
    /// How round the buttons' corners are.
    #[serde(default)]
    button_corner: u16,
}

/// Checks a description against its picture.
fn parse(text: &str, png: &[u8]) -> Result<Spec, String> {
    let raw: RawDeck = toml::from_str(text).map_err(|e| e.to_string())?;
    let pixels = skin::picture_size(png)?;
    if !WIDTH_RANGE.contains(&raw.width) {
        return Err(format!(
            "width must be from {} to {}",
            WIDTH_RANGE.start(),
            WIDTH_RANGE.end()
        ));
    }
    let scale = f64::from(raw.width) / f64::from(pixels.0);
    let place = |what: &str, at: Option<[u32; 4]>| {
        at.map(|at| Ok::<_, String>(scaled(area(what, at, pixels)?, scale)))
            .transpose()
    };
    let round = |what: &str, at: [u32; 3]| {
        Ok::<_, String>(spot(what, at, pixels)?.scaled(scale))
    };
    let rounds = |what: &str, at: Vec<[u32; 3]>| {
        at.into_iter()
            .map(|at| round(what, at))
            .collect::<Result<Vec<_>, _>>()
    };
    let [rest, play] = raw.arm_angles.map(f64::from);
    let arm = raw.arm.map(|[x, y, length]| Arm {
        pivot: (f64::from(x) * scale, f64::from(y) * scale),
        length: f64::from(length) * scale,
        angles: (rest, play),
        end: raw.arm_end.map_or(play, f64::from),
    });
    let mut keys = Vec::new();
    for (button, what, at) in [
        (Button::Play, "play", raw.play),
        (Button::Stop, "stop", raw.stop),
        (Button::PlayStop, "play_stop", raw.play_stop),
        (Button::Rewind, "rewind", raw.rewind),
        (Button::Forward, "forward", raw.forward),
        (Button::Eject, "eject", raw.eject),
    ] {
        keys.extend(place(what, at)?.map(|area| Key {
            button,
            area,
            corner: f64::from(raw.button_corner) * scale,
        }));
    }
    Ok(Spec {
        label: raw.name,
        pixels,
        size: (f64::from(raw.width), f64::from(pixels.1) * scale),
        bars: place("bars", raw.bars)?,
        meter: Meter::read(
            raw.bars_count,
            raw.bars_lamps,
            raw.bars_color.as_deref(),
        )?,
        title: place("title", raw.title)?,
        artist: place("artist", raw.artist)?,
        text: color("text", raw.text.as_deref())?,
        cover: place("cover", raw.cover)?,
        record: raw.record.map(|at| round("record", at)).transpose()?,
        reels: rounds("reels", raw.reels)?,
        arm,
        lights: rounds("lights", raw.lights)?,
        keys,
        tape: place("tape", raw.tape)?,
        disc: raw.disc.map(|at| round("disc", at)).transpose()?,
        empty: color("empty", raw.empty.as_deref())?.unwrap_or(EMPTY),
    })
}

#[cfg(test)]
mod tests {
    use super::{BUILT_IN, Button, list, load, parse};
    use crate::skin::{Choice, tests::png};

    #[test]
    fn built_in_players_are_valid() {
        for (name, ..) in BUILT_IN {
            let spec = load(&Choice::named(name)).unwrap().spec;
            assert!(spec.bars.is_some() && spec.title.is_some(), "{name}");
        }
        assert_eq!(list(None).len(), BUILT_IN.len());
    }

    #[test]
    fn places_are_in_units() {
        let text = "name = \"P\"\nwidth = 100\nbars = [20, 40, 60, 80]\n\
                    record = [100, 100, 10]\narm = [150, 20, 90]\n\
                    arm_angles = [0, 30]";
        let spec = parse(text, &png(200, 300)).unwrap();
        assert_eq!(spec.size, (100.0, 150.0));
        let bars = spec.bars.unwrap();
        assert_eq!((bars.x0, bars.y1), (10.0, 60.0));
        assert_eq!(spec.record.unwrap().centre, (50.0, 50.0));
        let arm = spec.arm.unwrap();
        assert_eq!((arm.length, arm.angles), (45.0, (0.0, 30.0)));
        assert_eq!(arm.end.to_bits(), 30.0_f64.to_bits(), "stays there");
        assert_eq!(spec.decode_size(50), (50, 75));
    }

    #[test]
    fn players_have_their_buttons() {
        for (name, buttons) in [
            ("turntable", &[Button::PlayStop][..]),
            ("deco", &[Button::PlayStop]),
            ("pirate", &[Button::PlayStop]),
            ("west", &[Button::PlayStop]),
            ("beach", &[Button::PlayStop]),
            (
                "portable",
                &[Button::Play, Button::Stop, Button::Rewind, Button::Forward],
            ),
            (
                "cassette",
                &[
                    Button::Play,
                    Button::Stop,
                    Button::Rewind,
                    Button::Forward,
                    Button::Eject,
                ],
            ),
            ("eight-track", &[]),
            ("hologram", &[]),
            (
                "jelly",
                &[Button::PlayStop, Button::Rewind, Button::Forward],
            ),
            ("brat", &[Button::PlayStop, Button::Rewind, Button::Forward]),
            (
                "cd-player",
                &[
                    Button::PlayStop,
                    Button::Rewind,
                    Button::Forward,
                    Button::Eject,
                ],
            ),
        ] {
            let spec = load(&Choice::named(name)).unwrap().spec;
            let found: Vec<_> = spec.keys.iter().map(|k| k.button).collect();
            assert_eq!(found, buttons, "{name}");
            let loads = usize::from(spec.tape.is_some())
                .saturating_add(usize::from(spec.disc.is_some()));
            // These two have their music built in.
            let holds = usize::from(!["jelly", "brat"].contains(&name));
            assert_eq!(loads, holds, "{name}");
        }
    }

    #[test]
    fn refuses_bad_descriptions() {
        let picture = png(200, 300);
        for extra in [
            "width = 50",
            "width = 100\nbars = [150, 0, 60, 80]",
            "width = 100\nbars_count = 1",
            "width = 100\nreels = [[5, 5, 6]]",
            "width = 100\ntext = \"red\"",
            "width = 100\nknobs = 3",
            "width = 100\nplay = [190, 0, 20, 20]",
        ] {
            let text = format!("name = \"P\"\n{extra}");
            assert!(parse(&text, &picture).is_err(), "{extra}");
        }
    }
}
