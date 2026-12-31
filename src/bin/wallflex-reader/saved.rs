//! What the reader remembers between runs, in `reader.json` next to
//! Wallflex's settings: whether it's pinned and to which side, the last
//! guide shown, the sizes it was resized to, where the floating panel
//! was dragged to, how far the page is zoomed
//! (Ctrl and the mouse wheel), the reading style (theme, font, size,
//! spacing), the corner the menu dot sits in, and where the reader was
//! when it closed (the web page or Claude address, and how far down), so
//! it opens there again.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::corner::Corner;
use crate::place::Edge;
use crate::style::Style;

/// The file's name, next to the settings file.
pub const FILE: &str = "reader.json";
/// [`Saved::scroll`] at the very bottom of the page.
pub const SCROLL_FULL: u32 = 10_000;

/// What's remembered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Docked as a pane rather than floating.
    pub pinned: bool,
    /// The side it docks against; `None` until one is picked, meaning
    /// the side nearer the book icon.
    pub side: Option<Edge>,
    /// The last guide shown, by name.
    pub last: Option<String>,
    /// The floating panel's size, as on a 1080p monitor at 100%
    /// scaling; `None` for the usual size.
    pub panel: Option<(i32, i32)>,
    /// The docked pane's width, likewise.
    pub pane: Option<i32>,
    /// Where the floating panel's top-left corner was dragged to, in
    /// desktop pixels; `None` for the corner nearest the book icon.
    pub spot: Option<(i32, i32)>,
    /// The page's zoom on top of the usual size (1 = as usual).
    pub zoom: f64,
    /// How guides look.
    pub style: Style,
    /// The corner the menu dot sits in.
    pub corner: Corner,
    /// The contents list is pinned in the page's left margin.
    pub contents: bool,
    /// The pinned contents column's width in page pixels; `None` for
    /// the usual width.
    pub rail: Option<u32>,
    /// How far down the guide or web page was scrolled when the reader
    /// closed, in [`SCROLL_FULL`]ths (0 is the top).
    pub scroll: u32,
    /// The web page being read (reader mode) when the reader closed.
    pub web: Option<String>,
    /// The claude.ai address shown when the reader closed (checked
    /// before it's opened again).
    pub claude: Option<String>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            pinned: false,
            side: None,
            last: None,
            panel: None,
            pane: None,
            spot: None,
            zoom: 1.0,
            style: Style::default(),
            corner: Corner::default(),
            contents: false,
            rail: None,
            scroll: 0,
            web: None,
            claude: None,
        }
    }
}

impl Saved {
    /// Reads `path`; the defaults if it's missing or unreadable.
    /// The style is checked, since the file can be edited by hand.
    pub fn load(path: &Path) -> Self {
        let saved: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            style: saved.style.clone().checked(),
            scroll: saved.scroll.min(SCROLL_FULL),
            ..saved
        }
    }

    /// Takes over the theme and the menu dot's corner from `look`, which
    /// the guides and the settings share.
    pub fn wear(&mut self, look: &Self) {
        self.style = look.style.clone();
        self.corner = look.corner;
    }

    /// Writes to `path`.
    ///
    /// # Errors
    ///
    /// The I/O error if it can't be written.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::{SCROLL_FULL, Saved};
    use crate::corner::Corner;
    use crate::place::Edge;
    use crate::style::Style;

    #[test]
    fn round_trips() {
        let path = std::env::temp_dir()
            .join(format!("wallflex-reader-{}.json", std::process::id()));
        let saved = Saved {
            pinned: true,
            side: Some(Edge::Left),
            last: Some("Games/Setup.md".to_owned()),
            panel: Some((600, 800)),
            pane: Some(400),
            spot: Some((-1200, 40)),
            zoom: 1.25,
            style: Style {
                theme: "sepia".to_owned(),
                ..Style::default()
            },
            corner: Corner::BottomRight,
            contents: true,
            rail: Some(240),
            scroll: 5_000,
            web: Some("https://en.wikipedia.org/wiki/Rust".to_owned()),
            claude: Some("https://claude.ai/chat/1".to_owned()),
        };
        saved.save(&path).unwrap();
        let loaded = Saved::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, saved);
    }

    #[test]
    fn wears_only_the_look() {
        let look = Saved {
            corner: Corner::TopRight,
            zoom: 2.0,
            ..Saved::default()
        };
        let mut saved = Saved::default();
        saved.wear(&look);
        assert_eq!(saved.corner, Corner::TopRight);
        assert!((saved.zoom - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn falls_back_to_defaults() {
        let missing = std::path::Path::new("Z:\\nowhere\\reader.json");
        assert_eq!(Saved::load(missing), Saved::default());
        assert_eq!(
            serde_json::from_str::<Saved>("{\"pinned\":true}").unwrap(),
            Saved {
                pinned: true,
                ..Saved::default()
            }
        );
    }

    #[test]
    fn keeps_scroll_in_range() {
        let path = std::env::temp_dir()
            .join(format!("wallflex-reader-s{}.json", std::process::id()));
        std::fs::write(&path, "{\"scroll\":99999}").unwrap();
        let loaded = Saved::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.scroll, SCROLL_FULL);
    }
}
