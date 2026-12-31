//! What the reader's window shows: the guides, or Wallflex's settings.
//! Each is a copy of the reader of its own, with its own window, place
//! and size; they share the theme and the menu dot's corner.

use crate::place::PANEL_SIZE;
use crate::saved;

/// The settings panel's size on a 1080p monitor at 100% scaling: wide
/// enough for the monitors beside the tabs.
const SETTINGS_SIZE: (i32, i32) = (1120, 740);
/// What the settings view remembers, next to `reader.json`.
const SETTINGS_FILE: &str = "settings-view.json";

/// What a copy of the reader shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The guides.
    #[default]
    Guides,
    /// The settings app's page.
    Settings,
}

impl View {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Guides, Self::Settings];

    /// The other one.
    pub fn other(self) -> Self {
        match self {
            Self::Guides => Self::Settings,
            Self::Settings => Self::Guides,
        }
    }

    /// The file it remembers its window in.
    pub fn file(self) -> &'static str {
        match self {
            Self::Guides => saved::FILE,
            Self::Settings => SETTINGS_FILE,
        }
    }

    /// The floating panel's usual size, as on a 1080p monitor.
    pub fn panel_size(self) -> (i32, i32) {
        match self {
            Self::Guides => PANEL_SIZE,
            Self::Settings => SETTINGS_SIZE,
        }
    }

    /// Whether the floating window closes when it loses the focus. The
    /// settings don't: they may hold unsaved changes, and it's handy to
    /// look at the desktop with them open.
    pub fn closes_on_blur(self) -> bool {
        self == Self::Guides
    }
}

#[cfg(test)]
mod tests {
    use super::View;

    #[test]
    fn views_keep_apart() {
        for view in View::ALL {
            assert_ne!(view, view.other());
            assert_eq!(view, view.other().other());
            assert_ne!(view.file(), view.other().file());
        }
    }
}
