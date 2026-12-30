//! The `YouTube` widget: the video's still picture with a play button,
//! and a row of text buttons, usually in a TV (`crate::tv`). While a
//! video plays, the player's window (`wallflex-player.exe`), cut to the
//! screen's shape, covers the picture; the rest stays, so nothing is
//! ever drawn over the video. The app acts on the clicks; this only
//! draws.

use super::{Action, Align, HEAD_SIZE, INK, Pen, QUIET};
use crate::canvas::{Area, Paint};
use crate::color::Rgb;
use crate::image::Image;
use crate::player::Shape;
use crate::tv::Tv;
use crate::youtube::Link;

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
/// Shown before there's anything to play.
const HINT: &str = "COPY A YOUTUBE LINK, THEN CLICK PASTE LINK";

/// The widget's state.
#[derive(Default)]
pub struct YoutubeUi {
    /// What the play button plays.
    link: Option<Link>,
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
}

impl YoutubeUi {
    /// Changes what the play button plays.
    pub fn set_link(&mut self, link: Option<Link>) {
        self.link = link;
        self.note = None;
    }

    /// What the play button plays.
    pub fn link(&self) -> Option<&Link> {
        self.link.as_ref()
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
                )
            })
            .cloned();
        let changed = hover != self.hover;
        self.hover = hover;
        changed
    }

    /// The still picture's address, the first time it's needed.
    pub fn wanted_image(&mut self) -> Option<String> {
        let url = self.link.as_ref()?.thumbnail_url()?;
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
    /// play button and the row, in the widget's units.
    pub fn highlight_areas(&self, width: u16) -> Vec<Area> {
        let frame = self.frame(width);
        let (x, y) = middle(frame.video);
        let play = Area {
            x0: x - DISC,
            y0: y - DISC,
            x1: x + DISC,
            y1: y + DISC,
        };
        vec![play, frame.row]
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
        }
    }

    /// Draws the widget, for a video `width` units wide.
    pub(super) fn draw(&self, pen: &mut Pen<'_, '_>, width: u16) {
        let frame = self.frame(width);
        let video = frame.video;
        let middle = middle(video);
        // A TV that's off is black; without one, an empty area shows as
        // a faint box.
        let (color, alpha) = if self.tv.is_some() {
            (Rgb::BLACK, 1.0)
        } else {
            (INK, EMPTY)
        };
        pen.fill(video, Paint { color, alpha });
        if let Some(image) = self.still() {
            pen.image_area(widescreen(video), image);
        }
        if let Some(tv) = &self.tv {
            pen.image_area(frame.set, &tv.image);
        }
        if self.link.is_some() {
            let hovered = self.hover == Some(Action::YoutubePlay);
            let alpha = if hovered { DISC_ALPHA.1 } else { DISC_ALPHA.0 };
            pen.circle(middle, DISC, Rgb::BLACK, alpha);
            pen.play_mark(middle, MARK);
            pen.hit(video, Action::YoutubePlay);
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
        self.draw_row(pen, frame.row);
    }

    /// The current video's still picture, once it's here.
    fn still(&self) -> Option<&Image> {
        let url = self.link.as_ref()?.thumbnail_url()?;
        let (of, image) = self.picture.as_ref()?;
        (*of == url).then_some(image)
    }

    /// The buttons and any note, sized to `row`.
    fn draw_row(&self, pen: &mut Pen<'_, '_>, row: Area) {
        let size = ((row.y1 - row.y0) / ROW_H)
            .clamp(TEXT_RANGE.0, TEXT_RANGE.1)
            * HEAD_SIZE;
        let left = row.x0 + BUTTON_PAD;
        self.button(pen, row, (left, size), PASTE, Action::YoutubePaste);
        if let Some(note) = self.note {
            let x = left + text_width(PASTE, size) + BUTTON_PAD * 2.0;
            let baseline = baseline(row, size);
            pen.text((x, baseline), size, 1.0, Align::Left, note);
        }
        if self.playing {
            let x = row.x1 - text_width(CLOSE, size) - BUTTON_PAD;
            self.button(pen, row, (x, size), CLOSE, Action::YoutubeClose);
        }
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
    super::count_to_f64(text.len()) * size * CHAR_WIDTH
}

#[cfg(test)]
mod tests {
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::image::Image;
    use crate::player::Shape;
    use crate::tv::{Choice, Tv};
    use crate::widgets::{Action, Dashboard, Drawing, Widget};
    use crate::youtube::Link;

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
        assert_eq!(actions(&dashboard), [Action::YoutubePaste]);
        dashboard.youtube.set_link(Link::parse("youtu.be/abc"));
        assert_eq!(
            actions(&dashboard),
            [Action::YoutubePlay, Action::YoutubePaste]
        );
        dashboard.youtube.set_playing(true);
        assert!(actions(&dashboard).contains(&Action::YoutubeClose));
    }

    #[test]
    fn shows_the_picture_of_its_own_link() {
        let mut dashboard = Dashboard::default();
        dashboard.youtube.set_link(Link::parse("youtu.be/abc"));
        let url = dashboard.wanted_images().pop().unwrap();
        assert!(dashboard.wanted_images().is_empty(), "asked twice");
        let red = Image {
            width: 1,
            height: 1,
            pixels: vec![0xFFFF_0000],
        };
        dashboard.add_image(url, red);
        assert_eq!(render(&dashboard).0[CORNER] & 0xFF_FFFF, 0xFF_0000);
        dashboard.youtube.set_link(Link::parse("youtu.be/other"));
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
        assert!(pixels.iter().all(|p| p & 0xFF_FFFF == 0xFF00));
    }
}
