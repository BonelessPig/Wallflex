//! The channel guide: a list of the channels to click, shown over the TV
//! while what's on plays on. On a vintage TV it's a printed sheet held
//! up by a hand (`assets/guide/paper.svg`), on a hologram a pane of
//! glass with the video behind it. `win32/guide.rs` puts it in a window.

use super::{CAP_HALF, Pen, YoutubeUi, draw_mark, fit, middle};
use crate::canvas::{Area, Canvas, Paint};
use crate::color::Rgb;
use crate::image::Image;
use crate::logo::Logo;
use crate::widgets::pane;
pub use crate::widgets::pane::Glass as Pane;
use crate::widgets::{Align, Colors, INK, Label, gel};

/// The paper and the hand holding it.
pub const PAPER: &[u8] = include_bytes!("../../../assets/guide/paper.png");
/// Which parts of that are skin: from black, none, to white, all.
pub const SKIN: &[u8] = include_bytes!("../../../assets/guide/skin.png");
/// The skin's colour as drawn, between its light and its shade.
const DRAWN_SKIN: Rgb = Rgb {
    r: 0xd9,
    g: 0xa0,
    b: 0x78,
};
/// How wide the video is in the guide's units.
pub const VIDEO: f64 = 960.0;
/// The paper's size with the hand, and the pane of glass's.
const SIZE: ((f64, f64), (f64, f64)) = ((540.0, 900.0), (520.0, 520.0));
/// Where each is: how far its left edge is from the video's right one,
/// and its top below the video's.
const PLACE: ((f64, f64), (f64, f64)) = ((-350.0, -40.0), (-532.0, 10.0));
/// How far each slides up as it opens.
const SLIDE: (f64, f64) = (260.0, 24.0);
/// The printing's colour, faint and solid.
const PRINT: Rgb = Rgb {
    r: 0x33,
    g: 0x24,
    b: 0x15,
};
/// The pen that ringed the channel that's on.
const RED: Rgb = Rgb {
    r: 0xc0,
    g: 0x22,
    b: 0x1c,
};
/// The heading.
const TITLE: &str = "CHANNEL GUIDE";
/// A channel's name's size, as a share of its row's height.
const NAME: f64 = 0.4;
/// Its logo's, from the middle to each side.
const MARK: f64 = 0.27;
/// How far in the number, the logo and the name are, in row heights.
const COLUMNS: (f64, f64, f64) = (0.2, 1.1, 1.65);
/// How solid the row under the pointer is behind its text.
const HOVER: f64 = 0.16;
/// How many points the pen's ring has.
const RING_STEPS: u8 = 48;
/// How far past one turn the ring goes, as pens do.
const RING_TURN: f64 = 1.06;

/// What it's drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// A printed sheet.
    Paper,
    /// A pane of glass or plastic.
    Glass(Pane),
}

/// Where things are on it, in its units.
struct Sheet {
    /// The heading's middle and baseline, and its size.
    title: ((f64, f64), f64),
    /// The first row.
    row: Area,
    /// How many rows fit.
    rows: usize,
    /// The buttons to the page before and after, and the middle of the
    /// page number between them.
    pages: (Area, Area),
}

/// What can be clicked on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// A channel, counting from 0.
    Channel(usize),
    /// The page before.
    Back,
    /// The page after.
    Next,
}

/// The guide, while it's open.
#[derive(Debug)]
pub struct Guide {
    /// What it's drawn as.
    look: Look,
    /// What each channel is called, and its logo.
    channels: Vec<(String, Logo)>,
    /// The channel that's on.
    on: Option<usize>,
    /// The page that shows, counting from 0.
    page: usize,
    /// What's under the pointer, or chosen with the keys.
    marked: Option<Spot>,
    /// The colours its TV has instead of its look's own.
    colors: Colors,
}

impl YoutubeUi {
    /// The channel guide, if there are any channels; else a note says so.
    pub fn guide(&mut self) -> Option<Guide> {
        if self.channels.is_empty() {
            self.note = Some(super::NO_CHANNELS);
            return None;
        }
        let glass = self.tv.as_deref().and_then(|tv| tv.spec.buttons.glass());
        let channels = self.channels.iter().map(|channel| {
            let logo = channel.source.logo(&channel.name);
            (channel.name.to_uppercase(), logo)
        });
        let look = glass.map_or(Look::Paper, Look::Glass);
        let guide = Guide::new(look, channels.collect(), self.tuned_channel());
        Some(Guide {
            colors: self.colors(),
            ..guide
        })
    }

    /// Changes to channel `at`, counting from 0, picked from the guide.
    /// Returns whether something else is on now.
    pub fn pick_channel(&mut self, at: usize) -> bool {
        self.change_channel(at)
    }
}

impl Guide {
    /// A guide open at the page with the channel that's `on`.
    fn new(
        look: Look,
        channels: Vec<(String, Logo)>,
        on: Option<usize>,
    ) -> Self {
        let mut guide = Self {
            look,
            channels,
            on,
            page: 0,
            marked: None,
            colors: Colors::default(),
        };
        guide.show_channel(on.unwrap_or(0));
        guide
    }

    /// Whether it needs [`PAPER`]'s picture.
    pub fn is_paper(&self) -> bool {
        self.look == Look::Paper
    }

    /// Its size, in units of which the video is [`VIDEO`] wide.
    pub fn size(&self) -> (f64, f64) {
        self.own(SIZE)
    }

    /// Where it goes: how far right and down of the video's top-right
    /// corner its own top-left one is.
    pub fn place(&self) -> (f64, f64) {
        self.own(PLACE)
    }

    /// How far it slides up as it opens.
    pub fn slide(&self) -> f64 {
        self.own(SLIDE)
    }

    /// The paper's or the glass's of the two.
    fn own<T>(&self, (paper, glass): (T, T)) -> T {
        match self.look {
            Look::Paper => paper,
            Look::Glass(_) => glass,
        }
    }

    /// Where things are on it.
    fn sheet(&self) -> Sheet {
        let area = |x0, y0, x1, y1| Area { x0, y0, x1, y1 };
        match self.look {
            Look::Paper => Sheet {
                title: ((257.0, 104.0), 38.0),
                row: area(76.0, 134.0, 438.0, 192.0),
                rows: 7,
                pages: (
                    area(76.0, 562.0, 120.0, 606.0),
                    area(196.0, 562.0, 240.0, 606.0),
                ),
            },
            Look::Glass(_) => Sheet {
                title: ((260.0, 58.0), 30.0),
                row: area(28.0, 84.0, 492.0, 146.0),
                rows: 6,
                pages: (
                    area(180.0, 460.0, 220.0, 500.0),
                    area(300.0, 460.0, 340.0, 500.0),
                ),
            },
        }
    }

    /// How many pages there are.
    fn pages(&self) -> usize {
        self.channels.len().div_ceil(self.sheet().rows).max(1)
    }

    /// Turns to the page with channel `at`.
    fn show_channel(&mut self, at: usize) {
        self.page = at.checked_div(self.sheet().rows).unwrap_or(0);
    }

    /// Turns to the page after, or before unless `on`. Returns whether
    /// there's one.
    pub fn turn_page(&mut self, on: bool) -> bool {
        let last = self.pages().saturating_sub(1);
        let page = if on {
            self.page.saturating_add(1).min(last)
        } else {
            self.page.saturating_sub(1)
        };
        let turned = page != self.page;
        if turned && matches!(self.marked, Some(Spot::Channel(_))) {
            self.marked = None;
        }
        self.page = page;
        turned
    }

    /// Marks the channel after the one that's marked, or before it unless
    /// `on`, for the arrow keys.
    pub fn step(&mut self, on: bool) {
        let last = self.channels.len().saturating_sub(1);
        let from = match self.marked {
            Some(Spot::Channel(at)) => Some(at),
            _ => self.on,
        };
        let to = match (from, on) {
            (None, _) => 0,
            (Some(at), true) => at.saturating_add(1).min(last),
            (Some(at), false) => at.saturating_sub(1),
        };
        self.marked = Some(Spot::Channel(to));
        self.show_channel(to);
    }

    /// What's marked.
    pub fn marked(&self) -> Option<Spot> {
        self.marked
    }

    /// Marks what's under the pointer. Returns whether that's new.
    pub fn mark(&mut self, spot: Option<Spot>) -> bool {
        std::mem::replace(&mut self.marked, spot) != spot
    }

    /// The channels on the page that shows, and their rows.
    fn rows(&self) -> impl Iterator<Item = (usize, Area)> {
        let Sheet { row, rows, .. } = self.sheet();
        let tall = row.y1 - row.y0;
        let first = self.page.saturating_mul(rows);
        let last = self.channels.len().min(first.saturating_add(rows));
        (first..last).zip(0_u8..).map(move |(at, down)| {
            let y0 = row.y0 + tall * f64::from(down);
            let y1 = y0 + tall;
            (at, Area { y0, y1, ..row })
        })
    }

    /// What there is to click at this point.
    pub fn spot_at(&self, point: (f64, f64)) -> Option<Spot> {
        let inside = |area: Area| {
            (area.x0..area.x1).contains(&point.0)
                && (area.y0..area.y1).contains(&point.1)
        };
        let (back, next) = self.sheet().pages;
        if self.pages() > 1 && inside(back) {
            return Some(Spot::Back);
        }
        if self.pages() > 1 && inside(next) {
            return Some(Spot::Next);
        }
        self.rows()
            .find_map(|(at, row)| inside(row).then_some(Spot::Channel(at)))
    }

    /// Draws it at `scale` pixels to a unit, with `paper` decoded at its
    /// size if it's that. Returns the text to draw on top.
    pub fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        scale: f64,
        paper: Option<&Image>,
    ) -> Vec<Label> {
        let mut pen = Pen {
            canvas,
            scale,
            background: Rgb::BLACK,
            origin: (0.0, 0.0),
            colors: self.colors,
            dye: None,
            labels: Vec::new(),
            hits: Vec::new(),
        };
        let pen = &mut pen;
        let (x1, y1) = self.size();
        match (self.look, paper) {
            (Look::Glass(glass), _) => {
                pane::draw(pen, (x1, y1), glass, gel::BONDI);
            }
            (Look::Paper, Some(image)) => {
                let (x0, y0) = (0.0, 0.0);
                pen.image_area(Area { x0, y0, x1, y1 }, image);
            }
            (Look::Paper, None) => {}
        }
        // Text is blended onto what's drawn; its colour is premultiplied.
        pen.background = Rgb::BLACK;
        let ink = self.own((PRINT, INK));
        let sheet = self.sheet();
        let (title, size) = sheet.title;
        pen.text_in(ink, title, size, 1.0, Align::Center, TITLE);
        let mut line = |y: f64, alpha| {
            let y1 = y + 1.5;
            let color = ink;
            pen.fill(
                Area {
                    y0: y,
                    y1,
                    ..sheet.row
                },
                Paint { color, alpha },
            );
        };
        line(sheet.row.y0 - 6.0, 0.9);
        for (_, row) in self.rows() {
            line(row.y1, 0.25);
        }
        for (at, row) in self.rows() {
            self.draw_row(pen, at, row, ink);
        }
        if self.pages() > 1 {
            self.draw_pages(pen, &sheet, ink);
        }
        std::mem::take(&mut pen.labels)
    }

    /// Draws channel `at`'s row.
    fn draw_row(&self, pen: &mut Pen<'_, '_>, at: usize, row: Area, ink: Rgb) {
        let Some((name, logo)) = self.channels.get(at) else {
            return;
        };
        let tall = row.y1 - row.y0;
        let is_on = self.on == Some(at);
        if self.marked == Some(Spot::Channel(at)) {
            let (color, alpha) = (ink, HOVER);
            pen.fill(row, Paint { color, alpha });
        }
        let color = if is_on {
            match self.look {
                Look::Paper => RED,
                Look::Glass(glass) => glass.light(),
            }
        } else {
            ink
        };
        let size = tall * NAME;
        let (_, y) = middle(row);
        let base = y + size * CAP_HALF;
        let (number, mark, text) = COLUMNS;
        let number = (row.x0 + tall * number, base);
        let count = at.saturating_add(1).to_string();
        pen.text_in(color, number, size, 1.0, Align::Left, &count);
        draw_mark(pen, *logo, (row.x0 + tall * mark, y), tall * MARK, 1.0);
        let x0 = row.x0 + tall * text;
        // The longest names end at the row's edge, or before the sign
        // that it's on.
        let sign = self.own((0.0, tall * 1.5));
        let x1 = row.x1 - if is_on { sign } else { 0.0 } - tall * 0.15;
        let clip = Area { x0, x1, ..row };
        let name = fit(name, size, x1 - x0);
        pen.text_clipped((x0, base), size, (color, 1.0), clip, &name);
        if !is_on {
            return;
        }
        match self.look {
            Look::Paper => draw_ring(pen, row),
            Look::Glass(_) => {
                let bar = Area {
                    x1: row.x0 + tall * 0.07,
                    ..row
                };
                pen.fill(bar, Paint { color, alpha: 1.0 });
                let at = (row.x1 - tall * 0.15, y + tall * 0.27 * CAP_HALF);
                pen.text_in(
                    color,
                    at,
                    tall * 0.27,
                    1.0,
                    Align::Right,
                    "ON NOW",
                );
            }
        }
    }

    /// Draws the buttons to the other pages and which one this is.
    fn draw_pages(&self, pen: &mut Pen<'_, '_>, sheet: &Sheet, ink: Rgb) {
        let (back, next) = sheet.pages;
        let there = [
            (back, -1.0, Spot::Back, self.page > 0),
            (
                next,
                1.0,
                Spot::Next,
                self.page.saturating_add(1) < self.pages(),
            ),
        ];
        for (area, way, spot, more) in there {
            let (x, y) = middle(area);
            let reach = (area.x1 - area.x0) * 0.2;
            let color = ink;
            if self.marked == Some(spot) && more {
                let alpha = HOVER;
                pen.fill(area, Paint { color, alpha });
            }
            let corners = [
                (x - reach * way, y - reach * 1.2),
                (x + reach * way, y),
                (x - reach * way, y + reach * 1.2),
            ];
            let alpha = if more { 1.0 } else { 0.25 };
            pen.polygon(&corners, Paint { color, alpha });
        }
        let (x, y) = middle(Area {
            x1: next.x1,
            ..back
        });
        let size = (back.y1 - back.y0) * 0.5;
        let page = self.page.saturating_add(1);
        let text = format!("{page} / {}", self.pages());
        let at = (x, y + size * CAP_HALF);
        pen.text_in(ink, at, size, 1.0, Align::Center, &text);
    }
}

/// Changes the colour of the hand on `paper` to `color`, where `skin`
/// (the same size) says. Its light and shade stay in proportion.
pub fn color_hand(paper: &mut Image, skin: &Image, color: Rgb) {
    let whole = u32::from(u8::MAX);
    let from = [DRAWN_SKIN.b, DRAWN_SKIN.g, DRAWN_SKIN.r].map(u32::from);
    let to = [color.b, color.g, color.r].map(u32::from);
    for (pixel, part) in paper.pixels.iter_mut().zip(&skin.pixels) {
        let [part, ..] = part.to_le_bytes().map(u32::from);
        if part == 0 {
            continue;
        }
        let [blue, green, red, alpha] = pixel.to_le_bytes();
        let mut channels = [blue, green, red];
        let ends = from.into_iter().zip(to);
        for (channel, (from, to)) in channels.iter_mut().zip(ends) {
            // `part` of the way from 1 to `to / from`, times the channel.
            let kept = from.saturating_mul(whole.saturating_sub(part));
            let share = to.saturating_mul(part).saturating_add(kept);
            let new = u32::from(*channel)
                .saturating_mul(share)
                .checked_div(from.saturating_mul(whole))
                .unwrap_or(0);
            // Premultiplied: no channel is above the alpha.
            *channel = u8::try_from(new).unwrap_or(u8::MAX).min(alpha);
        }
        let [blue, green, red] = channels;
        *pixel = u32::from_le_bytes([blue, green, red, alpha]);
    }
}

/// Rings a row in red pen, as people did in their TV guides.
fn draw_ring(pen: &mut Pen<'_, '_>, row: Area) {
    let (x, y) = middle(row);
    let (wide, tall) = ((row.x1 - row.x0) / 2.0, (row.y1 - row.y0) / 2.0);
    let points: Vec<_> = (0..=RING_STEPS)
        .map(|step| {
            let along = f64::from(step) / f64::from(RING_STEPS);
            let angle = (along * RING_TURN - 0.35) * std::f64::consts::TAU;
            // It doesn't quite meet where it started.
            let reach = 0.97 + along * 0.06;
            // Flatter than an ellipse, to clear the text.
            let round = |v: f64| v.signum() * v.abs().powf(0.6);
            let (sin, cos) = angle.sin_cos();
            (x + round(cos) * wide * reach, y + round(sin) * tall * reach)
        })
        .collect();
    let (color, alpha) = (RED, 0.85);
    pen.line_width(&points, 2.6, Paint { color, alpha });
}

#[cfg(test)]
mod tests {
    use super::{DRAWN_SKIN, Guide, Image, Logo, Look, Pane, Spot, color_hand};
    use crate::canvas::Canvas;
    use crate::color::Rgb;

    /// A guide with this many channels.
    fn guide(look: Look, count: usize, on: Option<usize>) -> Guide {
        let channel = |at| (format!("CHANNEL {at}"), Logo::Letter('C'));
        Guide::new(look, (0..count).map(channel).collect(), on)
    }

    #[test]
    fn colors_only_the_skin() {
        let image = |pixels: [u32; 3]| Image {
            width: 3,
            height: 1,
            pixels: pixels.to_vec(),
        };
        let drawn = image([0xFF_D9_A0_78, 0xFF_D9_A0_78, 0x80_80_70_50]);
        let skin = image([0xFF_00_00_00, 0xFF_FF_FF_FF, 0xFF_FF_FF_FF]);
        let mut same = drawn.clone();
        color_hand(&mut same, &skin, DRAWN_SKIN);
        assert_eq!(same.pixels, drawn.pixels);
        let mut white = drawn.clone();
        let (r, g, b) = (0xFF, 0xFF, 0xFF);
        color_hand(&mut white, &skin, Rgb { r, g, b });
        let expected = [0xFF_D9_A0_78, 0xFF_FF_FF_FF, 0x80_80_80_80];
        assert_eq!(white.pixels, expected, "never past the alpha");
    }

    #[test]
    fn opens_at_the_channel_thats_on() {
        for look in [Look::Paper, Look::Glass(Pane::Hologram)] {
            let rows = guide(look, 1, None).sheet().rows;
            let open = guide(look, rows * 2, Some(rows + 1));
            assert_eq!(open.page, 1);
            assert!(open.rows().any(|(at, _)| at == rows + 1));
            let first = open.rows().next().unwrap();
            assert_eq!(first.0, rows);
        }
    }

    #[test]
    fn clicks_find_channels_and_pages() {
        for look in [Look::Paper, Look::Glass(Pane::Hologram)] {
            let mut open = guide(look, 9, None);
            let (at, row) = open.rows().nth(2).unwrap();
            let point = super::middle(row);
            assert_eq!(open.spot_at(point), Some(Spot::Channel(at)));
            assert_eq!(open.spot_at((1.0, 1.0)), None);
            let next = super::middle(open.sheet().pages.1);
            assert_eq!(open.spot_at(next), Some(Spot::Next));
            assert!(open.turn_page(true));
            assert!(!open.turn_page(true), "that's the last");
            assert!(open.turn_page(false));
            assert!(!open.turn_page(false));
            let short = guide(look, 2, None);
            assert_eq!(short.spot_at(next), None, "one page");
        }
    }

    #[test]
    fn rows_stay_on_the_sheet() {
        for look in [Look::Paper, Look::Glass(Pane::Hologram)] {
            let open = guide(look, 30, None);
            let (wide, tall) = open.size();
            let buttons = open.sheet().pages.0;
            for (_, row) in open.rows() {
                assert!(row.x1 < wide && row.y1 < tall);
                assert!(row.y1 <= buttons.y0);
            }
        }
    }

    #[test]
    fn arrow_keys_go_through_the_channels() {
        let mut open = guide(Look::Paper, 9, Some(6));
        open.step(true);
        assert_eq!(open.marked(), Some(Spot::Channel(7)));
        assert_eq!(open.page, 1);
        open.step(true);
        open.step(true);
        assert_eq!(open.marked(), Some(Spot::Channel(8)), "stops there");
        open.step(false);
        open.step(false);
        assert_eq!(open.page, 0);
        let mut open = guide(Look::Paper, 9, None);
        open.step(false);
        assert_eq!(open.marked(), Some(Spot::Channel(0)));
    }

    #[test]
    fn draws_every_channel_on_the_page() {
        for look in [Look::Paper, Look::Glass(Pane::Hologram)] {
            let mut open = guide(look, 9, Some(1));
            open.mark(Some(Spot::Next));
            let mut pixels = vec![0; 540 * 900];
            let mut canvas = Canvas::new(540, 900, &mut pixels).unwrap();
            let labels = open.draw(&mut canvas, 1.0, None);
            for (at, _) in open.rows() {
                let name = format!("CHANNEL {at}");
                assert!(labels.iter().any(|label| label.text == name));
            }
            assert!(labels.iter().any(|label| label.text == "1 / 2"));
        }
    }
}
