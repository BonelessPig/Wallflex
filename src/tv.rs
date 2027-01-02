//! The TVs the `YouTube` widget can put round its video. A TV is data,
//! not code: a PNG that's see-through where the screen is, and a small
//! TOML file saying where that is. Some are built in; more can be added
//! to the `TVs` folder next to the config, in the same format.

use std::borrow::Cow;
use std::path::Path;

use serde::Deserialize;

use crate::canvas::Area;
use crate::color::Rgb;
use crate::image::Image;
use crate::player::Shape;
use crate::skin::{
    self, Choice, Dress, Kind, Meter, Spot, area, built_in, color, scaled, spot,
};
use crate::widgets::{Colors, Gel, Glass};

/// The TV shown unless the config says otherwise.
pub const DEFAULT: &str = "vintage";
/// The TVs' kind.
pub const KIND: Kind = Kind {
    part: "tv",
    what: "TV",
    folder: "TVs",
    built_in: &BUILT_IN,
};
/// The built-in TVs: name, description file and picture.
const BUILT_IN: [skin::BuiltIn; 8] = [
    built_in!("tvs", "vintage"),
    built_in!("tvs", "hologram"),
    built_in!("tvs", "jelly"),
    built_in!("tvs", "brat"),
    built_in!("tvs", "deco"),
    built_in!("tvs", "pirate"),
    built_in!("tvs", "west"),
    built_in!("tvs", "beach"),
];
/// Heights a screen may have, as shares of its width. `YouTube` wants
/// at least 200 pixels each way, and the narrowest video is 330 units.
const ASPECT_RANGE: std::ops::RangeInclusive<f64> = 0.5..=1.0;
/// Largest `corner`, in percent of the screen's height.
const CORNER_MAX: u8 = 50;
/// Largest `bulge`, in percent of the screen's height.
const BULGE_MAX: u8 = 20;
/// Largest `backing`, in percent: solid black.
const BACKING_MAX: u8 = 100;

/// How the buttons under the screen look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum Buttons {
    /// Just white icons.
    #[default]
    Plain,
    /// Ivory push buttons with the icon engraved.
    Ivory,
    /// Glowing outlines in the pointers' colour.
    Glow,
    /// Those that go with this look.
    Gel(Gel),
}

impl TryFrom<String> for Buttons {
    type Error = String;

    /// The ones a TV's description calls `name`.
    fn try_from(name: String) -> Result<Self, String> {
        match name.as_str() {
            "plain" => Ok(Self::Plain),
            "ivory" => Ok(Self::Ivory),
            "glow" => Ok(Self::Glow),
            name => Gel::named(name).map(Self::Gel).ok_or_else(|| {
                format!(
                    "buttons: '{name}' isn't \"plain\", \"ivory\", \"glow\" \
                     or a style that every widget has"
                )
            }),
        }
    }
}

impl Buttons {
    /// The glass the channel guide is on, for a TV with these; `None` for
    /// paper.
    pub fn glass(self) -> Option<Glass> {
        match self {
            Self::Plain | Self::Ivory => None,
            Self::Glow => Some(Glass::Hologram),
            Self::Gel(gel) => Some(Glass::Gel(gel)),
        }
    }
}

/// A TV's description and its picture file, not yet decoded.
#[derive(Debug)]
pub struct Source {
    /// The description.
    pub spec: Spec,
    /// The PNG file.
    pub png: Cow<'static, [u8]>,
    /// What a style someone made changes on it.
    pub dress: Option<Dress>,
}

/// A TV's description: what's where, in pixels of its picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// What to call it in the settings app.
    pub label: String,
    /// The picture's width and height.
    size: (u32, u32),
    /// Where the video goes.
    screen: Area,
    /// Where the buttons go; `None`: under the TV.
    controls: Option<Area>,
    /// The dial that changes the channel.
    channel_dial: Option<Spot>,
    /// The dial that changes the volume.
    volume_dial: Option<Spot>,
    /// Where its remote lies.
    remote: Option<Area>,
    /// The power button.
    power: Option<Spot>,
    /// Where bars move with the sound.
    bars: Option<Area>,
    /// How the bars look.
    pub meter: Meter,
    /// A hologram: everything above this height folds down to it when
    /// it's turned off. `None`: the screen goes black.
    folds_into: Option<f64>,
    /// The screen's shape.
    pub shape: Shape,
    /// How black the screen is when it's off, from 0 (see-through) to 1.
    pub backing: f64,
    /// The colour of the dials' pointers, if not the usual one.
    pub pointer: Option<Rgb>,
    /// How the buttons under the screen look.
    pub buttons: Buttons,
}

/// A TV ready to draw.
pub struct Tv {
    /// What's where.
    pub spec: Spec,
    /// Its picture, at any size.
    pub image: Image,
    /// The colours it has instead of its look's own.
    pub colors: Colors,
}

impl Spec {
    /// Design units per picture pixel, for a video `width` units wide.
    fn scale(&self, width: u16) -> f64 {
        f64::from(width) / (self.screen.x1 - self.screen.x0)
    }

    /// The TV's width and height in units, for a video `width` wide.
    pub fn units(&self, width: u16) -> (f64, f64) {
        let scale = self.scale(width);
        (
            f64::from(self.size.0) * scale,
            f64::from(self.size.1) * scale,
        )
    }

    /// Where the video goes, in units.
    pub fn screen(&self, width: u16) -> Area {
        scaled(self.screen, self.scale(width))
    }

    /// Where the buttons go, in units, if they're on the TV.
    pub fn controls(&self, width: u16) -> Option<Area> {
        Some(scaled(self.controls?, self.scale(width)))
    }

    /// The channel and volume dials, in units, if it has them.
    pub fn dials(&self, width: u16) -> (Option<Spot>, Option<Spot>) {
        let scale = self.scale(width);
        let dial = |dial: Option<Spot>| dial.map(|d| d.scaled(scale));
        (dial(self.channel_dial), dial(self.volume_dial))
    }

    /// Where its remote lies, in units, if it has one: then what works it
    /// is on that.
    pub fn remote(&self, width: u16) -> Option<Area> {
        Some(scaled(self.remote?, self.scale(width)))
    }

    /// Whether a hand holds something up over it: the printed channel
    /// guide or the remote.
    pub fn has_hand(&self) -> bool {
        self.remote.is_some()
            || (self.channel_dial.is_some() && self.buttons.glass().is_none())
    }

    /// Whether it has a power button.
    pub fn has_power(&self) -> bool {
        self.power.is_some()
    }

    /// The power button, in units, if it has one.
    pub fn power(&self, width: u16) -> Option<Spot> {
        self.power.map(|button| button.scaled(self.scale(width)))
    }

    /// Where the bars go, in units, if it has them.
    pub fn bars(&self, width: u16) -> Option<Area> {
        Some(scaled(self.bars?, self.scale(width)))
    }

    /// The height a hologram folds into, in units; `None` for a TV with
    /// a real screen.
    pub fn folds_into(&self, width: u16) -> Option<f64> {
        Some(self.folds_into? * self.scale(width))
    }

    /// The size to decode the picture at when the TV is shown `pixels`
    /// wide: no bigger than it is.
    pub fn decode_size(&self, pixels: u32) -> (u32, u32) {
        skin::decode_size(self.size, pixels)
    }
}

/// The TV shown unless the config says otherwise.
pub fn default_choice() -> Choice {
    Choice::named(DEFAULT)
}

/// Reads a TV's description and picture file.
///
/// # Errors
///
/// What's wrong with it, ready to show the user.
pub fn load(choice: &Choice) -> Result<Source, String> {
    choice.load(&KIND, |files| {
        let mut spec = parse(&files.text, &files.png)?;
        if let Some(dress) = &files.dress {
            if let Some(own) = dress.own {
                spec.label.clone_from(&own.label);
                // Only the ones that go with the look it starts from.
                if spec.buttons == Buttons::Gel(own.like) {
                    spec.buttons = Buttons::Gel(Gel::Own(own));
                }
            }
            spec.pointer = spec.pointer.map(|color| dress.color(color));
            let color = &mut spec.meter.color;
            *color = color.map(|color| dress.color(color));
        }
        Ok(Source {
            spec,
            png: files.png,
            dress: files.dress,
        })
    })
}

/// The TVs to choose from: the built-in ones, then the working ones in
/// the `TVs` folder in `dir`, by name.
pub fn list(dir: Option<&Path>) -> Vec<(String, Spec)> {
    skin::list(&KIND, dir)
        .into_iter()
        .filter_map(|choice| {
            let spec = load(&choice).ok()?.spec;
            Some((choice.name().to_owned(), spec))
        })
        .collect()
}

/// A TV's TOML file, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTv {
    /// What to call it in the settings app.
    name: String,
    /// Left, top, width and height of the screen, in picture pixels.
    screen: [u32; 4],
    /// How round the screen's corners are, in percent of its height.
    #[serde(default)]
    corner: u8,
    /// How far the screen's edges curve in at the corners, in percent of
    /// its height.
    #[serde(default)]
    bulge: u8,
    /// Left, top, width and height of the buttons' place.
    controls: Option<[u32; 4]>,
    /// Middle (across, down) and radius of the channel dial.
    channel_dial: Option<[u32; 3]>,
    /// Middle (across, down) and radius of the volume dial.
    volume_dial: Option<[u32; 3]>,
    /// Where its remote lies: left, top, width and height. It has the
    /// buttons then.
    remote: Option<[u32; 4]>,
    /// Middle (across, down) and radius of the power button.
    power: Option<[u32; 3]>,
    /// Left, top, width and height of the bars that move with the sound.
    bars: Option<[u32; 4]>,
    /// The bars' colour, `"#RRGGBB"`.
    bars_color: Option<String>,
    /// How many lamps make up each bar (plain bars if left out).
    bars_lamps: Option<u8>,
    /// The height a hologram folds into when it's turned off.
    folds_into: Option<u32>,
    /// How black the screen is when it's off, in percent (100 if left
    /// out).
    backing: Option<u8>,
    /// The colour of the dials' pointers, `"#RRGGBB"`.
    pointer: Option<String>,
    /// How the buttons look: `"plain"`, `"ivory"`, `"glow"`, or the name
    /// of a style that every widget has.
    #[serde(default)]
    buttons: Buttons,
}

/// Checks a description against its picture.
fn parse(text: &str, png: &[u8]) -> Result<Spec, String> {
    let raw: RawTv = toml::from_str(text).map_err(|e| e.to_string())?;
    let size = skin::picture_size(png)?;
    let screen = area("screen", raw.screen, size)?;
    let aspect = (screen.y1 - screen.y0) / (screen.x1 - screen.x0);
    if !ASPECT_RANGE.contains(&aspect) {
        return Err("screen: its height must be from half its width to \
                    the same as its width"
            .to_owned());
    }
    let controls = raw
        .controls
        .map(|c| area("controls", c, size))
        .transpose()?;
    let dial = |what: &str, dial: Option<[u32; 3]>| {
        dial.map(|d| spot(what, d, size)).transpose()
    };
    let channel_dial = dial("channel_dial", raw.channel_dial)?;
    let volume_dial = dial("volume_dial", raw.volume_dial)?;
    let power = dial("power", raw.power)?;
    let remote = raw
        .remote
        .map(|remote| area("remote", remote, size))
        .transpose()?;
    let bars = raw.bars.map(|b| area("bars", b, size)).transpose()?;
    if raw.folds_into.is_some_and(|y| y == 0 || y >= size.1) {
        return Err("folds_into isn't inside its picture".to_owned());
    }
    if raw.corner > CORNER_MAX || raw.bulge > BULGE_MAX {
        return Err(format!(
            "corner can be up to {CORNER_MAX} and bulge up to {BULGE_MAX}"
        ));
    }
    let backing = raw.backing.unwrap_or(BACKING_MAX);
    if backing > BACKING_MAX {
        return Err(format!("backing can be up to {BACKING_MAX}"));
    }
    let pointer = color("pointer", raw.pointer.as_deref())?;
    let meter = Meter::read(None, raw.bars_lamps, raw.bars_color.as_deref())?;
    Ok(Spec {
        label: raw.name,
        size,
        screen,
        controls,
        channel_dial,
        volume_dial,
        remote,
        power,
        bars,
        meter,
        folds_into: raw.folds_into.map(f64::from),
        shape: Shape {
            corner: raw.corner,
            bulge: raw.bulge,
        },
        backing: f64::from(backing) / f64::from(BACKING_MAX),
        pointer,
        buttons: raw.buttons,
    })
}

#[cfg(test)]
mod tests {
    use super::{BUILT_IN, list, load, parse};
    use crate::skin::{Choice, tests::png};

    #[test]
    fn built_in_tvs_are_valid() {
        for (name, ..) in BUILT_IN {
            let source = load(&Choice::new(name).unwrap()).unwrap();
            assert!(source.spec.controls(400).is_some());
            let (channel, volume) = source.spec.dials(400);
            let has_remote = source.spec.remote(400).is_some();
            assert_ne!(channel.is_some(), has_remote);
            assert_ne!(volume.is_some(), has_remote);
            assert!(source.spec.power(400).is_some());
        }
        assert_eq!(list(None).len(), BUILT_IN.len());
    }

    #[test]
    fn scales_with_the_video() {
        let text = "name = \"T\"\nscreen = [10, 20, 160, 90]\n\
                    volume_dial = [180, 60, 10]";
        let spec = parse(text, &png(200, 150)).unwrap();
        assert_eq!(spec.units(320), (400.0, 300.0));
        let screen = spec.screen(320);
        assert_eq!((screen.x0, screen.y0), (20.0, 40.0));
        assert_eq!((screen.x1, screen.y1), (340.0, 220.0));
        assert!(spec.controls(320).is_none());
        let (channel, volume) = spec.dials(320);
        assert!(channel.is_none());
        let volume = volume.unwrap();
        assert_eq!((volume.centre, volume.radius), ((360.0, 120.0), 20.0));
        assert_eq!(spec.decode_size(100), (100, 75));
        assert_eq!(spec.decode_size(9_999), (200, 150), "never enlarged");
    }

    #[test]
    fn refuses_bad_descriptions() {
        let picture = png(200, 150);
        for text in [
            "screen = [0, 0, 160, 90]",
            "name = \"T\"\nscreen = [100, 0, 160, 90]",
            "name = \"T\"\nscreen = [0, 0, 160, 0]",
            "name = \"T\"\nscreen = [0, 0, 160, 20]",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\ncorner = 51",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nbulge = 21",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nbacking = 101",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\npointer = \"red\"",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\ncontrols = [0, 149, 9, 9]",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nvolume_dial = [5, 9, 6]",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\npower = [5, 9, 6]",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nbars = [0, 0, 0, 9]",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nbars_color = \"red\"",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nfolds_into = 150",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nbars_lamps = 1",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nbuttons = \"x\"",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nchannel_dial = [9, 9, 0]",
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nremote = [9000, 0, 20, 9]",
        ] {
            assert!(parse(text, &picture).is_err(), "{text}");
        }
        let good = "name = \"T\"\nscreen = [0, 0, 160, 90]";
        assert!(parse(good, &picture).is_ok());
        assert!(parse(good, b"GIF89a").is_err());
        assert!(parse(good, &png(5_000, 100)).is_err());
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        for name in ["", "none", "..", "a/b", "a\\b", "c:x", "a.b"] {
            assert!(Choice::new(name).is_none(), "{name}");
        }
        assert!(Choice::new("space-age_2").is_some());
        assert!(load(&Choice::new("missing").unwrap()).is_err());
    }

    #[test]
    fn finds_tvs_in_the_folder() {
        let dir = std::env::temp_dir().join("wallflex-tv-test");
        let folder = dir.join("TVs");
        std::fs::create_dir_all(&folder).unwrap();
        let text = "name = \"Mine\"\nscreen = [0, 0, 160, 90]";
        std::fs::write(folder.join("mine.toml"), text).unwrap();
        std::fs::write(folder.join("mine.png"), png(200, 150)).unwrap();
        std::fs::write(folder.join("broken.toml"), text).unwrap();
        let names: Vec<_> =
            list(Some(&dir)).into_iter().map(|(n, _)| n).collect();
        let mut choice = Choice::new("mine").unwrap();
        choice.set_base_dir(&dir);
        let loaded = load(&choice).map(|s| s.spec.label);
        std::fs::remove_dir_all(&dir).unwrap();
        let built_in = BUILT_IN.map(|(name, ..)| name);
        assert_eq!(names[..built_in.len()], built_in);
        assert_eq!(names[built_in.len()..], ["mine"]);
        assert_eq!(loaded, Ok("Mine".to_owned()));
    }
}
