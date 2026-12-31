//! Styles people make: a folder in `Styles`, next to the config, with a
//! `style.toml` that says which of the looks made of boards it starts from
//! and what it changes: colours, and maybe pictures of its own beside it.
//! `docs/STYLES.md` is the guide to making one.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde::Deserialize;

use super::gel::{Gel, Tint};
use super::rustic::{self, Boards, Sign};
use super::{ClockLook, Prop};
use crate::canvas::mix;
use crate::color::Rgb;
use crate::dye::Dye;
use crate::log;
use crate::skin;

/// The folder they're in, next to the config.
const FOLDER: &str = "Styles";
/// The file each is described in.
const FILE: &str = "style.toml";
/// The biggest description read, in bytes.
const FILE_MAX: u64 = 64 * 1024;
/// The wallpaper that goes with one, if it has any of these.
const WALLPAPERS: [&str; 3] =
    ["wallpaper.jpg", "wallpaper.jpeg", "wallpaper.png"];
/// How much of white and of black there is in where a colour is lit and in
/// its shade.
const SHADING: (f64, f64) = (0.4, 0.52);
/// How bright the dark part of a pane can be, from 0 to 1: text on it is
/// white.
const SCREEN_MAX: f64 = 0.4;
/// The looks a `[looks]` table can name that aren't any widget's own.
const PARTS: [&str; 4] = ["lamp", "mug", "books", "phone"];

/// A style someone made.
pub struct Own {
    /// What the config calls it: its folder's name.
    pub name: String,
    /// What the settings app calls it.
    pub label: String,
    /// What it's like, in a line.
    pub about: String,
    /// The look it starts from.
    pub like: Gel,
    /// Its colours.
    pub boards: Boards,
    /// Its folder.
    dir: PathBuf,
    /// The looks some widgets have instead.
    looks: RawLooks,
    /// Its pictures of the things on the desk, with their sizes in pixels.
    pictures: Vec<(&'static str, (u32, u32))>,
    /// What it was made from, to know if that changed.
    source: Source,
}

/// A style's description, and each file in its folder with when it was
/// last changed.
type Source = (String, Files);
/// Files, and when each was last changed.
pub type Files = Vec<(PathBuf, Option<SystemTime>)>;

// Each is made once and kept, so the same one is always in the same place.
impl PartialEq for Own {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Own {}

impl fmt::Debug for Own {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Own({})", self.name)
    }
}

/// `style.toml`, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    /// What to call it in the settings app.
    name: String,
    /// What it's like, in a line.
    #[serde(default)]
    about: String,
    /// The look it starts from.
    like: Option<String>,
    /// The sign on its panes.
    sign: Option<Sign>,
    /// The colours it changes.
    #[serde(default)]
    colors: RawColors,
    /// The looks some widgets have instead.
    #[serde(default)]
    looks: RawLooks,
}

/// The colours a style changes, each `"#RRGGBB"`.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawColors {
    /// The boards.
    wood: Option<String>,
    /// The metal, or the bamboo.
    metal: Option<String>,
    /// The dark part of a pane.
    screen: Option<String>,
    /// What stands out on that.
    light: Option<String>,
    /// A bright one for details.
    accent: Option<String>,
    /// A button.
    button: Option<String>,
    /// The icon on it.
    icon: Option<String>,
}

/// The looks some widgets have instead: the name of any that's built in.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawLooks {
    /// The TV.
    tv: Option<String>,
    /// The visualizer's player.
    player: Option<String>,
    /// The panel's monitor.
    monitor: Option<String>,
    /// The clock.
    clock: Option<String>,
    /// The lamp.
    lamp: Option<String>,
    /// The mug.
    mug: Option<String>,
    /// The books.
    books: Option<String>,
    /// The telephone.
    phone: Option<String>,
}

impl RawLooks {
    /// The look `part` has instead, if any.
    fn of(&self, part: &str) -> Option<&str> {
        match part {
            "tv" => &self.tv,
            "player" => &self.player,
            "monitor" => &self.monitor,
            "clock" => &self.clock,
            "lamp" => &self.lamp,
            "mug" => &self.mug,
            "books" => &self.books,
            "phone" => &self.phone,
            _ => &None,
        }
        .as_deref()
    }

    /// Checks that each is one there is.
    fn check(&self) -> Result<(), String> {
        for kind in [crate::tv::KIND, crate::deck::KIND, crate::crt::KIND] {
            if let Some(name) = self.of(kind.part)
                && !kind.has(name)
            {
                let names: Vec<_> =
                    kind.built_in.iter().map(|(name, ..)| *name).collect();
                return Err(not_one(kind.part, name, &names));
            }
        }
        if let Some(name) = self.of("clock") {
            let names: Vec<_> = ClockLook::built_in()
                .iter()
                .map(|look| look.names().0)
                .collect();
            if !names.contains(&name) {
                return Err(not_one("clock", name, &names));
            }
        }
        for part in PARTS {
            let Some(name) = self.of(part) else { continue };
            let names: Vec<_> = Prop::ALL
                .iter()
                .filter(|(_, kind, ..)| *kind == part)
                .map(|(_, _, style, _)| *style)
                .collect();
            if !names.contains(&name) {
                return Err(not_one(part, name, &names));
            }
        }
        Ok(())
    }
}

/// Says that `name` isn't one of the looks `part` can have.
fn not_one(part: &str, name: &str, names: &[&str]) -> String {
    let names = names.join(", ");
    format!("[looks] {part}: '{name}' isn't one of: {names}")
}

/// `body` with its shade and where it's lit.
fn shaded(body: Rgb) -> Tint {
    let white = super::INK;
    Tint {
        light: mix(white, body, SHADING.0),
        body,
        deep: mix(Rgb::BLACK, body, SHADING.1),
    }
}

/// How bright a colour looks, from 0 to 1.
fn brightness(Rgb { r, g, b }: Rgb) -> f64 {
    let [r, g, b] = [r, g, b].map(|c| f64::from(c) / 255.0);
    0.299 * r + 0.587 * g + 0.114 * b
}

impl RawColors {
    /// `boards` with these colours instead of its own.
    fn on(&self, mut boards: Boards) -> Result<Boards, String> {
        let read = |what: &str, text: &Option<String>| {
            skin::color(what, text.as_deref())
        };
        if let Some(body) = read("wood", &self.wood)? {
            boards.wood = shaded(body);
        }
        if let Some(body) = read("metal", &self.metal)? {
            boards.metal = shaded(body);
        }
        if let Some(screen) = read("screen", &self.screen)? {
            if brightness(screen) > SCREEN_MAX {
                return Err("screen: must be a dark colour, as the text on \
                            it is white"
                    .to_owned());
            }
            boards.screen = screen;
        }
        if let Some(light) = read("light", &self.light)? {
            boards.light = light;
        }
        if let Some(accent) = read("accent", &self.accent)? {
            boards.accent = (accent, shaded(accent).deep);
        }
        if let Some(ground) = read("button", &self.button)? {
            boards.button.0 = ground;
        }
        if let Some(icon) = read("icon", &self.icon)? {
            boards.button.1 = icon;
        }
        Ok(boards)
    }
}

impl Own {
    /// The one called `name` that `source` describes, in the folder `dir`.
    fn read(name: &str, dir: &Path, source: Source) -> Result<Self, String> {
        let raw: Raw = toml::from_str(&source.0).map_err(|e| e.to_string())?;
        let like = raw.like.as_deref().unwrap_or("pirate");
        let gel = Gel::BUILT_IN.into_iter().find(|g| g.names().0 == like);
        let boards = gel.and_then(rustic::of);
        let (Some(gel), Some(boards)) = (gel, boards) else {
            return Err(format!(
                "like: '{like}' isn't \"pirate\", \"west\" or \"beach\""
            ));
        };
        let mut boards = raw.colors.on(*boards)?;
        if let Some(sign) = raw.sign {
            boards.sign = sign;
        }
        raw.looks.check()?;
        let mut pictures = Vec::new();
        for part in PARTS {
            let file = dir.join(format!("{part}.png"));
            // Books are always drawn.
            if part == "books" || !file.is_file() {
                continue;
            }
            let size = std::fs::read(&file)
                .map_err(|e| e.to_string())
                .and_then(|png| skin::picture_size(&png))
                .map_err(|e| format!("{part}.png: {e}"))?;
            // It's turned about its middle as it's sipped from.
            if part == "mug" && size.0 != size.1 {
                return Err("mug.png: must be as wide as it's tall".into());
            }
            pictures.push((part, size));
        }
        let label = raw.name.trim();
        Ok(Self {
            name: name.to_owned(),
            label: if label.is_empty() { name } else { label }.to_owned(),
            about: raw.about.trim().to_owned(),
            like: gel,
            boards,
            dir: dir.to_owned(),
            looks: raw.looks,
            pictures,
            source,
        })
    }

    /// The name of the look `part` has, unless it's drawn in this style.
    pub fn look(&self, part: &str) -> Option<&str> {
        self.looks.of(part)
    }

    /// Its own file called `name`, if it has one.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        let path = self.dir.join(name);
        self.source
            .1
            .iter()
            .any(|(p, _)| *p == path)
            .then_some(path)
    }

    /// Its own picture of the `part` on the desk, if it has one, with its
    /// size in pixels.
    pub fn picture(&self, part: &str) -> Option<(PathBuf, (u32, u32))> {
        let (_, size) = self.pictures.iter().find(|(p, _)| *p == part)?;
        Some((self.dir.join(format!("{part}.png")), *size))
    }

    /// The wallpaper that goes with it.
    pub fn wallpaper(&self) -> Option<PathBuf> {
        WALLPAPERS.into_iter().find_map(|name| self.file(name))
    }

    /// What recolours the pictures of the look it starts from, if it has
    /// other colours.
    pub fn dye(&self) -> Option<Dye> {
        let from = rustic::of(self.like)?;
        let to = &self.boards;
        let ramp = |tint: Tint| [tint.deep, tint.body, tint.light];
        let flat = |color: Rgb| [color; 3];
        let accent = |(body, edge): (Rgb, Rgb)| [edge, body, body];
        Dye::new(vec![
            (ramp(from.wood), ramp(to.wood)),
            (ramp(from.metal), ramp(to.metal)),
            (accent(from.accent), accent(to.accent)),
            (flat(from.button.0), flat(to.button.0)),
            (flat(from.button.1), flat(to.button.1)),
            (flat(from.screen), flat(to.screen)),
            (flat(from.light), flat(to.light)),
        ])
    }
}

/// Every style there has been, and the ones there are now.
struct Known {
    /// Each that was ever read. They're never freed, so a widget's look can
    /// hold on to one: a few hundred bytes for each time one is edited.
    made: Vec<&'static Own>,
    /// Those there are, by name, or what's wrong with one.
    now: Vec<(String, Result<&'static Own, String>)>,
}

/// The styles.
static KNOWN: Mutex<Known> = Mutex::new(Known {
    made: Vec::new(),
    now: Vec::new(),
});

/// The styles, even if another thread panicked while it had them.
fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The files of the style in `dir`, and when each was last changed.
fn files(dir: &Path) -> Files {
    let entries = std::fs::read_dir(dir).into_iter().flatten();
    let mut files: Files = entries
        .filter_map(Result::ok)
        .map(|entry| {
            let changed = entry.metadata().and_then(|m| m.modified()).ok();
            (entry.path(), changed)
        })
        .collect();
    files.sort_unstable();
    files
}

/// The folders of the styles next to the config, in `base`, by name.
fn folders(base: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(base.join(FOLDER)).into_iter().flatten();
    let mut folders: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join(FILE).is_file())
        .collect();
    folders.sort_unstable();
    folders
}

/// Every file of the styles next to the config, in `base`, and when each
/// was last changed: something to tell whether to read them again.
pub fn stamps(base: &Path) -> Files {
    folders(base).iter().flat_map(|dir| files(dir)).collect()
}

/// Reads the styles next to the config, in `base`, in place of those there
/// were. What's wrong with one is logged, and said when it's asked for.
pub fn load(base: &Path) {
    let mut now = Vec::new();
    for dir in folders(base) {
        let name = dir.file_name().and_then(|name| name.to_str());
        let Some(name) = name.map(str::to_owned) else {
            continue;
        };
        let style = load_one(&name, &dir);
        if let Err(error) = &style {
            log!("style '{name}': {error}");
        }
        now.push((name, style));
    }
    known().now = now;
}

/// The style called `name` in the folder `dir`: the same one as before if
/// it hasn't changed.
fn load_one(name: &str, dir: &Path) -> Result<&'static Own, String> {
    if !skin::is_name(name) || is_taken(name) {
        return Err("its folder needs another name: letters, digits, - and \
                    _, and not that of a look there is"
            .to_owned());
    }
    let file = dir.join(FILE);
    let size = std::fs::metadata(&file).map_or(0, |m| m.len());
    if size > FILE_MAX {
        return Err(format!("{FILE} is too big"));
    }
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("can't read {FILE}: {e}"))?;
    let source = (text, files(dir));
    let same = |own: &&&Own| own.dir == dir && own.source == source;
    if let Some(own) = known().made.iter().find(same) {
        return Ok(own);
    }
    let own = Own::read(name, dir, source)?;
    let own: &'static Own = Box::leak(Box::new(own));
    known().made.push(own);
    Ok(own)
}

/// Whether a look that's built in is called `name`.
fn is_taken(name: &str) -> bool {
    let kinds = [crate::tv::KIND, crate::deck::KIND, crate::crt::KIND];
    name == "book"
        || kinds.iter().any(|kind| kind.has(name))
        || ClockLook::built_in().iter().any(|l| l.names().0 == name)
        || Prop::ALL.iter().any(|(_, _, style, _)| *style == name)
}

/// The styles that work, by name.
pub fn all() -> Vec<&'static Own> {
    let known = known();
    let all = known.now.iter().filter_map(|(_, own)| own.as_ref().ok());
    all.copied().collect()
}

/// The style called `name`, if there is one that works.
pub fn named(name: &str) -> Option<&'static Own> {
    all().into_iter().find(|own| own.name == name)
}

/// Says that `style` isn't one of `names`, or what's wrong with it if it's
/// one someone made that doesn't work.
pub fn not_a_style(style: &str, names: &[&str]) -> String {
    let broken = broken().into_iter().find(|(name, _)| name == style);
    match broken {
        Some((name, error)) => format!("style '{name}': {error}"),
        None => format!("style isn't one of: {}", names.join(", ")),
    }
}

/// The styles that don't work, by name, and what's wrong with each.
pub fn broken() -> Vec<(String, String)> {
    let known = known();
    let wrong = known.now.iter().filter_map(|(name, own)| {
        let error = own.as_ref().err()?;
        Some((name.clone(), error.clone()))
    });
    wrong.collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Own, load, named, stamps};
    use crate::color::rgb;
    use crate::config;
    use crate::widgets::rustic::Sign;
    use crate::widgets::{ClockLook, Gel, Prop, Widget};

    fn read(text: &str) -> Result<Own, String> {
        Own::read("x", Path::new("x"), (text.to_owned(), Vec::new()))
    }

    #[test]
    fn a_name_is_enough() {
        let own = read("name = \"Plain\"").unwrap();
        assert_eq!((own.label.as_str(), own.like), ("Plain", Gel::Pirate));
        assert!(own.dye().is_none(), "nothing to recolour");
        assert!(own.wallpaper().is_none());
    }

    #[test]
    fn the_guides_example_works() {
        let guide = include_str!("../../docs/STYLES.md").replace('\r', "");
        let blocks: Vec<_> = guide
            .split("```toml\n")
            .skip(1)
            .filter_map(|rest| rest.split("```").next())
            .collect();
        let own = read(&blocks.concat()).unwrap();
        assert_eq!((blocks.len(), own.like), (2, Gel::West));
        assert_eq!(own.look("clock"), Some("flip"));
    }

    #[test]
    fn colours_change_the_boards_and_the_pictures() {
        let own = read(
            "name = \"Blue\"\nlike = \"west\"\nsign = \"none\"\n\
             [colors]\nwood = \"#204080\"\nicon = \"#010203\"",
        )
        .unwrap();
        let boards = own.boards;
        assert_eq!(boards.wood.body, rgb(0x20, 0x40, 0x80));
        assert_eq!(boards.button.1, rgb(1, 2, 3));
        assert_eq!(boards.sign, Sign::None);
        let west = super::rustic::WEST;
        assert_eq!(boards.metal, west.metal, "the others stay");
        let new = own.dye().unwrap().color(west.wood.body);
        assert!(new.b > new.r, "{new:?}");
    }

    #[test]
    fn says_what_is_wrong() {
        for (text, says) in [
            ("", "name"),
            ("name = \"A\"\nlike = \"jelly\"", "beach"),
            ("name = \"A\"\n[colors]\nwood = \"red\"", "wood"),
            ("name = \"A\"\n[colors]\nscreen = \"#ffffff\"", "dark"),
            ("name = \"A\"\n[colors]\nwod = \"#ffffff\"", "wod"),
            ("name = \"A\"\n[looks]\nclock = \"nope\"", "walnut"),
            ("name = \"A\"\n[looks]\ntv = \"nope\"", "vintage"),
            ("name = \"A\"\n[looks]\nlamp = \"nope\"", "terrarium"),
        ] {
            let error = read(text).err().unwrap();
            assert!(error.contains(says), "{text}: {error}");
        }
    }

    #[test]
    fn the_config_can_ask_for_one() {
        let base = std::env::temp_dir()
            .join(format!("wallflex-styles-{}", std::process::id()));
        let write = |name: &str, text: &str| {
            let dir = base.join("Styles").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("style.toml"), text).unwrap();
        };
        write(
            "cabin",
            "name = \"Cabin\"\nlike = \"west\"\n[looks]\nclock = \"flip\"",
        );
        write("bad", "name = 1");
        write("deco", "name = \"Taken\"");
        load(&base);
        let own = named("cabin").unwrap();
        assert!(named("bad").is_none() && named("deco").is_none());
        let widget = |kind: &str, style: &str| {
            let text = format!(
                "[[layout]]\n[[layout.widget]]\nkind = \"{kind}\"\n\
                 style = \"{style}\""
            );
            let settings = config::parse(&text).map_err(|e| e.to_string())?;
            Ok::<_, String>(settings.layouts[0].widgets[0].widget)
        };
        let clock = widget("clock", "cabin").unwrap();
        assert_eq!(clock, Widget::Clock(ClockLook::Flip));
        let Widget::Prop(Prop::Lamp(_, dress), _) =
            widget("lamp", "cabin").unwrap()
        else {
            panic!("not a lamp");
        };
        assert_eq!(dress, Some(own));
        assert!(widget("cpu", "cabin").is_ok());
        let error = widget("cpu", "bad").unwrap_err();
        assert!(error.contains("name"), "{error}");
        // The same one, until it's changed.
        let before = stamps(&base);
        load(&base);
        assert_eq!(named("cabin"), Some(own));
        write("cabin", "name = \"Cabin 2\"");
        assert_ne!(stamps(&base), before);
        load(&base);
        assert_eq!(named("cabin").unwrap().label, "Cabin 2");
        std::fs::remove_dir_all(&base).unwrap();
        load(&base);
        assert!(named("cabin").is_none());
    }
}
