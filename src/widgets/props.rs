//! Things for the wallpaper's desk and shelf: lamps that switch on and
//! off, a mug to sip from, books that hold notes, and a telephone. Each
//! keeps its own state by where it is.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{Action, Pen};
use crate::canvas::Area;
use crate::color::Rgb;
use crate::image::Image;
use crate::skin::NONE;

mod books;
mod lamp;
mod mug;
mod phone;

pub use books::Look as Books;
pub use lamp::Look as Lamp;
pub use mug::Look as Mug;
pub use phone::Look as Phone;

/// One of the things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    /// A light.
    Lamp(Lamp),
    /// Something to drink from.
    Mug(Mug),
    /// Books, or crystals, each with a note in it.
    Books(Books),
    /// A telephone.
    Phone(Phone),
}

/// How long it rings, in seconds.
const RING: f64 = 1.8;
/// How long each of its two rings takes, with the pause after it.
const RING_EACH: f64 = 0.9;
/// The share of that in which the bell is struck.
const RING_SHARE: f64 = 0.7;
/// How far it rattles each way, and how many times a second.
const RATTLE: (f64, f64) = (2.5, 12.0);
/// How long a light takes to come on or go out, in seconds.
const FADE: f64 = 0.25;
/// How long filling an empty mug takes, in seconds.
const FILL: f64 = 0.8;
/// Differences too small to see.
const SETTLED: f64 = 0.001;

/// A drawn picture and where it goes in its widget, in units.
#[derive(Clone, Copy)]
pub struct Art {
    /// The PNG file.
    pub png: &'static [u8],
    /// Where it goes.
    pub area: Area,
}

/// An area.
const fn area(x0: f64, y0: f64, x1: f64, y1: f64) -> Area {
    Area { x0, y0, x1, y1 }
}

/// A colour.
const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

impl Prop {
    /// Each of them, with the config's kind and style for it.
    pub const ALL: [(Self, &'static str, &'static str); 34] = [
        (Self::Lamp(Lamp::Banker), "lamp", NONE),
        (Self::Lamp(Lamp::Ring), "lamp", "ring"),
        (Self::Lamp(Lamp::Tube), "lamp", "tube"),
        (Self::Lamp(Lamp::Terrarium), "lamp", "terrarium"),
        (Self::Lamp(Lamp::Lava), "lamp", "jelly"),
        (Self::Lamp(Lamp::Plasma), "lamp", "brat"),
        (Self::Lamp(Lamp::Fan), "lamp", "deco"),
        (Self::Lamp(Lamp::Lantern), "lamp", "pirate"),
        (Self::Lamp(Lamp::Oil), "lamp", "west"),
        (Self::Lamp(Lamp::Pineapple), "lamp", "beach"),
        (Self::Mug(Mug::Mug), "mug", NONE),
        (Self::Mug(Mug::Cup), "mug", "hologram"),
        (Self::Mug(Mug::Tumbler), "mug", "jelly"),
        (Self::Mug(Mug::Lime), "mug", "brat"),
        (Self::Mug(Mug::Coupe), "mug", "deco"),
        (Self::Mug(Mug::Tankard), "mug", "pirate"),
        (Self::Mug(Mug::Tin), "mug", "west"),
        (Self::Mug(Mug::Coconut), "mug", "beach"),
        (Self::Books(Books::Row), "books", NONE),
        (Self::Books(Books::Pile), "books", "pile"),
        (Self::Books(Books::Crystals), "books", "crystals"),
        (Self::Books(Books::Cases), "books", "jelly"),
        (Self::Books(Books::Stack), "books", "brat"),
        (Self::Books(Books::Deco), "books", "deco"),
        (Self::Books(Books::Bottles), "books", "pirate"),
        (Self::Books(Books::Ledgers), "books", "west"),
        (Self::Books(Books::Boards), "books", "beach"),
        (Self::Phone(Phone::Rotary), "phone", NONE),
        (Self::Phone(Phone::Clear), "phone", "jelly"),
        (Self::Phone(Phone::Flip), "phone", "brat"),
        (Self::Phone(Phone::Ivory), "phone", "deco"),
        (Self::Phone(Phone::Bell), "phone", "pirate"),
        (Self::Phone(Phone::Candlestick), "phone", "west"),
        (Self::Phone(Phone::Shell), "phone", "beach"),
    ];

    /// The one the config calls this; `None` if it isn't one of these
    /// kinds.
    pub fn named(
        kind: &str,
        style: Option<&str>,
    ) -> Option<Result<Self, String>> {
        let style = style.unwrap_or(NONE);
        let of_kind = || Self::ALL.iter().filter(|(_, k, _)| *k == kind);
        of_kind().next()?;
        let found = of_kind().find(|(_, _, s)| *s == style);
        Some(found.map(|(prop, ..)| *prop).ok_or_else(|| {
            let names: Vec<_> = of_kind().map(|(_, _, s)| *s).collect();
            format!("style isn't one of: {}", names.join(", "))
        }))
    }

    /// What the config calls its kind.
    pub fn kind(self) -> &'static str {
        let found = Self::ALL.iter().find(|(prop, ..)| *prop == self);
        found.map_or("", |(_, kind, _)| kind)
    }

    /// Its picture, unless it's drawn from shapes.
    pub fn art(self) -> Option<Art> {
        match self {
            Self::Lamp(look) => Some(lamp::art(look)),
            Self::Mug(look) => Some(mug::art(look)),
            Self::Books(_) => None,
            Self::Phone(look) => Some(phone::art(look)),
        }
    }

    /// Its widget's size in design units.
    pub fn size(self) -> (f64, f64) {
        match self {
            Self::Lamp(look) => lamp::size(look),
            Self::Mug(_) => mug::SIZE,
            Self::Books(look) => books::size(look),
            Self::Phone(look) => phone::size(look),
        }
    }

    /// How many notes it holds.
    pub fn notes(self) -> u8 {
        match self {
            Self::Books(look) => books::count(look),
            _ => 0,
        }
    }
}

/// What's kept of them for next time: where each one is that isn't as it
/// comes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The lights that are off.
    pub off: BTreeSet<String>,
    /// How many sips have been taken from each mug.
    pub sips: BTreeMap<String, u8>,
}

/// One on the desktop.
#[derive(Clone, Debug, Default)]
struct Item {
    /// Where it is.
    place: String,
    /// How much of its light is on, from 0 to 1.
    light: f64,
    /// How full it is, from 0 to 1.
    level: f64,
    /// Seconds into the sip that's being taken.
    sip: Option<f64>,
    /// Seconds into its ringing.
    ring: Option<f64>,
    /// The first line of each note; `None` where there's no note.
    notes: Vec<Option<String>>,
}

impl Item {
    /// One as it comes: lit and full.
    fn new() -> Self {
        Self {
            light: 1.0,
            level: 1.0,
            ..Self::default()
        }
    }
}

/// All of them.
#[derive(Default)]
pub struct Props {
    /// The ones on the desktop, by number.
    list: Vec<Item>,
    /// How they are, on the desktop or not.
    kept: Kept,
    /// The pictures of those in use, at each width they're shown.
    art: Vec<(Prop, Vec<Image>)>,
}

/// `value` moved towards `target` by at most `step`.
fn towards(value: f64, target: f64, step: f64) -> f64 {
    value + (target - value).clamp(-step, step)
}

/// `t` from 0 to 1, starting and stopping gently.
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Props {
    /// Takes how they were left.
    pub fn set_kept(&mut self, kept: Kept) {
        self.kept = kept;
    }

    /// How they are, for next time.
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// Takes the pictures.
    pub fn set_art(&mut self, art: Vec<(Prop, Vec<Image>)>) {
        self.art = art;
    }

    /// Takes where the ones on the desktop are, in their order.
    pub fn set_places(&mut self, places: Vec<String>) {
        self.list = places
            .into_iter()
            .map(|place| Item {
                light: self.light_wanted(&place),
                level: self.level_wanted(&place),
                place,
                ..Item::default()
            })
            .collect();
    }

    /// Where number `at` is.
    pub fn place(&self, at: u8) -> Option<&str> {
        self.list.get(usize::from(at)).map(|item| &*item.place)
    }

    /// Takes the first lines of number `at`'s notes.
    pub fn set_notes(&mut self, at: u8, notes: Vec<Option<String>>) {
        if let Some(item) = self.list.get_mut(usize::from(at)) {
            item.notes = notes;
        }
    }

    /// How much light the one at `place` should give.
    fn light_wanted(&self, place: &str) -> f64 {
        if self.kept.off.contains(place) {
            0.0
        } else {
            1.0
        }
    }

    /// How full the one at `place` should be.
    fn level_wanted(&self, place: &str) -> f64 {
        let sips = self.kept.sips.get(place).copied().unwrap_or(0);
        1.0 - f64::from(sips.min(mug::SIPS)) / f64::from(mug::SIPS)
    }

    /// Does what a click on `prop`, number `at`, does. Returns whether
    /// there's something to keep.
    pub fn click(&mut self, prop: Prop, at: u8) -> bool {
        let Some(item) = self.list.get_mut(usize::from(at)) else {
            return false;
        };
        match prop {
            Prop::Lamp(_) => {
                if !self.kept.off.remove(&item.place) {
                    self.kept.off.insert(item.place.clone());
                }
                true
            }
            // One sip at a time.
            Prop::Mug(_) if item.sip.is_some() => false,
            Prop::Mug(_) => {
                let sips = self.kept.sips.get(&item.place).copied();
                let sips = sips.unwrap_or(0);
                if sips >= mug::SIPS {
                    self.kept.sips.remove(&item.place);
                } else {
                    let more = sips.saturating_add(1);
                    self.kept.sips.insert(item.place.clone(), more);
                    item.sip = Some(0.0);
                }
                true
            }
            Prop::Phone(_) => {
                // Another click quiets it.
                item.ring = item.ring.is_none().then_some(0.0);
                false
            }
            Prop::Books(_) => false,
        }
    }

    /// Whether number `at` is moving.
    fn moves(&self, at: usize) -> bool {
        self.list.get(at).is_some_and(|item| {
            let light = self.light_wanted(&item.place) - item.light;
            let level = self.level_wanted(&item.place) - item.level;
            item.sip.is_some()
                || item.ring.is_some()
                || light.abs() > SETTLED
                || level.abs() > SETTLED
        })
    }

    /// Whether any is moving.
    pub fn is_moving(&self) -> bool {
        (0..self.list.len()).any(|at| self.moves(at))
    }

    /// Whether number `at` is moving, so it needs drawing again.
    pub fn is_moving_at(&self, at: u8) -> bool {
        self.moves(at.into())
    }

    /// Moves them along by `elapsed`; without `glides` they're done at
    /// once.
    pub fn advance(&mut self, elapsed: Duration, glides: bool) {
        let seconds = if glides {
            elapsed.as_secs_f64()
        } else {
            f64::MAX
        };
        let mut list = std::mem::take(&mut self.list);
        for item in &mut list {
            let light = self.light_wanted(&item.place);
            item.light = towards(item.light, light, seconds / FADE);
            let on = |time: Option<f64>, whole: f64| {
                time.map(|t| t + seconds).filter(|t| *t < whole)
            };
            item.sip = on(item.sip, mug::SIP);
            item.ring = on(item.ring, RING);
            // It only gets emptier while it's tipped.
            if item.sip.is_none_or(mug::is_tipped) {
                let level = self.level_wanted(&item.place);
                item.level = towards(item.level, level, seconds / FILL);
            }
        }
        self.list = list;
    }

    /// Draws `prop`, number `at`. The mouse may be over one of its
    /// `pointed` parts.
    pub(super) fn draw(
        &self,
        pen: &mut Pen<'_, '_>,
        prop: Prop,
        at: u8,
        pointed: Option<u8>,
    ) {
        let as_new = Item::new();
        // One that isn't on the desktop is in a preview.
        let item = self.list.get(usize::from(at)).unwrap_or(&as_new);
        let hit = |part| Action::Prop(prop, at, part);
        match prop {
            Prop::Lamp(look) => {
                lamp::draw_glow(pen, look, item.light);
                self.draw_art(pen, prop, 0.0);
                lamp::draw_light(pen, look, item.light);
                pen.hit(lamp::body(look), hit(0));
            }
            Prop::Mug(look) => {
                let image = self.image(pen, prop);
                mug::draw(pen, look, image, (item.level, item.sip));
                pen.hit(mug::BODY, hit(0));
            }
            Prop::Books(look) => {
                books::draw(pen, look, &item.notes, pointed, hit);
            }
            Prop::Phone(look) => {
                self.draw_art(pen, prop, item.ring.map_or(0.0, rattle));
                pen.hit(phone::art(look).area, hit(0));
            }
        }
    }

    /// `prop`'s picture that's nearest the size it's shown at.
    fn image(&self, pen: &Pen<'_, '_>, prop: Prop) -> Option<&Image> {
        let area = prop.art()?.area;
        let width = (area.x1 - area.x0) * pen.scale;
        let (_, images) = self.art.iter().find(|(of, _)| *of == prop)?;
        let gap = |image: &Image| {
            let wide = u32::try_from(image.width).unwrap_or(u32::MAX);
            (f64::from(wide) - width).abs()
        };
        images.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    /// Draws `prop`'s picture, `right` of where it goes.
    fn draw_art(&self, pen: &mut Pen<'_, '_>, prop: Prop, right: f64) {
        if let (Some(image), Some(art)) = (self.image(pen, prop), prop.art()) {
            let mut area = art.area;
            area.x0 += right;
            area.x1 += right;
            pen.image_area(area, image);
        }
    }
}

/// How far to the side the telephone is, this many seconds into ringing.
fn rattle(seconds: f64) -> f64 {
    let (far, often) = RATTLE;
    let share = (seconds / RING_EACH).fract();
    if share < RING_SHARE {
        (seconds * often * std::f64::consts::TAU).sin() * far
    } else {
        0.0
    }
}

/// How many corners an ellipse is drawn with.
const CORNERS: u32 = 40;

/// The corners of an ellipse with these radii.
pub(super) fn ellipse(
    (x, y): (f64, f64),
    (across, down): (f64, f64),
) -> Vec<(f64, f64)> {
    (0..CORNERS)
        .map(|corner| {
            let turn = f64::from(corner) / f64::from(CORNERS);
            let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
            (x + cos * across, y + sin * down)
        })
        .collect()
}

/// `points` turned clockwise about `pivot` by `angle` radians.
fn turned(
    points: &[(f64, f64)],
    (px, py): (f64, f64),
    angle: f64,
) -> Vec<(f64, f64)> {
    let (sin, cos) = angle.sin_cos();
    let turn = |&(x, y): &(f64, f64)| {
        let (dx, dy) = (x - px, y - py);
        (px + dx * cos - dy * sin, py + dx * sin + dy * cos)
    };
    points.iter().map(turn).collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Books, Kept, Lamp, Mug, Phone, Prop, Props, mug};
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::skin::NONE;
    use crate::widgets::{Action, Dashboard, Widget};

    const LAMP: Prop = Prop::Lamp(Lamp::Banker);
    const MUG: Prop = Prop::Mug(Mug::Mug);
    const PHONE: Prop = Prop::Phone(Phone::Rotary);

    fn placed(places: &[&str]) -> Props {
        let mut props = Props::default();
        props.set_places(places.iter().map(|&p| p.to_owned()).collect());
        props
    }

    #[test]
    fn the_config_names_each() {
        for (prop, kind, style) in Prop::ALL {
            assert_eq!(Prop::named(kind, Some(style)), Some(Ok(prop)));
            assert_eq!(prop.kind(), kind);
        }
        assert_eq!(Prop::named("lamp", None), Some(Ok(LAMP)));
        let wrong = Prop::named("lamp", Some("lava")).unwrap().unwrap_err();
        assert!(wrong.contains("terrarium"), "{wrong}");
        assert_eq!(Prop::named("cpu", Some(NONE)), None);
    }

    #[test]
    fn each_light_has_its_own_switch() {
        let mut props = placed(&["A lamp", "B lamp"]);
        assert!(!props.is_moving());
        assert!(props.click(LAMP, 1));
        assert!(props.is_moving_at(1) && !props.is_moving_at(0));
        props.advance(Duration::from_secs(1), true);
        assert!(!props.is_moving());
        let off = props.list.iter().map(|item| item.light < 0.5);
        assert_eq!(off.collect::<Vec<_>>(), [false, true]);
        // It's still off after a restart.
        let kept = serde_json::to_vec(props.kept()).unwrap();
        let mut next = Props::default();
        next.set_kept(serde_json::from_slice(&kept).unwrap());
        next.set_places(vec!["B lamp".to_owned()]);
        assert!(next.list[0].light < 0.5 && !next.is_moving());
        next.click(LAMP, 0);
        assert_eq!(next.kept(), &Kept::default());
        assert!(!next.click(LAMP, 9), "none there");
    }

    #[test]
    fn a_mug_empties_sip_by_sip_and_is_filled_again() {
        let mut props = placed(&["A mug"]);
        for sip in 1..=mug::SIPS {
            assert!(props.click(MUG, 0));
            assert!(!props.click(MUG, 0), "still drinking");
            props.advance(Duration::from_millis(100), true);
            assert!((props.list[0].level - props.level_wanted("")).abs() < 1.0);
            for _ in 0..60 {
                props.advance(Duration::from_millis(50), true);
            }
            assert!(!props.is_moving());
            let left = f64::from(mug::SIPS - sip) / f64::from(mug::SIPS);
            assert!((props.list[0].level - left).abs() < 0.01);
        }
        props.click(MUG, 0);
        assert!(props.list[0].sip.is_none(), "filled, not drunk");
        props.advance(Duration::ZERO, false);
        assert!(props.list[0].level > 0.99 && !props.is_moving());
        assert_eq!(props.kept(), &Kept::default());
    }

    #[test]
    fn a_telephone_rings_for_a_while() {
        let mut props = placed(&["A phone"]);
        assert!(!props.click(PHONE, 0), "nothing to keep");
        assert!(props.is_moving());
        props.advance(Duration::from_secs(5), true);
        assert!(!props.is_moving());
        props.click(PHONE, 0);
        props.click(PHONE, 0);
        assert!(!props.is_moving(), "quieted");
    }

    #[test]
    fn each_draws_inside_its_widget_and_can_be_clicked() {
        for (prop, ..) in Prop::ALL {
            let mut dashboard = Dashboard {
                props: placed(&["A"]),
                ..Dashboard::default()
            };
            let title = Some("Buy milk".to_owned());
            dashboard.props.set_notes(0, vec![title, None]);
            let widget = Widget::Prop(prop, 0);
            let (width, height) = dashboard.size(widget);
            assert!(width <= 320.0 && height <= 320.0);
            let action = Action::Prop(prop, 0, 0);
            dashboard.set_hover(Some(action.clone()));
            let mut pixels = vec![0; 320 * 320];
            let mut canvas = Canvas::new(320, 320, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            let drawing = dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
            assert!(drawing.hits.iter().any(|hit| hit.action == action));
            for hit in &drawing.hits {
                let a = hit.area;
                assert!(a.x0 >= 0.0 && a.x1 <= width, "{prop:?}: {a:?}");
                assert!(a.y0 >= 0.0 && a.y1 <= height, "{prop:?}: {a:?}");
            }
            let parts = drawing.hits.len();
            let books = matches!(prop, Prop::Books(_));
            let notes = usize::from(prop.notes());
            assert_eq!(parts, if books { notes } else { 1 });
            let says = drawing.labels.iter().any(|l| l.text == "Buy milk");
            assert_eq!(says, books);
        }
        assert_eq!(Prop::Books(Books::Row).notes(), 5);
    }
}
