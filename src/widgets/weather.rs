//! The weather widget: a newspaper with the forecast as its front page,
//! or a pane of glass or plastic. The same forecast is a channel on the TVs and a
//! page on the panel's monitor (`board`).

/// The forecast laid out for a screen.
pub(super) mod board;
/// The sun, clouds, rain and so on.
mod icons;
/// The newspaper.
mod paper;

use super::Pen;
use super::gel::{self, Gel};
use super::pane::{self, Glass};
use crate::canvas::Area;
use crate::skin;
use crate::weather::Weather;

/// How the weather widget looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A newspaper.
    #[default]
    Paper,
    /// A pane of glass or plastic.
    Pane(Glass),
}

impl Look {
    /// Every look, for tests.
    #[cfg(test)]
    const ALL: [Self; 8] = [
        Self::Paper,
        Self::Pane(Glass::Hologram),
        Self::Pane(Glass::Gel(Gel::Jelly)),
        Self::Pane(Glass::Gel(Gel::Brat)),
        Self::Pane(Glass::Gel(Gel::Deco)),
        Self::Pane(Glass::Gel(Gel::Pirate)),
        Self::Pane(Glass::Gel(Gel::West)),
        Self::Pane(Glass::Gel(Gel::Beach)),
    ];

    /// The look called `style` in the config, if there's one.
    pub fn named(style: Option<&str>) -> Option<Self> {
        match style.map_or(skin::NONE, str::trim) {
            skin::NONE | "newspaper" => Some(Self::Paper),
            style => Glass::named(style).map(Self::Pane),
        }
    }
}

/// The widget's size, in units.
pub fn size(look: Look) -> (f64, f64) {
    match look {
        Look::Paper => paper::SIZE,
        Look::Pane(_) => pane::size(board::SIZE),
    }
}

/// Draws the widget. `twelve` is whether times have AM and PM.
pub(super) fn draw(
    pen: &mut Pen<'_, '_>,
    look: Look,
    weather: &Weather,
    twelve: bool,
) {
    match look {
        Look::Paper => paper::draw(pen, weather, twelve),
        Look::Pane(glass) => {
            pane::draw(pen, size(look), glass, gel::BLUE);
            let (wide, tall) = board::SIZE;
            let inside = Area {
                x0: pane::PAD,
                y0: pane::PAD,
                x1: pane::PAD + wide,
                y1: pane::PAD + tall,
            };
            let style = match glass {
                Glass::Hologram => &board::GLOW,
                Glass::Gel(Gel::Jelly) => &board::JELLY,
                Glass::Gel(Gel::Brat) => &board::BRAT,
                Glass::Gel(Gel::Deco) => &board::DECO,
                Glass::Gel(Gel::Pirate) => &board::PIRATE,
                Glass::Gel(Gel::West) => &board::WEST,
                Glass::Gel(Gel::Beach) => &board::BEACH,
            };
            board::draw(pen, inside, (weather, twelve), style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Dashboard, Widget};
    use super::{Glass, Look};
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::weather::Weather;

    /// The text of a drawn widget.
    fn text(dashboard: &Dashboard, look: Look) -> Vec<String> {
        const SIDE: usize = 420;
        let mut pixels = vec![0_u32; SIDE * SIDE];
        let mut canvas = Canvas::new(SIDE, SIDE, &mut pixels).unwrap();
        let widget = Widget::Weather(look);
        let drawing = dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
        let (wide, tall) = dashboard.size(widget);
        for label in &drawing.labels {
            let inside = label.x >= 0.0 && label.x <= wide;
            assert!(inside && label.y > 0.0 && label.y < tall, "{label:?}");
        }
        assert!(pixels.iter().any(|&p| p != 0));
        drawing.labels.into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn shows_the_forecast_or_why_not() {
        let mut dashboard = Dashboard::default();
        for look in Look::ALL {
            assert!(text(&dashboard, look).contains(&"ONE MOMENT".into()));
        }
        dashboard.weather = Weather::sample();
        for look in Look::ALL {
            let text = text(&dashboard, look);
            assert!(text.contains(&"72\u{b0}".into()), "{text:?}");
            assert!(text.contains(&"MON".into()), "{text:?}");
        }
    }

    #[test]
    fn looks_have_names() {
        assert_eq!(Look::named(None), Some(Look::Paper));
        assert_eq!(
            Look::named(Some("hologram")),
            Some(Look::Pane(Glass::Hologram))
        );
        assert_eq!(Look::named(Some("radio")), None);
    }
}
