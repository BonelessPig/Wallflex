//! The TVs the `YouTube` widget can put round its video. A TV is data,
//! not code: a PNG that's see-through where the screen is, and a small
//! TOML file saying where that is. Some are built in; more can be added
//! to the `TVs` folder next to the config, in the same format.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::canvas::Area;
use crate::color::Rgb;
use crate::image::Image;
use crate::player::Shape;

/// The TV shown unless the config says otherwise.
pub const DEFAULT: &str = "vintage";
/// What the config calls having no TV.
pub const NONE: &str = "none";
/// The folder for the user's own TVs, next to the config.
const FOLDER: &str = "TVs";
/// The built-in TVs: name, description file and picture.
const BUILT_IN: [(&str, &str, &[u8]); 2] = [
    (
        "vintage",
        include_str!("../assets/tvs/vintage.toml"),
        include_bytes!("../assets/tvs/vintage.png"),
    ),
    (
        "hologram",
        include_str!("../assets/tvs/hologram.toml"),
        include_bytes!("../assets/tvs/hologram.png"),
    ),
];
/// Longest TV name.
const NAME_MAX: usize = 40;
/// Most pixels a TV's picture may have each way, so it can't take too
/// much memory.
const SIDE_MAX: u32 = 4_000;
/// Heights a screen may have, as shares of its width. `YouTube` wants
/// at least 200 pixels each way, and the narrowest video is 330 units.
const ASPECT_RANGE: std::ops::RangeInclusive<f64> = 0.5..=1.0;
/// Largest `corner`, in percent of the screen's height.
const CORNER_MAX: u8 = 50;
/// Largest `bulge`, in percent of the screen's height.
const BULGE_MAX: u8 = 20;
/// Largest `backing`, in percent: solid black.
const BACKING_MAX: u8 = 100;
/// How many lamps a bar can be made of.
const LAMPS_RANGE: std::ops::RangeInclusive<u8> = 2..=20;
/// What every PNG file starts with, up to its width: the signature, then
/// the length and name of its first chunk.
const PNG_START: &[u8; 16] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

/// The TV the config asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// Its name.
    name: String,
    /// Where the user's own TVs are, once the config's folder is known.
    folder: Option<PathBuf>,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            name: DEFAULT.to_owned(),
            folder: None,
        }
    }
}

impl Choice {
    /// The TV called `name`, if that can be one's name: it becomes part
    /// of a file name, so only plain characters.
    pub fn new(name: &str) -> Option<Self> {
        is_name(name).then(|| Self {
            name: name.to_owned(),
            folder: None,
        })
    }

    /// Looks for the user's own TVs next to the config, in `dir`.
    pub fn set_base_dir(&mut self, dir: &Path) {
        self.folder = Some(dir.join(FOLDER));
    }

    /// Reads the TV's description and picture file.
    ///
    /// # Errors
    ///
    /// What's wrong with it, ready to show the user.
    pub fn load(&self) -> Result<Source, String> {
        let name = &self.name;
        read(name, self.folder.as_deref())
            .map_err(|error| format!("TV '{name}': {error}"))
    }
}

/// A TV's description and its picture file, not yet decoded.
#[derive(Debug)]
pub struct Source {
    /// The description.
    pub spec: Spec,
    /// The PNG file.
    pub png: Cow<'static, [u8]>,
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
    channel_dial: Option<Dial>,
    /// The dial that changes the volume.
    volume_dial: Option<Dial>,
    /// The power button.
    power: Option<Dial>,
    /// Where bars move with the sound.
    bars: Option<Area>,
    /// The bars' colour, if not the visualizer's.
    pub bars_color: Option<Rgb>,
    /// How many lamps are stacked in each bar; `None`: plain bars.
    pub bars_lamps: Option<u8>,
    /// A hologram: everything above this height folds down to it when
    /// it's turned off. `None`: the screen goes black.
    folds_into: Option<f64>,
    /// The screen's shape.
    pub shape: Shape,
    /// How black the screen is when it's off, from 0 (see-through) to 1.
    pub backing: f64,
    /// The colour of the dials' pointers, if not the usual one.
    pub pointer: Option<Rgb>,
}

/// A dial that can be turned: its middle and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    /// Its middle.
    pub centre: (f64, f64),
    /// Its radius.
    pub radius: f64,
}

impl Dial {
    /// Its place and size times `scale`.
    fn scaled(self, scale: f64) -> Self {
        Self {
            centre: (self.centre.0 * scale, self.centre.1 * scale),
            radius: self.radius * scale,
        }
    }
}

/// A TV ready to draw.
pub struct Tv {
    /// What's where.
    pub spec: Spec,
    /// Its picture, at any size.
    pub image: Image,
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
    pub fn dials(&self, width: u16) -> (Option<Dial>, Option<Dial>) {
        let scale = self.scale(width);
        let dial = |dial: Option<Dial>| dial.map(|d| d.scaled(scale));
        (dial(self.channel_dial), dial(self.volume_dial))
    }

    /// Whether it has a power button.
    pub fn has_power(&self) -> bool {
        self.power.is_some()
    }

    /// The power button, in units, if it has one.
    pub fn power(&self, width: u16) -> Option<Dial> {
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
        let (width, height) = self.size;
        let to = pixels.clamp(1, width.max(1));
        let tall = u64::from(height)
            .saturating_mul(u64::from(to))
            .checked_div(u64::from(width))
            .and_then(|tall| u32::try_from(tall).ok())
            .unwrap_or(height);
        (to, tall.max(1))
    }
}

/// `area` with every side times `scale`.
fn scaled(area: Area, scale: f64) -> Area {
    Area {
        x0: area.x0 * scale,
        y0: area.y0 * scale,
        x1: area.x1 * scale,
        y1: area.y1 * scale,
    }
}

/// The TVs to choose from: the built-in ones, then the working ones in
/// the `TVs` folder in `dir`, by name.
pub fn list(dir: Option<&Path>) -> Vec<(String, Spec)> {
    let folder = dir.map(|dir| dir.join(FOLDER));
    let mut own: Vec<String> = folder
        .as_ref()
        .and_then(|folder| std::fs::read_dir(folder).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_toml = path.extension()?.eq_ignore_ascii_case("toml");
            is_toml.then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .filter(|name| is_name(name) && built_in(name).is_none())
        .collect();
    own.sort_unstable();
    BUILT_IN
        .iter()
        .map(|(name, ..)| (*name).to_owned())
        .chain(own)
        .filter_map(|name| {
            let source = read(&name, folder.as_deref()).ok()?;
            Some((name, source.spec))
        })
        .collect()
}

/// Whether a TV can be called `name`.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_MAX
        && name != NONE
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

/// The built-in TV called `name`: its description and picture.
fn built_in(name: &str) -> Option<(&'static str, &'static [u8])> {
    BUILT_IN
        .iter()
        .find(|(known, ..)| *known == name)
        .map(|&(_, text, png)| (text, png))
}

/// Reads the TV called `name`: a built-in one, else one in `folder`.
fn read(name: &str, folder: Option<&Path>) -> Result<Source, String> {
    if let Some((text, png)) = built_in(name) {
        let spec = parse(text, png)?;
        let png = Cow::Borrowed(png);
        return Ok(Source { spec, png });
    }
    let folder = folder.ok_or("there's no such TV")?;
    let file = |extension: &str| {
        let path = folder.join(format!("{name}.{extension}"));
        std::fs::read(&path)
            .map_err(|e| format!("can't read {}: {e}", path.display()))
    };
    let text = String::from_utf8(file("toml")?).map_err(|e| e.to_string())?;
    let png = file("png")?;
    let spec = parse(&text, &png)?;
    let png = Cow::Owned(png);
    Ok(Source { spec, png })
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
}

/// Checks a description against its picture.
fn parse(text: &str, png: &[u8]) -> Result<Spec, String> {
    let raw: RawTv = toml::from_str(text).map_err(|e| e.to_string())?;
    let size = png_size(png).ok_or("its picture isn't a PNG file")?;
    if size.0.max(size.1) > SIDE_MAX {
        return Err(format!(
            "its picture is {} x {}; the most is {SIDE_MAX} each way",
            size.0, size.1
        ));
    }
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
        dial.map(|d| read_dial(what, d, size)).transpose()
    };
    let channel_dial = dial("channel_dial", raw.channel_dial)?;
    let volume_dial = dial("volume_dial", raw.volume_dial)?;
    let power = dial("power", raw.power)?;
    let bars = raw.bars.map(|b| area("bars", b, size)).transpose()?;
    if raw.bars_lamps.is_some_and(|n| !LAMPS_RANGE.contains(&n)) {
        return Err(format!(
            "bars_lamps must be from {} to {}",
            LAMPS_RANGE.start(),
            LAMPS_RANGE.end()
        ));
    }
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
    let bars_color = color("bars_color", raw.bars_color.as_deref())?;
    Ok(Spec {
        label: raw.name,
        size,
        screen,
        controls,
        channel_dial,
        volume_dial,
        power,
        bars,
        bars_color,
        bars_lamps: raw.bars_lamps,
        folds_into: raw.folds_into.map(f64::from),
        shape: Shape {
            corner: raw.corner,
            bulge: raw.bulge,
        },
        backing: f64::from(backing) / f64::from(BACKING_MAX),
        pointer,
    })
}

/// `"#RRGGBB"` as a colour, if there is one.
fn color(what: &str, text: Option<&str>) -> Result<Option<Rgb>, String> {
    text.map(|text| {
        Rgb::from_hex(text).ok_or_else(|| {
            format!("{what}: '{text}' isn't a colour like \"#RRGGBB\"")
        })
    })
    .transpose()
}

/// `[across, down, radius]` as a dial, if it's inside a picture of
/// `size`.
fn read_dial(
    what: &str,
    [x, y, radius]: [u32; 3],
    size: (u32, u32),
) -> Result<Dial, String> {
    let inside = |at: u32, most: u32| {
        radius <= at && at.checked_add(radius).is_some_and(|end| end <= most)
    };
    if radius == 0 || !inside(x, size.0) || !inside(y, size.1) {
        return Err(format!(
            "{what} isn't inside its {} x {} picture",
            size.0, size.1
        ));
    }
    Ok(Dial {
        centre: (f64::from(x), f64::from(y)),
        radius: f64::from(radius),
    })
}

/// `[left, top, width, height]` as an area, if it's inside a picture of
/// `size`.
fn area(
    what: &str,
    [left, top, width, height]: [u32; 4],
    size: (u32, u32),
) -> Result<Area, String> {
    let right = left.checked_add(width).filter(|r| *r <= size.0);
    let bottom = top.checked_add(height).filter(|b| *b <= size.1);
    match (right, bottom) {
        (Some(right), Some(bottom)) if width > 0 && height > 0 => Ok(Area {
            x0: f64::from(left),
            y0: f64::from(top),
            x1: f64::from(right),
            y1: f64::from(bottom),
        }),
        _ => Err(format!(
            "{what} isn't inside its {} x {} picture",
            size.0, size.1
        )),
    }
}

/// A PNG file's width and height, from its header.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let (width, rest) = png.strip_prefix(PNG_START)?.split_first_chunk()?;
    let (height, _) = rest.split_first_chunk()?;
    let size = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
    (size.0 > 0 && size.1 > 0).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::{BUILT_IN, Choice, PNG_START, list, parse};

    /// The start of a `width` x `height` PNG file.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut file = PNG_START.to_vec();
        file.extend(width.to_be_bytes());
        file.extend(height.to_be_bytes());
        file
    }

    #[test]
    fn built_in_tvs_are_valid() {
        for (name, ..) in BUILT_IN {
            let source = Choice::new(name).unwrap().load().unwrap();
            assert!(source.spec.controls(400).is_some());
            let (channel, volume) = source.spec.dials(400);
            assert!(channel.is_some() && volume.is_some());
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
            "name = \"T\"\nscreen = [0, 0, 160, 90]\nchannel_dial = [9, 9, 0]",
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
        assert!(Choice::new("missing").unwrap().load().is_err());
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
        let loaded = choice.load().map(|s| s.spec.label);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["vintage", "hologram", "mine"]);
        assert_eq!(loaded, Ok("Mine".to_owned()));
    }
}
