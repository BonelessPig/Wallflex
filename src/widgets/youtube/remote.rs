//! The remote of the TVs from the 2000s, in a hand (`assets/guide/remote-*`
//! has both): it has their buttons. It lies at the TV's base, seen from
//! the side, until a click has the hand pull it up, in the same kind of window as the channel guide
//! (`win32/guide.rs`). It stays until something else is clicked.

use super::{Action, Knob, Pen, Turn, YoutubeUi};
use crate::canvas::{Area, Canvas, Paint, mix};
use crate::color::Rgb;
use crate::dye::Dye;
use crate::image::Image;
use crate::widgets::gel::{self, Gel, Tint};
use crate::widgets::{Colors, INK, Label};

/// The candy one.
const JELLY: &[u8] = include_bytes!("../../../assets/guide/remote-jelly.png");
/// The lime one.
const BRAT: &[u8] = include_bytes!("../../../assets/guide/remote-brat.png");
/// Which parts of both are skin, as `guide::SKIN` is for the paper.
pub const SKIN: &[u8] = include_bytes!("../../../assets/guide/remote-skin.png");
/// Its size with the hand, in the channel guide's units.
pub const SIZE: (f64, f64) = (540.0, 960.0);
/// Where it goes: how far its left edge is from the video's right one, and
/// its top below the
/// video's.
pub const PLACE: (f64, f64) = (-500.0, -60.0);
/// How far it slides up as it's taken out.
pub const SLIDE: f64 = 300.0;
/// How solid the light on a button is under the pointer.
const LIGHT: f64 = 0.28;
/// How far in a button that's held down is.
const PRESSED: f64 = 1.0;

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Turns the TV on or off.
    Power,
    /// Has the other TVs mirror it.
    Mirror,
    /// Opens the search box.
    Search,
    /// Shows `YouTube`.
    Browse,
    /// Plays the copied link.
    Paste,
    /// Changes the channel or the volume.
    Turn(Knob, Turn),
    /// Opens the channel guide.
    Guide,
    /// Mutes it, or not.
    Mute,
    /// Goes back to where the video was picked.
    Back,
    /// Stops what's on.
    Stop,
    /// Opens the site's window to sign in.
    SignIn,
    /// Plays what it's set to.
    Play,
    /// Goes to channel 1 to 9, or 10 with a 0.
    Digit(u8),
}

/// The middles of the columns of buttons.
const COLUMNS: [f64; 3] = [178.0, 255.0, 332.0];
/// The middles of the rows under the wheel.
const ROWS: [f64; 5] = [368.0, 420.0, 466.0, 512.0, 558.0];
/// Half the width and height of the round buttons, and of the others.
const HALF: ((f64, f64), (f64, f64)) = ((20.0, 20.0), (31.0, 18.0));
/// The wheel's middle, half the width of its button, and how far out its
/// edge is.
const WHEEL: ((f64, f64), f64, f64) = ((255.0, 248.0), 34.0, 82.0);
/// The round buttons.
const ROUND: [(f64, f64, Key); 5] = [
    (COLUMNS[0], 72.0, Key::Power),
    (COLUMNS[2], 72.0, Key::Mirror),
    (COLUMNS[0], 130.0, Key::Search),
    (COLUMNS[1], 130.0, Key::Browse),
    (COLUMNS[2], 130.0, Key::Paste),
];
/// The ones in rows.
const PAD: [[Key; 3]; 5] = [
    [Key::Mute, Key::Back, Key::Stop],
    [Key::Digit(1), Key::Digit(2), Key::Digit(3)],
    [Key::Digit(4), Key::Digit(5), Key::Digit(6)],
    [Key::Digit(7), Key::Digit(8), Key::Digit(9)],
    [Key::SignIn, Key::Digit(0), Key::Play],
];

/// Where each button is, and how round its corners are.
fn keys() -> impl Iterator<Item = (Key, Area, f64)> {
    let box_at = |(x, y): (f64, f64), (across, down): (f64, f64)| Area {
        x0: x - across,
        y0: y - down,
        x1: x + across,
        y1: y + down,
    };
    let (small, wide) = HALF;
    let round = ROUND
        .into_iter()
        .map(move |(x, y, key)| (key, box_at((x, y), small), small.1));
    let pad = PAD.into_iter().zip(ROWS).flat_map(move |(row, y)| {
        let row = row.into_iter().zip(COLUMNS);
        row.map(move |(key, x)| (key, box_at((x, y), wide), wide.1))
    });
    let ((x, y), cap, edge) = WHEEL;
    // Each side of the wheel, from its button out.
    let (far, half) = (f64::midpoint(cap, edge), (edge - cap) / 2.0);
    let side = |knob, turn, (across, down): (f64, f64)| {
        let middle = (x + across * far, y + down * far);
        let reach = |along: f64| if along.abs() > 0.0 { half } else { cap };
        let area = box_at(middle, (reach(across), reach(down)));
        (Key::Turn(knob, turn), area, half * 0.6)
    };
    let wheel = [
        (Key::Guide, box_at((x, y), (cap, cap)), cap),
        side(Knob::Channel, Turn::Up, (0.0, -1.0)),
        side(Knob::Channel, Turn::Down, (0.0, 1.0)),
        side(Knob::Volume, Turn::Down, (-1.0, 0.0)),
        side(Knob::Volume, Turn::Up, (1.0, 0.0)),
    ];
    round.chain(pad).chain(wheel)
}

/// How far down its buttons and its case start as it lies there, as shares
/// of its height.
const LYING: (f64, f64) = (0.06, 0.3);
/// Its buttons from the side: from and to, as shares of its length, and
/// the colour when it's the candy one.
const BUMPS: [(f64, f64, Tint); 8] = [
    (0.07, 0.12, gel::BERRY),
    (0.15, 0.2, gel::TANGERINE),
    (0.25, 0.46, gel::ICE),
    (0.5, 0.55, gel::BLUE),
    (0.575, 0.625, gel::BERRY),
    (0.645, 0.695, gel::TANGERINE),
    (0.715, 0.765, gel::LEAF),
    (0.785, 0.835, gel::BONDI),
];
/// The lime one's buttons.
const DARK: Tint = Tint {
    light: gel::LIME.light,
    body: gel::NIGHT,
    deep: gel::NIGHT,
};
/// The lamp at its front.
const LAMP: Rgb = Rgb {
    r: 0x8c,
    g: 0x14,
    b: 0x20,
};

/// Draws it lying in `area`, seen from the side, brighter when `hovered`.
pub fn draw_lying(pen: &mut Pen<'_, '_>, area: Area, look: Gel, hovered: bool) {
    let (long, tall) = (area.x1 - area.x0, area.y1 - area.y0);
    let across = |share: f64| area.x0 + long * share;
    let (top, case) = (area.y0 + tall * LYING.0, area.y0 + tall * LYING.1);
    let color = Rgb::BLACK;
    let shadow = (area.x0 + long / 2.0, area.y1);
    let radii = (long * 0.52, tall * 0.16);
    pen.glow(shadow, radii, Paint { color, alpha: 0.6 });
    for (from, to, own) in BUMPS {
        let tint = match look {
            Gel::Brat => DARK,
            _ => own,
        };
        let bump = Area {
            x0: across(from),
            y0: top,
            x1: across(to),
            y1: case + tall * 0.2,
        };
        pen.soft_box(bump, tall * 0.14, |down| Paint {
            color: mix(tint.body, tint.light, down / 0.5),
            alpha: 1.0,
        });
    }
    let lamp = (area.x0 + tall * 0.17, area.y0 + tall * 0.64);
    pen.circle(lamp, tall * 0.16, LAMP, 1.0);
    let mut tint = pen.colors.tint(look, gel::GRAPE);
    if hovered {
        tint.body = mix(INK, tint.body, LIGHT);
        tint.deep = mix(INK, tint.deep, LIGHT);
    }
    let body = Area {
        x0: area.x0 + tall * 0.17,
        y0: case,
        ..area
    };
    gel::plastic(pen, body, tall * 0.26, tint, 1.0);
    let shine = Area {
        x0: body.x0 + tall * 0.3,
        y0: case + tall * 0.08,
        x1: body.x1 - tall * 0.3,
        y1: case + tall * 0.24,
    };
    gel::shine(pen, shine, tall * 0.08, 0.7);
    // Where its halves meet.
    let seam = [0.3, -0.3].map(|end| {
        let x = if end > 0.0 { body.x0 } else { body.x1 };
        (x + tall * end, area.y0 + tall * 0.7)
    });
    let color = tint.deep;
    pen.line_width(&seam, tall * 0.04, Paint { color, alpha: 0.7 });
}

/// Where a TV's remote is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Lying at the TV's base.
    #[default]
    Base,
    /// In the hand.
    Hand,
}

/// What pressing a button comes down to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The same as a click on the TV that's this.
    Click(Action),
    /// Going to this channel, counting from 0.
    Channel(usize),
}

/// The remote, while it's out.
#[derive(Debug)]
pub struct Remote {
    /// Which it is.
    look: Gel,
    /// The colours it has instead.
    colors: Colors,
    /// The button under the pointer.
    marked: Option<Key>,
    /// The one that's held down.
    held: Option<Key>,
}

impl YoutubeUi {
    /// The TV's remote, if it has one.
    pub fn remote(&self) -> Option<Remote> {
        let spec = &self.tv.as_deref()?.spec;
        spec.remote(super::DEFAULT_WIDTH)?;
        Some(Remote {
            look: self.gel(),
            colors: self.colors(),
            marked: None,
            held: None,
        })
    }

    /// The plastic its remote is made of. Only those two have
    /// their own; TVs in the other looks have dials.
    pub(super) fn gel(&self) -> Gel {
        let glass = self.tv.as_deref().and_then(|tv| tv.spec.buttons.glass());
        match glass {
            Some(super::guide::Pane::Gel(gel)) => gel,
            _ => Gel::Jelly,
        }
    }

    /// Notes whether a hand holds the remote.
    pub fn set_remote_out(&mut self, out: bool) {
        self.remote_at = if out { Place::Hand } else { Place::Base };
    }

    /// What `key` on the remote does now, if anything: while the TV is off
    /// it only turns it on.
    pub fn press_key(&self, key: Key) -> Option<Pressed> {
        if key != Key::Power && !self.is_ready() {
            return None;
        }
        let action = match key {
            Key::Power => Action::YoutubePower,
            Key::Mirror if self.offers_mirror() => Action::YoutubeMirror,
            Key::Search => Action::YoutubeSearch,
            Key::Browse => Action::YoutubeBrowse,
            Key::Paste => Action::YoutubePaste,
            Key::Turn(knob, turn) => Action::YoutubeTurn(knob, turn),
            Key::Guide => Action::YoutubeGuide,
            Key::Mute => Action::YoutubeMute,
            Key::Back if self.goes_back() => Action::YoutubeBack,
            Key::Stop if self.is_playing() => Action::YoutubeClose,
            Key::SignIn if self.signs_in() => Action::YoutubeSignIn,
            Key::Play if !self.is_playing() => Action::YoutubePlay,
            Key::Digit(digit) => {
                // The 0 comes after the 9.
                let at = usize::from(digit).checked_sub(1).unwrap_or(9);
                let there = at < self.channels.len();
                return there.then_some(Pressed::Channel(at));
            }
            _ => return None,
        };
        Some(Pressed::Click(action))
    }
}

impl Remote {
    /// Its picture, with the hand.
    pub fn picture(&self) -> &'static [u8] {
        match self.look {
            Gel::Brat => BRAT,
            _ => JELLY,
        }
    }

    /// What recolours that, if anything does.
    pub fn dye(&self) -> Option<Dye> {
        self.colors.remote_dye(self.look)
    }

    /// The button at this point, in units.
    pub fn key_at((x, y): (f64, f64)) -> Option<Key> {
        keys().find_map(|(key, area, _)| {
            let inside = (area.x0..area.x1).contains(&x)
                && (area.y0..area.y1).contains(&y);
            inside.then_some(key)
        })
    }

    /// Marks the button under the pointer. Returns whether that's new.
    pub fn mark(&mut self, key: Option<Key>) -> bool {
        std::mem::replace(&mut self.marked, key) != key
    }

    /// Holds a button down, or lets go of it (`None`). Returns the one that
    /// was held.
    pub fn hold(&mut self, key: Option<Key>) -> Option<Key> {
        std::mem::replace(&mut self.held, key)
    }

    /// Draws it at `scale` pixels to a unit, from its `picture` decoded at
    /// its size.
    pub fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        scale: f64,
        picture: Option<&Image>,
    ) -> Vec<Label> {
        let Some(picture) = picture else {
            return Vec::new();
        };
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
        let (x1, y1) = SIZE;
        let (x0, y0) = (0.0, 0.0);
        pen.image_area(Area { x0, y0, x1, y1 }, picture);
        for (key, area, corner) in keys() {
            if self.held == Some(key) {
                pen.pressed_part((area, corner), (picture, x1), PRESSED);
            } else if self.marked == Some(key) {
                let light = Paint {
                    color: INK,
                    alpha: LIGHT,
                };
                pen.soft_box(area, corner, |_| light);
            }
        }
        pen.labels
    }
}

#[cfg(test)]
mod tests {
    use super::YoutubeUi;
    use super::{Action, Key, Knob, Pressed, Remote, Turn, keys};
    use crate::source::{Channel, Source};

    #[test]
    fn each_button_is_its_own() {
        let all: Vec<_> = keys().collect();
        assert_eq!(all.len(), 25);
        for (key, area, _) in &all {
            let middle = super::super::middle(*area);
            assert_eq!(Remote::key_at(middle), Some(*key));
            let others = all.iter().filter(|(other, ..)| other != key);
            for (other, a, _) in others {
                let apart = a.x0 >= area.x1
                    || area.x0 >= a.x1
                    || a.y0 >= area.y1
                    || area.y0 >= a.y1;
                assert!(apart, "{key:?} and {other:?}");
            }
        }
        assert_eq!(Remote::key_at((300.0, 650.0)), None, "the thumb");
    }

    #[test]
    fn does_what_applies() {
        let mut tv = YoutubeUi::default();
        let channel = |name: &str| Channel {
            name: name.to_owned(),
            source: Source::parse(&format!("youtu.be/{name}")).unwrap(),
        };
        tv.set_channels(vec![channel("abc"), channel("def")]);
        assert_eq!(tv.press_key(Key::Digit(2)), Some(Pressed::Channel(1)));
        assert_eq!(tv.press_key(Key::Digit(3)), None, "no such channel");
        assert_eq!(tv.press_key(Key::Digit(0)), None, "nor a tenth");
        assert_eq!(tv.press_key(Key::Stop), None, "nothing is on");
        assert_eq!(tv.press_key(Key::Mirror), None, "there's one TV");
        let louder = Key::Turn(Knob::Volume, Turn::Up);
        let click = Action::YoutubeTurn(Knob::Volume, Turn::Up);
        assert_eq!(tv.press_key(louder), Some(Pressed::Click(click)));
    }
}
