//! The colours a widget can have instead of its look's own: the plastic of
//! the see-through looks, the wood of those with boards, a drink or a lava
//! lamp's liquid, and a lamp's light.
//!
//! What's drawn from a [`Tint`] just gets another one ([`Colors::tint`],
//! [`Colors::on`]); pictures, and the few things drawn from colours of
//! their own, go through a [`Dye`].

use super::gel::{self, Gel, Tint};
use super::own::shaded;
use super::props::{Books, Lamp, Mug, Phone};
use super::rustic::{self, BEACH, Boards, PIRATE, Trim, WEST};
use super::{ClockLook, INK, Prop, Widget};
use crate::canvas::mix;
use crate::color::{Rgb, rgb};
use crate::dye::{Dye, Ramp};

/// How much of white and of black there is in where plastic is lit and
/// where it's thick.
const PLASTIC_SHADING: (f64, f64) = (0.68, 0.5);
/// How much white there is in a light's warmer and its brightest part, and
/// how much black in the edge of a flame.
const LIGHT_SHADING: (f64, f64, f64) = (0.3, 0.75, 0.15);

/// A wood: what the config calls it, what the settings app does, and its
/// colours.
pub type Wood = (&'static str, &'static str, Tint);

/// A wood of these three colours: lit, on the whole, and in the grain.
const fn wood(
    name: &'static str,
    label: &'static str,
    [light, body, deep]: [Rgb; 3],
) -> Wood {
    (name, label, Tint { light, body, deep })
}

/// The woods there are to choose from, light to dark. Others are a colour:
/// a stain or a paint.
pub const WOODS: [Wood; 10] = [
    wood(
        "whitewashed",
        "Whitewashed",
        [
            rgb(0xFB, 0xF8, 0xF1),
            rgb(0xE9, 0xE3, 0xD7),
            rgb(0xA8, 0x9F, 0x8F),
        ],
    ),
    wood(
        "maple",
        "Maple",
        [
            rgb(0xF2, 0xDC, 0xB2),
            rgb(0xDD, 0xBD, 0x86),
            rgb(0x9A, 0x76, 0x45),
        ],
    ),
    wood(
        "pine",
        "Pine",
        [
            rgb(0xEC, 0xC8, 0x8E),
            rgb(0xD2, 0xA2, 0x60),
            rgb(0x8A, 0x5E, 0x2A),
        ],
    ),
    wood(
        "driftwood",
        "Driftwood",
        [
            rgb(0xC9, 0xC2, 0xB4),
            rgb(0x9C, 0x95, 0x88),
            rgb(0x59, 0x53, 0x49),
        ],
    ),
    wood(
        "oak",
        "Oak",
        [
            rgb(0xCD, 0x9F, 0x62),
            rgb(0xA8, 0x78, 0x40),
            rgb(0x5C, 0x3C, 0x19),
        ],
    ),
    wood(
        "teak",
        "Teak",
        [
            rgb(0xB8, 0x78, 0x3C),
            rgb(0x8C, 0x52, 0x22),
            rgb(0x46, 0x26, 0x0C),
        ],
    ),
    wood(
        "cherry",
        "Cherry",
        [
            rgb(0xBC, 0x68, 0x3E),
            rgb(0x92, 0x40, 0x22),
            rgb(0x48, 0x1A, 0x0C),
        ],
    ),
    wood(
        "walnut",
        "Walnut",
        [
            rgb(0x88, 0x60, 0x40),
            rgb(0x58, 0x3A, 0x24),
            rgb(0x28, 0x18, 0x0E),
        ],
    ),
    wood(
        "mahogany",
        "Mahogany",
        [
            rgb(0x96, 0x42, 0x2E),
            rgb(0x66, 0x22, 0x18),
            rgb(0x2E, 0x0C, 0x08),
        ],
    ),
    wood(
        "ebony",
        "Ebony",
        [
            rgb(0x50, 0x47, 0x40),
            rgb(0x2C, 0x26, 0x22),
            rgb(0x10, 0x0D, 0x0B),
        ],
    ),
];

/// The teak of the vintage TV and players, in [`Ramp`]'s order.
const TEAK: Ramp = [
    rgb(0x35, 0x1C, 0x0E),
    rgb(0x6D, 0x42, 0x23),
    rgb(0x8A, 0x5A, 0x33),
];
/// The walnut clock's case, and the sunburst's rays.
const CLOCKS: [Ramp; 2] = [
    [
        rgb(0x3A, 0x20, 0x10),
        rgb(0x63, 0x3A, 0x1E),
        rgb(0x8A, 0x55, 0x2F),
    ],
    [
        rgb(0x6B, 0x3D, 0x1E),
        rgb(0x6B, 0x3D, 0x1E),
        rgb(0x9C, 0x62, 0x34),
    ],
];
/// The brass beside that wood, which stays.
const CLOCK_BRASS: Ramp = [
    rgb(0x5D, 0x3F, 0x12),
    rgb(0xA8, 0x7B, 0x30),
    rgb(0xE6, 0xC4, 0x74),
];
// What the plastic looks like where a circuit board shows through it.
/// In the candy TV and monitor.
const SEA_BOARD: Ramp = [
    rgb(0x0B, 0x50, 0x5E),
    rgb(0x17, 0x8C, 0x92),
    rgb(0x46, 0xC8, 0xC4),
];
/// In the CD player.
const BLUE_BOARD: Ramp = [
    rgb(0x24, 0x54, 0x7C),
    rgb(0x34, 0x8A, 0xA0),
    rgb(0x98, 0xB8, 0xDC),
];
/// In the candy music player.
const PINK_BOARD: Ramp = [
    rgb(0x5A, 0x30, 0x48),
    rgb(0x88, 0x60, 0x70),
    rgb(0xD0, 0x80, 0xA4),
];
/// In the see-through telephone.
const CLEAR_BOARD: Ramp = [
    rgb(0x3C, 0x74, 0x74),
    rgb(0x50, 0x98, 0x8C),
    rgb(0x9C, 0xBE, 0xBE),
];
/// In what's lime, and its palest shine.
const LIME_BOARD: Ramp = [
    rgb(0x54, 0x84, 0x0C),
    rgb(0x9C, 0xB4, 0x3C),
    rgb(0xDC, 0xE0, 0xB0),
];
/// Every candy colour.
const CANDY: [Tint; 7] = [
    gel::BONDI,
    gel::GRAPE,
    gel::TANGERINE,
    gel::BERRY,
    gel::LEAF,
    gel::BLUE,
    gel::ICE,
];
/// The lights' colours: a flame's edge, a warm bulb and its brightest part.
const WARM: Ramp = [
    rgb(0xFF, 0x9A, 0x2E),
    rgb(0xFF, 0xD9, 0x8A),
    rgb(0xFF, 0xF3, 0xC4),
];

/// A part of a look that can have another colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// Its plastic.
    Plastic,
    /// Its wood, or bamboo.
    Wood,
    /// What's in it.
    Liquid,
    /// Its light, or the lava.
    Light,
}

impl Material {
    /// What the config calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Plastic => "plastic",
            Self::Wood => "wood",
            Self::Liquid => "liquid",
            Self::Light => "light",
        }
    }
}

/// The colours a widget has instead of its look's own, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Colors {
    /// Its plastic.
    plastic: Option<Tint>,
    /// Its wood.
    wood: Option<Tint>,
    /// What's in it.
    pub liquid: Option<Rgb>,
    /// Its light.
    light: Option<Rgb>,
}

/// `tint` from its shade to where it's lit.
pub(super) fn ramp(tint: Tint) -> Ramp {
    [tint.deep, tint.body, tint.light]
}

/// Plastic of this colour.
fn plastic(body: Rgb) -> Tint {
    Tint {
        light: mix(INK, body, PLASTIC_SHADING.0),
        body,
        deep: mix(Rgb::BLACK, body, PLASTIC_SHADING.1),
    }
}

/// Each of `from` as it is, for what isn't to change.
fn kept(from: impl IntoIterator<Item = Tint>) -> Vec<(Ramp, Ramp)> {
    from.into_iter().map(|t| (ramp(t), ramp(t))).collect()
}

/// What stays as it is beside plastic of this `tint`: the other candy
/// colours, but for what's near lime beside that.
fn others(tint: Tint) -> Vec<(Ramp, Ramp)> {
    let near_lime = [gel::LEAF, gel::TANGERINE];
    kept(CANDY.into_iter().filter(|other| {
        let is_near = tint == gel::LIME && near_lime.contains(other);
        *other != tint && *other != gel::ICE && !is_near
    }))
}

impl Colors {
    /// Reads the config's `plastic`, `wood`, `liquid` and `light`.
    ///
    /// # Errors
    ///
    /// Which of them is wrong, ready to show the user.
    pub fn read(
        [plastic_text, wood_text, liquid, light]: [Option<&str>; 4],
    ) -> Result<Self, String> {
        let color = |material: Material, text: Option<&str>| {
            crate::skin::color(material.name(), text.map(str::trim))
        };
        let named = wood_text.and_then(|text| {
            let text = text.trim();
            WOODS.iter().find(|(name, ..)| *name == text)
        });
        let wood = match (named, wood_text) {
            (Some((.., tint)), _) => Some(*tint),
            (None, None) => None,
            (None, Some(text)) => {
                let body = Rgb::from_hex(text.trim()).ok_or_else(|| {
                    let known = WOODS.map(|(name, ..)| name).join(", ");
                    format!("wood: '{text}' isn't #RRGGBB or one of: {known}")
                })?;
                Some(shaded(body))
            }
        };
        Ok(Self {
            plastic: color(Material::Plastic, plastic_text)?.map(plastic),
            wood,
            liquid: color(Material::Liquid, liquid)?,
            light: color(Material::Light, light)?,
        })
    }

    /// Whether it's all as the look has it.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Something to tell them apart by in a file's name: nothing if it's
    /// all as the look has it. The settings app makes the same
    /// (`colorName` in `ui.html`).
    pub fn name(&self) -> String {
        let hex = |c: Rgb| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        let wood = self.wood.map(|tint| {
            let known = WOODS.iter().find(|(.., wood)| *wood == tint);
            known
                .map_or_else(|| hex(tint.body), |(name, ..)| (*name).to_owned())
        });
        [
            ("p", self.plastic.map(|tint| hex(tint.body))),
            ("w", wood),
            ("q", self.liquid.map(hex)),
            ("l", self.light.map(hex)),
        ]
        .into_iter()
        .filter_map(|(letter, text)| Some(format!("_{letter}{}", text?)))
        .collect()
    }

    /// The colour of something `own` in the look `gel`.
    pub(super) fn tint(&self, gel: Gel, own: Tint) -> Tint {
        let chosen = match gel {
            Gel::Jelly | Gel::Brat => self.plastic,
            _ if gel.boards().is_some() => self.wood,
            _ => None,
        };
        chosen.unwrap_or_else(|| gel.tint(own))
    }

    /// `boards` made of its wood: the bamboo too, where that's what's
    /// round them.
    pub(super) fn on(&self, boards: &Boards) -> Boards {
        let mut boards = *boards;
        if let Some(wood) = self.wood {
            boards.wood = wood;
            if boards.trim == Trim::Bamboo {
                boards.metal = wood;
            }
        }
        boards
    }

    /// What recolours a picture of `boards`.
    pub(super) fn boards_dye(&self, from: &Boards, to: &Boards) -> Option<Dye> {
        Dye::new(rustic::ramps(from, &self.on(to)))
    }

    /// What gives plastic of this `tint` its colour; the other candy
    /// colours stay.
    fn plastic_dye(&self, tint: Tint) -> Option<Dye> {
        let to = ramp(self.plastic?);
        let mut ramps = others(tint);
        ramps.push((ramp(tint), to));
        let board = match tint {
            gel::BONDI => Some(SEA_BOARD),
            gel::BLUE => Some(BLUE_BOARD),
            gel::BERRY => Some(PINK_BOARD),
            gel::ICE => Some(CLEAR_BOARD),
            gel::LIME => Some(LIME_BOARD),
            _ => None,
        };
        ramps.extend(board.map(|board| (board, to)));
        Dye::new(ramps)
    }

    /// What gives this `wood` its colour; brass stays.
    fn wood_dye(&self, wood: Ramp) -> Option<Dye> {
        let to = ramp(self.wood?);
        Dye::new(vec![(wood, to), (CLOCK_BRASS, CLOCK_BRASS)])
    }

    /// What recolours the built-in picture `name` of this `part`, as
    /// [`crate::skin::Kind::part`] has it, if anything does.
    pub fn picture_dye(&self, part: &str, name: &str) -> Option<Dye> {
        match (part, name) {
            (_, "pirate") => self.boards_dye(&PIRATE, &PIRATE),
            (_, "west") => self.boards_dye(&WEST, &WEST),
            (_, "beach") => self.boards_dye(&BEACH, &BEACH),
            (_, "vintage" | "turntable" | "cassette" | "eight-track") => {
                self.wood_dye(TEAK)
            }
            (_, "brat") => self.plastic_dye(gel::LIME),
            ("player", "jelly") => self.plastic_dye(gel::BERRY),
            ("player", "cd-player") => self.plastic_dye(gel::BLUE),
            (_, "jelly") => self.plastic_dye(gel::BONDI),
            _ => None,
        }
    }

    /// What recolours a remote's picture.
    pub(super) fn remote_dye(&self, gel: Gel) -> Option<Dye> {
        self.plastic_dye(if gel == Gel::Brat {
            gel::LIME
        } else {
            gel::GRAPE
        })
    }

    /// What recolours the picture of `prop`, if anything does.
    pub fn prop_dye(&self, prop: Prop) -> Option<Dye> {
        if let Some(own) = prop.dress() {
            return own.dye(*self);
        }
        match prop {
            Prop::Lamp(Lamp::Lava, _) => self.filled_dye(gel::GRAPE, gel::BLUE),
            Prop::Lamp(Lamp::Plasma, _)
            | Prop::Mug(Mug::Lime, _)
            | Prop::Phone(Phone::Flip, _) => self.plastic_dye(gel::LIME),
            Prop::Phone(Phone::Clear, _) => self.plastic_dye(gel::ICE),
            Prop::Mug(Mug::Tumbler, _) => {
                self.filled_dye(gel::TANGERINE, gel::BERRY)
            }
            Prop::Mug(Mug::Tankard, _) | Prop::Phone(Phone::Bell, _) => {
                self.boards_dye(&PIRATE, &PIRATE)
            }
            _ => None,
        }
    }

    /// What recolours something of plastic, `case`, with something
    /// coloured in it.
    fn filled_dye(&self, case: Tint, filling: Tint) -> Option<Dye> {
        let case_to = self.plastic.unwrap_or(case);
        let filling_to = self.liquid.map_or(filling, plastic);
        Dye::new(vec![
            (ramp(case), ramp(case_to)),
            (ramp(filling), ramp(filling_to)),
        ])
    }

    /// What recolours the shapes of `widget` that are drawn from colours
    /// of their own, if anything does.
    pub(super) fn shapes_dye(&self, widget: Widget) -> Option<Dye> {
        match widget {
            Widget::Clock(ClockLook::Walnut) => self.wood_dye(CLOCKS[0]),
            Widget::Clock(ClockLook::Sunburst) => self.wood_dye(CLOCKS[1]),
            Widget::Clock(ClockLook::Dock) => self.plastic_dye(gel::ICE),
            Widget::Clock(ClockLook::Gel(Gel::Jelly)) => {
                self.plastic_dye(gel::BONDI)
            }
            Widget::Clock(ClockLook::Gel(Gel::Brat))
            | Widget::Prop(Prop::Books(Books::Stack), _) => {
                self.plastic_dye(gel::LIME)
            }
            Widget::Prop(Prop::Books(Books::Cases), _) => {
                let to = ramp(self.plastic?);
                let cases = CANDY.into_iter().filter(|t| *t != gel::ICE);
                Dye::new(cases.map(|case| (ramp(case), to)).collect())
            }
            Widget::Prop(Prop::Lamp(look, _), _) => self.light_dye(look),
            _ => None,
        }
    }

    /// What recolours the light of a lamp that looks like this.
    fn light_dye(&self, look: Lamp) -> Option<Dye> {
        let light = self.light?;
        let (warm, bright, dark) = LIGHT_SHADING;
        let lit = |share: f64| mix(INK, light, share);
        if let Some((thin, thick)) = look.own_light() {
            // A paler glow in the lava, as the bulb under it makes.
            let thick_to = mix(Rgb::BLACK, light, dark);
            return Dye::new(vec![
                ([thin; 3], [light; 3]),
                ([thick; 3], [thick_to; 3]),
                (WARM, [light, lit(warm * 2.0), lit(bright)]),
            ]);
        }
        let to = [mix(Rgb::BLACK, light, dark), lit(warm), lit(bright)];
        Dye::new(vec![(WARM, to)])
    }
}

/// What of a widget of this `kind`, in the look the config calls `style`,
/// can have another colour. The settings app asks for these.
pub fn materials(kind: &str, style: &str) -> &'static [Material] {
    use Material::{Plastic, Wood};
    if let Some(Ok(prop)) = Prop::named(kind, Some(style)) {
        return prop_materials(prop);
    }
    match (kind, style) {
        ("youtube", "vintage")
        | ("visualizer", "turntable" | "cassette" | "eight-track")
        | ("clock", crate::skin::NONE | "sunburst") => &[Wood],
        ("visualizer", "cd-player") | ("clock", "dock") => &[Plastic],
        // A tin star.
        ("clock", _) if is_star(style) => &[],
        _ => match Gel::named(style) {
            Some(Gel::Jelly | Gel::Brat) => &[Plastic],
            Some(gel) if gel.boards().is_some() => &[Wood],
            _ => &[],
        },
    }
}

/// Whether the clock in this style is the Wild West's star.
fn is_star(style: &str) -> bool {
    let boards = Gel::named(style).and_then(Gel::boards);
    boards.is_some_and(|boards| boards.trim == Trim::Stitches)
}

/// As [`materials`], for one of the things on the desk.
fn prop_materials(prop: Prop) -> &'static [Material] {
    use Material::{Light, Liquid, Plastic, Wood};
    let part = prop.kind();
    if prop.dress().is_some_and(|own| own.picture(part).is_some()) {
        // Its maker's picture; only a mug's drink is drawn over that.
        return if part == "mug" { &[Liquid] } else { &[] };
    }
    match prop {
        Prop::Lamp(Lamp::Lava, _) => &[Plastic, Liquid, Light],
        Prop::Lamp(Lamp::Plasma, _) => &[Plastic, Light],
        Prop::Lamp(..) => &[Light],
        Prop::Mug(Mug::Tumbler | Mug::Lime, _) => &[Plastic, Liquid],
        Prop::Mug(Mug::Tankard, _) => &[Wood, Liquid],
        Prop::Mug(..) => &[Liquid],
        Prop::Books(Books::Cases | Books::Stack)
        | Prop::Phone(Phone::Clear | Phone::Flip, _) => &[Plastic],
        Prop::Phone(Phone::Bell, _) => &[Wood],
        Prop::Books(_) | Prop::Phone(..) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::{Colors, Material, WOODS, materials};
    use crate::widgets::gel::{self, Gel};
    use crate::widgets::props::Lamp;
    use crate::widgets::rustic::{BEACH, WEST};
    use crate::widgets::{ClockLook, Prop, Widget};

    fn read(plastic: &str, wood: &str, liquid: &str, light: &str) -> Colors {
        let given = |text: &'static str| (!text.is_empty()).then_some(text);
        let leak = |text: &str| given(String::from(text).leak());
        Colors::read([leak(plastic), leak(wood), leak(liquid), leak(light)])
            .unwrap()
    }

    #[test]
    fn says_what_it_cannot_read() {
        let error = |all| Colors::read(all).unwrap_err();
        assert!(error([Some("red"), None, None, None]).contains("plastic"));
        let wood = error([None, Some("plywood"), None, None]);
        assert!(wood.contains("plywood") && wood.contains("walnut"));
        assert!(error([None, None, None, Some("#12")]).contains("light"));
    }

    #[test]
    fn names_tell_them_apart() {
        assert_eq!(Colors::default().name(), "");
        assert!(read("", "", "", "").is_default());
        let all = read("#17B4D4", "oak", "#00FF00", "#102030");
        assert_eq!(all.name(), "_p17b4d4_woak_q00ff00_l102030");
        assert_eq!(read("", "#6B3D1E", "", "").name(), "_w6b3d1e");
    }

    #[test]
    fn only_what_a_look_is_made_of_changes() {
        let colors = read("#FF0000", "ebony", "", "");
        let (.., ebony) = WOODS[9];
        assert_eq!(colors.tint(Gel::West, gel::BONDI), ebony);
        let red = colors.tint(Gel::Jelly, gel::BONDI);
        assert_eq!(red, colors.tint(Gel::Brat, gel::BONDI));
        assert_eq!(red.body, crate::color::rgb(255, 0, 0));
        let deco = Gel::Deco.tint(gel::BONDI);
        assert_eq!(colors.tint(Gel::Deco, gel::BONDI), deco);
        assert_eq!(colors.on(&WEST).metal, WEST.metal);
        assert_eq!(colors.on(&BEACH).metal, ebony, "bamboo");
    }

    #[test]
    fn nothing_is_dyed_unless_asked() {
        let none = Colors::default();
        for (prop, ..) in Prop::ALL {
            assert_eq!(none.prop_dye(prop), None);
            assert_eq!(none.shapes_dye(Widget::Prop(prop, 0)), None);
        }
        for name in ["pirate", "vintage", "brat", "jelly", "crt"] {
            assert_eq!(none.picture_dye("tv", name), None);
        }
    }

    #[test]
    fn all_that_is_offered_does_something() {
        let all = read("#FF0000", "ebony", "#00FF00", "#0000FF");
        for (prop, kind, style, _) in Prop::ALL {
            for material in materials(kind, style) {
                let works = match material {
                    Material::Light => {
                        all.shapes_dye(Widget::Prop(prop, 0)).is_some()
                    }
                    Material::Liquid => true,
                    _ => {
                        all.prop_dye(prop).is_some()
                            || all.shapes_dye(Widget::Prop(prop, 0)).is_some()
                    }
                };
                assert!(works, "{kind} {style}: {}", material.name());
            }
        }
        let kinds = [
            ("youtube", "tv", crate::tv::KIND),
            ("visualizer", "player", crate::deck::KIND),
            ("panel", "monitor", crate::crt::KIND),
        ];
        for (kind, part, looks) in kinds {
            for (name, ..) in looks.built_in {
                assert_eq!(
                    !materials(kind, name).is_empty(),
                    all.picture_dye(part, name).is_some(),
                    "{kind} {name}"
                );
            }
        }
    }

    #[test]
    fn brass_stays_beside_new_wood() {
        let blue = read("", "#2040A0", "", "");
        let dye = blue.shapes_dye(Widget::Clock(ClockLook::Walnut)).unwrap();
        let brass = crate::color::rgb(0xE6, 0xC4, 0x74);
        let now = dye.color(brass);
        assert!(now.r.abs_diff(brass.r) < 20 && now.b.abs_diff(brass.b) < 20);
        let wood = dye.color(crate::color::rgb(0x63, 0x3A, 0x1E));
        assert!(wood.b > wood.r, "{wood:?}");
    }

    #[test]
    fn lava_takes_the_light() {
        let green = read("", "", "", "#20E040");
        let lamp = Prop::Lamp(Lamp::Lava, None);
        let dye = green.shapes_dye(Widget::Prop(lamp, 0)).unwrap();
        let blob = dye.color(crate::color::rgb(0xff, 0x2f, 0x7a));
        assert!(blob.g > blob.r && blob.g > blob.b, "{blob:?}");
    }
}
