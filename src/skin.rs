//! Looks for widgets, drawn from data: a PNG and a small TOML file
//! saying what's where on it, in the PNG's pixels. Some of each kind
//! (`crate::tv`, `crate::deck`) are built in; more can be added to a
//! folder next to the config. This is what the kinds share.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::canvas::Area;
use crate::color::Rgb;
use crate::dye::Dye;
use crate::image::Image;
use crate::widgets::{Colors, Own};

/// What the config calls having no look.
pub const NONE: &str = "none";
/// Longest name.
const NAME_MAX: usize = 40;
/// Most pixels a picture may have each way, so it can't take too much
/// memory.
const SIDE_MAX: u32 = 4_000;
/// How many lamps a bar can be made of.
const LAMPS_RANGE: std::ops::RangeInclusive<u8> = 2..=20;
/// How many bars there can be.
const BARS_RANGE: std::ops::RangeInclusive<u8> = 2..=32;
/// How many bars there are unless the look says otherwise.
const BARS: u8 = 12;
/// What every PNG file starts with, up to its width: the signature, then
/// the length and name of its first chunk.
const PNG_START: &[u8; 16] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

/// One that's built in: name, description file and picture.
pub type BuiltIn = (&'static str, &'static str, &'static [u8]);

/// The built-in one of this name whose files are in this folder of
/// `assets`.
macro_rules! built_in {
    ($folder:literal, $name:literal) => {
        (
            $name,
            include_str!(concat!("../assets/", $folder, "/", $name, ".toml")),
            include_bytes!(concat!("../assets/", $folder, "/", $name, ".png")),
        )
    };
}
pub(crate) use built_in;

/// A kind of look.
pub struct Kind {
    /// What a style someone made calls it.
    pub part: &'static str,
    /// What to call one in messages.
    pub what: &'static str,
    /// The folder for the user's own, next to the config.
    pub folder: &'static str,
    /// The built-in ones.
    pub built_in: &'static [BuiltIn],
}

impl Kind {
    /// Whether a built-in one is called `name`.
    pub fn has(&self, name: &str) -> bool {
        find(self, name).is_some()
    }
}

/// One's files, and what they need to go with a style someone made.
pub struct Files {
    /// The description.
    pub text: String,
    /// The picture.
    pub png: Cow<'static, [u8]>,
    /// The style, unless it's just a look.
    pub dress: Option<Dress>,
}

/// What a style someone made changes on a look.
#[derive(Clone, Debug)]
pub struct Dress {
    /// The style, unless it's just other colours.
    pub own: Option<&'static Own>,
    /// What recolours the look, if anything does.
    pub dye: Option<Dye>,
}

impl Dress {
    /// `color`, as it is in this style.
    pub fn color(&self, color: Rgb) -> Rgb {
        self.dye.as_ref().map_or(color, |dye| dye.color(color))
    }
}

/// The look the config asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// Its name.
    name: String,
    /// The config's folder, once it's known.
    dir: Option<PathBuf>,
    /// The colours it has instead of its own.
    colors: Colors,
}

impl Choice {
    /// The one called `name`, if that can be one's name: it becomes part
    /// of a file name, so only plain characters.
    pub fn new(name: &str) -> Option<Self> {
        is_name(name).then(|| Self::named(name))
    }

    /// The built-in one called `name`.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            dir: None,
            colors: Colors::default(),
        }
    }

    /// This one in these `colors`.
    pub fn colored(self, colors: Colors) -> Self {
        Self { colors, ..self }
    }

    /// The colours it has instead of its own.
    pub fn colors(&self) -> Colors {
        self.colors
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Looks for the user's own next to the config, in `dir`.
    pub fn set_base_dir(&mut self, dir: &Path) {
        self.dir = Some(dir.to_owned());
    }

    /// Reads its files: a built-in one's, or those in the user's folder,
    /// or those of a style someone made. Has `parse` make sense of them.
    ///
    /// # Errors
    ///
    /// What's wrong with it, ready to show the user.
    pub fn load<T>(
        &self,
        kind: &Kind,
        parse: impl FnOnce(Files) -> Result<T, String>,
    ) -> Result<T, String> {
        let error = |error| format!("{} '{}': {error}", kind.what, self.name);
        self.files(kind).and_then(parse).map_err(error)
    }

    /// Its files.
    fn files(&self, kind: &Kind) -> Result<Files, String> {
        let name = &self.name;
        if let Some(mut files) = find(kind, name) {
            let dye = self.colors.picture_dye(kind.part, name);
            files.dress = dye.map(|dye| Dress {
                own: None,
                dye: Some(dye),
            });
            return Ok(files);
        }
        let dir = self.dir.as_ref();
        let folder = dir.map(|dir| dir.join(kind.folder));
        let file = |ext: &str| {
            let folder = folder.as_ref()?;
            Some(folder.join(format!("{name}.{ext}")))
        };
        let (text, png) = (file("toml"), file("png"));
        if !text.as_ref().is_some_and(|text| text.is_file())
            && let Some(own) = crate::widgets::own_style(name)
        {
            return own_files(kind, own, self.colors);
        }
        let (Some(text), Some(png)) = (text, png) else {
            return Err(format!("there's no such {}", kind.what));
        };
        read_files(&text, &png, None)
    }
}

/// Reads a description and a picture.
fn read_files(
    text: &Path,
    png: &Path,
    dress: Option<Dress>,
) -> Result<Files, String> {
    let read = |path: &Path| {
        std::fs::read(path)
            .map_err(|e| format!("can't read {}: {e}", path.display()))
    };
    Ok(Files {
        text: String::from_utf8(read(text)?).map_err(|e| e.to_string())?,
        png: Cow::Owned(read(png)?),
        dress,
    })
}

/// The files of this `kind` for a style someone made: its own, those of
/// the look it asks for, or those of the look it starts from, recoloured.
fn own_files(
    kind: &Kind,
    own: &'static Own,
    colors: Colors,
) -> Result<Files, String> {
    let file = |ext: &str| own.file(&format!("{}.{ext}", kind.part));
    let dress = |dye| {
        Some(Dress {
            own: Some(own),
            dye,
        })
    };
    if let (Some(text), Some(png)) = (file("toml"), file("png")) {
        return read_files(&text, &png, dress(None));
    }
    let (name, dye) = match own.look(kind.part) {
        Some(name) => (name, colors.picture_dye(kind.part, name)),
        None => (own.like.names().0, own.dye(colors)),
    };
    let mut files = find(kind, name)
        .ok_or_else(|| format!("there's no {} '{name}'", kind.what))?;
    files.dress = dress(dye);
    Ok(files)
}

/// Every one there may be: the built-in ones, then those in the user's
/// folder in `dir`, by name, then the styles people made.
pub fn list(kind: &Kind, dir: Option<&Path>) -> Vec<Choice> {
    let mut own: Vec<String> = dir
        .and_then(|dir| std::fs::read_dir(dir.join(kind.folder)).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_toml = path.extension()?.eq_ignore_ascii_case("toml");
            is_toml.then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .filter(|name| is_name(name) && !kind.has(name))
        .collect();
    own.sort_unstable();
    let styles = crate::widgets::own_styles().into_iter();
    let styles: Vec<_> = styles
        .map(|style| style.name.clone())
        .filter(|name| !own.contains(name))
        .collect();
    let built_in = kind.built_in.iter().map(|(name, ..)| (*name).to_owned());
    built_in
        .chain(own)
        .chain(styles)
        .map(|name| Choice {
            name,
            dir: dir.map(Path::to_owned),
            colors: Colors::default(),
        })
        .collect()
}

/// Whether one can be called `name`.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_MAX
        && name != NONE
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

/// The built-in one called `name`.
fn find(kind: &Kind, name: &str) -> Option<Files> {
    let found = kind.built_in.iter().find(|(known, ..)| *known == name);
    found.map(|&(_, text, png)| Files {
        text: text.to_owned(),
        png: Cow::Borrowed(png),
        dress: None,
    })
}

/// How bars that move with the sound look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meter {
    /// How many there are.
    pub bars: u8,
    /// How many lamps are stacked in each; `None`: plain bars.
    pub lamps: Option<u8>,
    /// Their colour, if not the visualizer's green to red.
    pub color: Option<Rgb>,
}

impl Meter {
    /// Checks a look's `bars_count`, `bars_lamps` and `bars_color`.
    ///
    /// # Errors
    ///
    /// What's wrong with them.
    pub fn read(
        count: Option<u8>,
        lamps: Option<u8>,
        text: Option<&str>,
    ) -> Result<Self, String> {
        let check =
            |what: &str, n: u8, range: &std::ops::RangeInclusive<u8>| {
                if range.contains(&n) {
                    Ok(n)
                } else {
                    let (from, to) = (range.start(), range.end());
                    Err(format!("{what} must be from {from} to {to}"))
                }
            };
        let bars = check("bars_count", count.unwrap_or(BARS), &BARS_RANGE)?;
        let lamps = lamps
            .map(|n| check("bars_lamps", n, &LAMPS_RANGE))
            .transpose()?;
        let color = color("bars_color", text)?;
        Ok(Self { bars, lamps, color })
    }
}

/// Something round: its middle and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Its middle.
    pub centre: (f64, f64),
    /// Its radius.
    pub radius: f64,
}

impl Spot {
    /// Its place and size times `scale`.
    pub fn scaled(self, scale: f64) -> Self {
        Self {
            centre: (self.centre.0 * scale, self.centre.1 * scale),
            radius: self.radius * scale,
        }
    }
}

/// `area` with every side times `scale`.
pub fn scaled(area: Area, scale: f64) -> Area {
    Area {
        x0: area.x0 * scale,
        y0: area.y0 * scale,
        x1: area.x1 * scale,
        y1: area.y1 * scale,
    }
}

/// The size to decode a picture of `size` at when it's shown `pixels`
/// wide: no bigger than it is.
pub fn decode_size((width, height): (u32, u32), pixels: u32) -> (u32, u32) {
    let to = pixels.clamp(1, width.max(1));
    let tall = u64::from(height)
        .saturating_mul(u64::from(to))
        .checked_div(u64::from(width))
        .and_then(|tall| u32::try_from(tall).ok())
        .unwrap_or(height);
    (to, tall.max(1))
}

/// A PNG file's width and height, if they're allowed.
///
/// # Errors
///
/// What's wrong with it.
pub fn picture_size(png: &[u8]) -> Result<(u32, u32), String> {
    let size = png_size(png).ok_or("its picture isn't a PNG file")?;
    if size.0.max(size.1) > SIDE_MAX {
        return Err(format!(
            "its picture is {} x {}; the most is {SIDE_MAX} each way",
            size.0, size.1
        ));
    }
    Ok(size)
}

/// `"#RRGGBB"` as a colour, if there is one.
pub fn color(what: &str, text: Option<&str>) -> Result<Option<Rgb>, String> {
    text.map(|text| {
        Rgb::from_hex(text).ok_or_else(|| {
            format!("{what}: '{text}' isn't a colour like \"#RRGGBB\"")
        })
    })
    .transpose()
}

/// `[across, down, radius]` as a spot, if it's inside a picture of
/// `size`.
pub fn spot(
    what: &str,
    [x, y, radius]: [u32; 3],
    size: (u32, u32),
) -> Result<Spot, String> {
    let inside = |at: u32, most: u32| {
        radius <= at && at.checked_add(radius).is_some_and(|end| end <= most)
    };
    if radius == 0 || !inside(x, size.0) || !inside(y, size.1) {
        return Err(format!(
            "{what} isn't inside its {} x {} picture",
            size.0, size.1
        ));
    }
    Ok(Spot {
        centre: (f64::from(x), f64::from(y)),
        radius: f64::from(radius),
    })
}

/// `[left, top, width, height]` as an area, if it's inside a picture of
/// `size`.
pub fn area(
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

/// The one of `images` closest to `width` pixels wide.
pub fn closest(images: &[Image], width: f64) -> Option<&Image> {
    let off = |image: &Image| {
        let wide = u32::try_from(image.width).unwrap_or(u32::MAX);
        (f64::from(wide) - width).abs()
    };
    images.iter().min_by(|a, b| off(a).total_cmp(&off(b)))
}

#[cfg(test)]
pub mod tests {
    use super::{Choice, PNG_START};

    /// The start of a `width` x `height` PNG file.
    pub fn png(width: u32, height: u32) -> Vec<u8> {
        let mut file = PNG_START.to_vec();
        file.extend(width.to_be_bytes());
        file.extend(height.to_be_bytes());
        file
    }

    #[test]
    fn names_are_plain() {
        assert!(Choice::new("eight-track").is_some());
        assert!(Choice::new("../x").is_none());
    }
}
