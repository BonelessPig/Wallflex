//! The computer monitors the panel can be shown on: pictures with a
//! description of what's where (`crate::skin`). How tall the panel is
//! depends on the PC's parts, so some rows of the picture are repeated,
//! or left out, to make the screen fit it.

use std::borrow::Cow;
use std::path::Path;

use serde::Deserialize;

use crate::canvas::Area;
use crate::image::Image;
use crate::skin::{self, Choice, Kind, Spot, area, scaled, spot};

/// The monitors' kind.
const KIND: Kind = Kind {
    what: "monitor",
    folder: "Monitors",
    built_in: &BUILT_IN,
};
/// The built-in monitors: name, description file and picture.
const BUILT_IN: [skin::BuiltIn; 8] = [
    (
        "crt",
        include_str!("../assets/monitors/crt.toml"),
        include_bytes!("../assets/monitors/crt.png"),
    ),
    (
        "hologram",
        include_str!("../assets/monitors/hologram.toml"),
        include_bytes!("../assets/monitors/hologram.png"),
    ),
    (
        "jelly",
        include_str!("../assets/monitors/jelly.toml"),
        include_bytes!("../assets/monitors/jelly.png"),
    ),
    (
        "brat",
        include_str!("../assets/monitors/brat.toml"),
        include_bytes!("../assets/monitors/brat.png"),
    ),
    (
        "deco",
        include_str!("../assets/monitors/deco.toml"),
        include_bytes!("../assets/monitors/deco.png"),
    ),
    (
        "pirate",
        include_str!("../assets/monitors/pirate.toml"),
        include_bytes!("../assets/monitors/pirate.png"),
    ),
    (
        "west",
        include_str!("../assets/monitors/west.toml"),
        include_bytes!("../assets/monitors/west.png"),
    ),
    (
        "beach",
        include_str!("../assets/monitors/beach.toml"),
        include_bytes!("../assets/monitors/beach.png"),
    ),
];
/// How much bigger than it is a picture may be shown.
const ENLARGE_MAX: u32 = 2;

/// A monitor's description and its picture file, not yet decoded.
#[derive(Debug)]
pub struct Source {
    /// The description.
    pub spec: Spec,
    /// The PNG file.
    pub png: Cow<'static, [u8]>,
}

/// What's where on a monitor, in design units.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// What to call it in the settings app.
    pub label: String,
    /// The picture's width and height in pixels.
    pixels: (u32, u32),
    /// The picture's width and height, before it's made to fit.
    size: (f64, f64),
    /// Where the panel goes, before it's made to fit.
    screen: Area,
    /// The rows that are repeated to make it taller, from and to, as
    /// shares of the picture's height.
    pub grows: (f64, f64),
    /// The power button, if it has one, before it's made to fit.
    power: Option<Area>,
    /// The lamp that's lit while it's on, likewise.
    lamp: Option<Spot>,
    /// The button that turns to the next page, likewise.
    page: Option<Area>,
}

/// A monitor ready to draw.
pub struct Monitor {
    /// What's where.
    pub spec: Spec,
    /// Its picture, once for each width it's shown at, so it can always
    /// be copied as it is.
    pub images: Vec<Image>,
}

impl Monitor {
    /// The picture closest to `width` pixels wide.
    pub fn image(&self, width: f64) -> Option<&Image> {
        skin::closest(&self.images, width)
    }
}

impl Spec {
    /// How wide it is.
    pub fn width(&self) -> f64 {
        self.size.0
    }

    /// Where the panel's top left goes.
    pub fn spot(&self) -> (f64, f64) {
        (self.screen.x0, self.screen.y0)
    }

    /// Its size round a panel `height` tall.
    pub fn fitted(&self, height: f64) -> (f64, f64) {
        let (wide, tall) = self.size;
        let shortest = tall * (1.0 - (self.grows.1 - self.grows.0));
        let around = tall - (self.screen.y1 - self.screen.y0);
        (wide, (around + height).max(shortest))
    }

    /// Whether it has another page to turn to.
    pub fn has_page(&self) -> bool {
        self.page.is_some()
    }

    /// Whether it can be turned off.
    pub fn has_power(&self) -> bool {
        self.power.is_some()
    }

    /// How much lower what's under the screen is round a panel `height`
    /// tall.
    fn drop(&self, height: f64) -> f64 {
        self.fitted(height).1 - self.size.1
    }

    /// Where the power button is round a panel `height` tall.
    pub fn power(&self, height: f64) -> Option<Area> {
        self.lowered(self.power, height)
    }

    /// Where the page button is round a panel `height` tall.
    pub fn page(&self, height: f64) -> Option<Area> {
        self.lowered(self.page, height)
    }

    /// Where a button is round a panel `height` tall.
    fn lowered(&self, key: Option<Area>, height: f64) -> Option<Area> {
        let drop = self.drop(height);
        key.map(|key| Area {
            y0: key.y0 + drop,
            y1: key.y1 + drop,
            ..key
        })
    }

    /// Where the lamp is round a panel `height` tall.
    pub fn lamp(&self, height: f64) -> Option<Spot> {
        let drop = self.drop(height);
        self.lamp.map(|lamp| Spot {
            centre: (lamp.centre.0, lamp.centre.1 + drop),
            ..lamp
        })
    }

    /// The size to decode the picture at when it's shown `pixels` wide.
    pub fn decode_size(&self, pixels: u32) -> (u32, u32) {
        let (wide, tall) = self.pixels;
        let most = |side: u32| side.saturating_mul(ENLARGE_MAX);
        skin::decode_size((most(wide), most(tall)), pixels)
    }
}

/// Reads a monitor's description and picture file.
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

/// The monitors to choose from: the built-in ones, then the working ones
/// in the `Monitors` folder in `dir`, by name.
pub fn list(dir: Option<&Path>) -> Vec<(String, Spec)> {
    skin::list(&KIND, dir)
        .into_iter()
        .filter_map(|choice| {
            let spec = load(&choice).ok()?.spec;
            Some((choice.name().to_owned(), spec))
        })
        .collect()
}

/// A monitor's TOML file, as written, in picture pixels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMonitor {
    /// What to call it in the settings app.
    name: String,
    /// Where the panel goes: left, top, width and height.
    screen: [u32; 4],
    /// The rows that can be repeated: from and to.
    grows: [u32; 2],
    /// The power button, under the screen: left, top, width and height.
    power: Option<[u32; 4]>,
    /// The lamp that's lit while it's on, under the screen: its middle
    /// and radius.
    lamp: Option<[u32; 3]>,
    /// The button that turns to the weather and back, likewise as `power`.
    page: Option<[u32; 4]>,
}

/// Checks a description against its picture.
fn parse(text: &str, png: &[u8]) -> Result<Spec, String> {
    let raw: RawMonitor = toml::from_str(text).map_err(|e| e.to_string())?;
    let pixels = skin::picture_size(png)?;
    let screen = area("screen", raw.screen, pixels)?;
    let [from, to] = raw.grows.map(f64::from);
    if from < screen.y0 || to > screen.y1 || from >= to {
        return Err("grows isn't two rows of the screen, top first".to_owned());
    }
    let power = raw
        .power
        .map(|key| area("power", key, pixels))
        .transpose()?;
    let lamp = raw
        .lamp
        .map(|lamp| spot("lamp", lamp, pixels))
        .transpose()?;
    let page = raw.page.map(|key| area("page", key, pixels)).transpose()?;
    // They move down as the screen grows.
    if [power, page].into_iter().flatten().any(|key| key.y0 < to)
        || lamp.is_some_and(|lamp| lamp.centre.1 - lamp.radius < to)
    {
        return Err(
            "power, lamp and page must be below the rows in grows".to_owned()
        );
    }
    // The screen is as wide as the panel.
    let scale = crate::widgets::PANEL_W / (screen.x1 - screen.x0);
    let tall = f64::from(pixels.1);
    Ok(Spec {
        label: raw.name,
        pixels,
        size: (f64::from(pixels.0) * scale, tall * scale),
        screen: scaled(screen, scale),
        grows: (from / tall, to / tall),
        power: power.map(|key| scaled(key, scale)),
        lamp: lamp.map(|lamp| lamp.scaled(scale)),
        page: page.map(|key| scaled(key, scale)),
    })
}

#[cfg(test)]
mod tests {
    use super::{BUILT_IN, list, parse};
    use crate::skin::tests::png;
    use crate::widgets::PANEL_W;

    /// Whether two lengths are as good as the same.
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn built_in_monitors_are_valid() {
        assert_eq!(list(None).len(), BUILT_IN.len());
    }

    #[test]
    fn fits_the_panel() {
        let text = "name = \"M\"\nscreen = [50, 40, 100, 120]\n\
                    grows = [80, 100]\npower = [150, 170, 20, 10]";
        let spec = parse(text, &png(200, 200)).unwrap();
        let unit = PANEL_W / 100.0;
        assert!(near(spec.width(), 200.0 * unit));
        assert!(near(spec.spot().0, 50.0 * unit));
        let height = |panel: f64| spec.fitted(panel).1;
        assert!(near(height(300.0 * unit), 380.0 * unit), "grows");
        let key = spec.power(300.0 * unit).unwrap();
        assert!(near(key.y0, 350.0 * unit), "stays at the bottom");
        assert!(near(height(110.0 * unit), 190.0 * unit), "shrinks");
        assert!(near(height(1.0), 180.0 * unit), "only so far");
        assert_eq!(spec.decode_size(100), (100, 100));
        assert_eq!(spec.decode_size(900), (400, 400));
    }

    #[test]
    fn refuses_bad_descriptions() {
        for text in [
            "screen = [150, 40, 100, 120]\ngrows = [80, 100]",
            "screen = [50, 40, 100, 120]\ngrows = [100, 80]",
            "screen = [50, 40, 100, 120]\ngrows = [10, 80]",
            "screen = [50, 40, 100, 120]",
            "screen = [50, 40, 100, 120]\ngrows = [80, 100]\n\
             power = [150, 90, 20, 10]",
        ] {
            let text = format!("name = \"M\"\n{text}");
            assert!(parse(&text, &png(200, 200)).is_err(), "{text}");
        }
    }
}
