//! The lights: a banker's lamp, a ring of light, light held in a glass
//! tube, a plant under a dome that's lit from below, a lava lamp, a
//! plasma ball, a fan of glass, two with a flame and a pineapple. Their
//! pictures show them off; the light is drawn over that.

use super::{Area, Art, Pen, Picture, Rgb, area, ellipse, rgb};
use crate::canvas::{Paint, mix};

/// How one looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Brass and green glass.
    Banker,
    /// A ring on a stand.
    Ring,
    /// A glowing core in a tube.
    Tube,
    /// A plant under a dome.
    Terrarium,
    /// Blobs in a bottle.
    Lava,
    /// Sparks in a ball.
    Plasma,
    /// An Art Deco fan of frosted glass.
    Fan,
    /// A ship's lantern.
    Lantern,
    /// An oil lamp.
    Oil,
    /// A pineapple.
    Pineapple,
}

impl Look {
    /// Its light's colour and that of the lava, if it isn't a bulb's or a
    /// flame's.
    pub fn own_light(self) -> Option<(Rgb, Rgb)> {
        match self {
            Self::Ring => Some((CYAN, CYAN)),
            Self::Tube => Some((VIOLET, VIOLET)),
            Self::Terrarium => Some((GREEN, GREEN)),
            Self::Lava | Self::Plasma => Some(PINK),
            Self::Banker
            | Self::Fan
            | Self::Lantern
            | Self::Oil
            | Self::Pineapple => None,
        }
    }
}

/// What one is made of. Places are in units, from the middle of its foot,
/// down being positive.
struct Spec {
    /// The picture, and where it goes.
    png: &'static [u8],
    /// Where that is.
    picture: Area,
    /// The whole widget, with room for the light.
    room: Area,
    /// The light it throws: middle, radii, colour and strength.
    glow: ((f64, f64), (f64, f64), Rgb, f64),
    /// What a click works.
    body: Area,
}

/// The warm light of a bulb.
const WARM: Rgb = rgb(0xff, 0xd9, 0x8a);
/// The lit underside of the shade.
const BULB: Rgb = rgb(0xff, 0xf3, 0xc4);
/// That underside: its middle and radii.
const SHADE: ((f64, f64), (f64, f64)) = ((0.0, -158.0), (97.0, 8.0));
/// The light on the desk: its middle, radii and strength.
const POOL: ((f64, f64), (f64, f64), f64) = ((0.0, 2.0), (146.0, 12.0), 0.4);
/// The ring's light.
const CYAN: Rgb = rgb(0x5f, 0xf4, 0xff);
/// The tube's light.
const VIOLET: Rgb = rgb(0xc7, 0x7d, 0xff);
/// The terrarium's light.
const GREEN: Rgb = rgb(0x6d, 0xff, 0xb0);
/// The brightest part of a light.
const WHITE: Rgb = rgb(0xff, 0xff, 0xff);
/// The ring: its middle and radius.
const RING: ((f64, f64), f64) = ((0.0, -138.0), 78.0);
/// The ring's layers: how wide, which colour and how strong.
const RING_LAYERS: [(f64, Rgb, f64); 4] = [
    (22.0, CYAN, 0.16),
    (13.0, CYAN, 0.3),
    (6.0, CYAN, 1.0),
    (2.4, WHITE, 0.85),
];
/// The core in the tube: its middle, and the radii of its haze and of the
/// bright part.
const CORE: ((f64, f64), (f64, f64), (f64, f64)) =
    ((0.0, -68.0), (27.0, 50.0), (6.0, 28.0));
/// The light in the dome: middle, radii and strength.
const DOME: ((f64, f64), (f64, f64), f64) = ((0.0, -40.0), (50.0, 46.0), 0.45);
/// The lit strip in the dome's foot: its ends and width.
const STRIP: ([(f64, f64); 2], f64) = ([(-46.0, -8.0), (46.0, -8.0)], 3.0);
/// The lava's light, and the colour of the blobs where they're thick.
const PINK: (Rgb, Rgb) = (rgb(0xff, 0x6a, 0xb4), rgb(0xff, 0x2f, 0x7a));
/// The light in the bottle: its middle and radii.
const BOTTLE: ((f64, f64), (f64, f64)) = ((0.0, -112.0), (34.0, 84.0));
/// How far the lava rises and sinks: a blob's top at its highest and its
/// middle at its lowest, where it's in the pool.
const RISE: (f64, f64) = (-202.0, -80.0);
/// Half the bottle's width inside, from the top down.
const WALLS: [(f64, f64); 5] = [
    (-206.0, 20.0),
    (-161.0, 29.0),
    (-122.0, 35.0),
    (-89.0, 36.0),
    (-62.0, 34.0),
];
/// What a blob's way up and down does, besides rising: how far it strays
/// to the side, and how much taller and thinner it gets, each a share.
const WOBBLE: (f64, f64) = (0.45, 0.16);
/// How long each blob takes to rise and sink again, in seconds; the pool
/// doesn't. None is a multiple of another, so it never looks the same.
const LAPS: [Option<f64>; 7] = [
    None,
    Some(47.0),
    Some(37.0),
    Some(31.0),
    Some(41.0),
    Some(29.0),
    Some(23.0),
];
/// How long the pool takes to swell and sink, in seconds.
const POOL_LAP: f64 = 19.0;
/// The part of the bottle that the lava moves in.
const FLOWS: Area = area(-40.0, -208.0, 40.0, -56.0);
/// The blobs when it's just been lit: their middles and radii.
const BLOBS: [((f64, f64), (f64, f64)); 7] = [
    ((0.0, -72.0), (30.0, 9.0)),
    ((-6.0, -84.0), (13.0, 11.0)),
    ((10.0, -114.0), (12.0, 16.0)),
    ((-13.0, -138.0), (9.0, 10.0)),
    ((6.0, -164.0), (10.0, 13.0)),
    ((-8.0, -186.0), (6.0, 6.0)),
    ((13.0, -142.0), (4.0, 4.5)),
];
/// The ball: its middle, the radius sparks start at, and where they end.
const BALL: ((f64, f64), f64, f64) = ((0.0, -146.0), 12.0, 74.0);
/// The sparks: which way each goes, as a share of a turn, and how far it
/// strays to either side on its way, in units.
const SPARKS: [(f64, [f64; 4]); 9] = [
    (0.02, [5.0, -4.0, 6.0, 0.0]),
    (0.11, [-4.0, 5.0, -3.0, 0.0]),
    (0.23, [4.0, -6.0, 3.0, 0.0]),
    (0.34, [-5.0, 3.0, 6.0, 0.0]),
    (0.44, [3.0, 6.0, -4.0, 0.0]),
    (0.57, [-3.0, -6.0, 4.0, 0.0]),
    (0.69, [6.0, 2.0, -5.0, 0.0]),
    (0.79, [-6.0, 4.0, -2.0, 0.0]),
    (0.91, [4.0, -5.0, 5.0, 0.0]),
];
/// A spark's lines, the glow first: width, how white, and opacity.
const SPARK_LINES: [(f64, f64, f64); 3] =
    [(7.0, 0.0, 0.16), (3.2, 0.2, 0.5), (1.2, 0.85, 1.0)];

/// The fan's glass: the point it spreads from, where a petal starts, how
/// far its round end's middle is, how wide it is as a share of a turn, and
/// how many there are.
const FAN: ((f64, f64), f64, f64, f64, u32) =
    ((0.0, -96.0), 24.0, 98.0, 24.0 / 360.0, 7);
/// How much of a petal is glass, the rest being brass.
const PANE: f64 = 0.9;
/// A petal's light, the whole of it first and then its heart: how much of
/// it, colour and opacity.
const PETAL: [(f64, Rgb, f64); 3] =
    [(1.0, WARM, 0.8), (0.74, BULB, 0.5), (0.4, WHITE, 0.35)];
/// Points along a petal's round end.
const PETAL_STEPS: u32 = 8;

/// The flame in the lantern and in the oil lamp: its foot, its height, and
/// the radii of the light round it.
const FLAMES: [Flame; 2] = [
    ((0.0, -52.0), 30.0, (44.0, 58.0)),
    ((0.0, -103.0), 36.0, (30.0, 46.0)),
];
/// A flame, as [`FLAMES`] says.
type Flame = ((f64, f64), f64, (f64, f64));
/// A flame's outline on its right, from its foot to its tip: how far
/// across and up, as shares of its height.
const FLAME: [(f64, f64); 6] = [
    (0.1, 0.0),
    (0.2, 0.14),
    (0.23, 0.3),
    (0.16, 0.52),
    (0.06, 0.78),
    (0.0, 1.0),
];
/// The layers of a flame from the outside in: how much of it, and colour.
const FLAME_LAYERS: [(f64, Rgb); 3] =
    [(1.0, rgb(0xff, 0x9a, 0x2e)), (0.74, WARM), (0.44, WHITE)];
/// The pineapple's body: its middle and radii.
const PINE: ((f64, f64), (f64, f64)) = ((0.0, -82.0), (54.0, 64.0));

/// What `look` is made of.
const fn spec(look: Look) -> Spec {
    match look {
        Look::Banker => Spec {
            png: include_bytes!("../../../assets/props/lamp.png"),
            picture: area(-122.0, -238.0, 122.0, 14.0),
            room: area(-150.0, -270.0, 150.0, 16.0),
            glow: ((0.0, -135.0), (150.0, 135.0), WARM, 0.5),
            body: area(-118.0, -232.0, 118.0, 4.0),
        },
        Look::Ring => Spec {
            png: include_bytes!("../../../assets/props/ring-lamp.png"),
            picture: area(-92.0, -230.0, 92.0, 14.0),
            room: area(-140.0, -270.0, 140.0, 16.0),
            glow: ((0.0, -138.0), (140.0, 132.0), CYAN, 0.3),
            body: area(-88.0, -226.0, 88.0, 4.0),
        },
        Look::Tube => Spec {
            png: include_bytes!("../../../assets/props/core.png"),
            picture: area(-60.0, -138.0, 60.0, 14.0),
            room: area(-90.0, -160.0, 90.0, 16.0),
            glow: ((0.0, -72.0), (90.0, 88.0), VIOLET, 0.4),
            body: area(-34.0, -134.0, 34.0, 4.0),
        },
        Look::Terrarium => Spec {
            png: include_bytes!("../../../assets/props/terrarium.png"),
            picture: area(-66.0, -150.0, 66.0, 14.0),
            room: area(-90.0, -160.0, 90.0, 16.0),
            glow: ((0.0, -60.0), (90.0, 76.0), GREEN, 0.25),
            body: area(-60.0, -146.0, 60.0, 4.0),
        },
        Look::Lava => Spec {
            png: include_bytes!("../../../assets/props/lava.png"),
            picture: area(-70.0, -238.0, 70.0, 14.0),
            room: area(-100.0, -260.0, 100.0, 16.0),
            glow: ((0.0, -125.0), (100.0, 130.0), PINK.0, 0.5),
            body: area(-46.0, -232.0, 46.0, 4.0),
        },
        Look::Plasma => Spec {
            png: include_bytes!("../../../assets/props/plasma.png"),
            picture: area(-84.0, -230.0, 84.0, 14.0),
            room: area(-130.0, -270.0, 130.0, 16.0),
            glow: ((0.0, -146.0), (130.0, 122.0), PINK.0, 0.4),
            body: area(-80.0, -226.0, 80.0, 4.0),
        },
        Look::Fan => Spec {
            png: include_bytes!("../../../assets/props/deco-lamp.png"),
            picture: area(-122.0, -238.0, 122.0, 14.0),
            room: area(-150.0, -270.0, 150.0, 16.0),
            glow: ((0.0, -135.0), (150.0, 135.0), WARM, 0.45),
            body: area(-118.0, -216.0, 118.0, 4.0),
        },
        Look::Lantern => Spec {
            png: include_bytes!("../../../assets/props/lantern.png"),
            picture: area(-122.0, -238.0, 122.0, 14.0),
            room: area(-125.0, -265.0, 125.0, 16.0),
            glow: ((0.0, -90.0), (125.0, 125.0), WARM, 0.5),
            body: area(-54.0, -226.0, 54.0, 4.0),
        },
        Look::Oil => Spec {
            png: include_bytes!("../../../assets/props/oil-lamp.png"),
            picture: area(-122.0, -238.0, 122.0, 14.0),
            room: area(-125.0, -265.0, 125.0, 16.0),
            glow: ((0.0, -120.0), (125.0, 125.0), WARM, 0.5),
            body: area(-50.0, -228.0, 50.0, 4.0),
        },
        Look::Pineapple => Spec {
            png: include_bytes!("../../../assets/props/pineapple.png"),
            picture: area(-122.0, -238.0, 122.0, 14.0),
            room: area(-125.0, -265.0, 125.0, 16.0),
            glow: ((0.0, -90.0), (125.0, 125.0), WARM, 0.5),
            body: area(-58.0, -234.0, 58.0, 4.0),
        },
    }
}

/// `inner` as seen from the top left of `room`.
fn inside(room: Area, inner: Area) -> Area {
    area(
        inner.x0 - room.x0,
        inner.y0 - room.y0,
        inner.x1 - room.x0,
        inner.y1 - room.y0,
    )
}

/// The widget's size.
pub fn size(look: Look) -> (f64, f64) {
    let room = spec(look).room;
    (room.x1 - room.x0, room.y1 - room.y0)
}

/// Its picture.
pub fn art(look: Look) -> Art {
    let Spec {
        png, picture, room, ..
    } = spec(look);
    Art {
        png: Picture::BuiltIn(png),
        area: inside(room, picture),
    }
}

/// What a click works.
pub fn body(look: Look) -> Area {
    let spec = spec(look);
    inside(spec.room, spec.body)
}

/// What moves by itself while it's lit: the bottle of a lava lamp.
pub fn flowing_area(look: Look) -> Option<Area> {
    let spec = spec(look);
    (look == Look::Lava).then(|| inside(spec.room, FLOWS))
}

/// Half the bottle's width at `y`.
fn wall(y: f64) -> f64 {
    let mut above = WALLS.iter();
    let mut last = above.next().copied().unwrap_or_default();
    for &(down, half) in above {
        if y < down {
            let share = (y - last.0) / (down - last.0);
            return last.1 + (half - last.1) * share.clamp(0.0, 1.0);
        }
        last = (down, half);
    }
    last.1
}

/// Where the blobs are and how big, `seconds` after it was lit: each goes
/// up and down at its own pace, lingering at both ends, as wax does while
/// it warms and cools.
fn blobs(seconds: f64) -> impl Iterator<Item = ((f64, f64), (f64, f64))> {
    let turns = move |lap: f64| (seconds / lap * std::f64::consts::TAU).sin();
    let pairs = BLOBS.into_iter().zip(LAPS).zip([1.0, -1.0].iter().cycle());
    pairs.map(move |((((x, y), (across, down)), lap), way)| {
        let Some(lap) = lap else {
            let swell = 1.0 + 0.2 * turns(POOL_LAP);
            return ((x, y), (across, down * swell));
        };
        let (high, low) = (RISE.0 + down * (1.0 + WOBBLE.1), RISE.1);
        let (middle, reach) = (f64::midpoint(high, low), (low - high) / 2.0);
        // Where in its lap it starts, so it's where `BLOBS` has it; every
        // other one is on its way up.
        let start = ((y - middle) / reach).clamp(-1.0, 1.0).acos() * way;
        let at = seconds / lap * std::f64::consts::TAU + start;
        let y = middle + reach * at.cos();
        let taller = 1.0 + WOBBLE.1 * turns(lap * 0.31);
        let radii = (across / taller, down * taller);
        let room = (wall(y) - radii.0).max(0.0);
        let x = x + across * WOBBLE.0 * turns(lap * 0.47);
        ((x.clamp(-room, room), y), radii)
    })
}

/// Draws the light it throws behind it, when `light` (0 to 1) of it's on.
pub fn draw_glow(pen: &mut Pen<'_, '_>, look: Look, light: f64) {
    let Spec { room, glow, .. } = spec(look);
    let (middle, radii, color, alpha) = glow;
    let at = |(x, y): (f64, f64)| (x - room.x0, y - room.y0);
    let paint = |color, alpha: f64| Paint {
        color,
        alpha: alpha * light,
    };
    pen.glow(at(middle), radii, paint(color, alpha));
    if matches!(
        look,
        Look::Banker | Look::Fan | Look::Lantern | Look::Oil | Look::Pineapple
    ) {
        let (middle, radii, alpha) = POOL;
        pen.glow(at(middle), radii, paint(WARM, alpha));
    }
}

/// Draws what shines on it, when `light` (0 to 1) of it's on, `flow`
/// seconds after it started to flow.
pub fn draw_light(pen: &mut Pen<'_, '_>, look: Look, light: f64, flow: f64) {
    if light <= 0.0 {
        return;
    }
    let room = spec(look).room;
    let at = |(x, y): (f64, f64)| (x - room.x0, y - room.y0);
    let paint = |color, alpha: f64| Paint {
        color,
        alpha: alpha * light,
    };
    match look {
        Look::Banker => {
            // Only the half below the shade's rim shows.
            let (middle, radii) = SHADE;
            let (x, rim) = at(middle);
            let mut under = ellipse((x, rim), radii);
            under.retain(|(_, y)| *y >= rim);
            pen.polygon(&under, paint(BULB, 1.0));
        }
        Look::Ring => {
            let (middle, radius) = RING;
            for (width, color, alpha) in RING_LAYERS {
                let alpha = alpha * light;
                pen.ring(at(middle), radius, width, color, alpha);
            }
        }
        Look::Tube => {
            let (middle, haze, bright) = CORE;
            pen.glow(at(middle), haze, paint(VIOLET, 1.0));
            pen.glow(at(middle), haze, paint(VIOLET, 0.6));
            let core = ellipse(at(middle), bright);
            pen.polygon(&core, paint(WHITE, 1.0));
        }
        Look::Terrarium => {
            let (middle, radii, alpha) = DOME;
            pen.glow(at(middle), radii, paint(GREEN, alpha));
            let (ends, width) = STRIP;
            pen.line_width(&ends.map(at), width, paint(GREEN, 1.0));
        }
        Look::Lava => {
            let (middle, radii) = BOTTLE;
            pen.glow(at(middle), radii, paint(PINK.0, 0.75));
            for (middle, (across, down)) in blobs(flow) {
                let blob = ellipse(at(middle), (across, down));
                pen.polygon(&blob, paint(PINK.1, 0.95));
                let lit = at((middle.0, middle.1 + down * 0.3));
                let radii = (across * 0.7, down * 0.6);
                pen.glow(lit, radii, paint(WARM, 0.8));
            }
        }
        Look::Plasma => {
            for spark in SPARKS {
                draw_spark(pen, spark, at, light);
            }
            let (middle, core, _) = BALL;
            pen.glow(at(middle), (core * 2.4, core * 2.4), paint(WHITE, 0.9));
        }
        Look::Lantern | Look::Oil => {
            let [lantern, oil] = FLAMES;
            let is_lantern = look == Look::Lantern;
            draw_flame(pen, if is_lantern { lantern } else { oil }, at, light);
        }
        Look::Pineapple => {
            let (middle, radii) = PINE;
            let body = ellipse(at(middle), radii);
            pen.polygon(&body, paint(WARM, 0.3));
            let heart = (radii.0 * 0.95, radii.1 * 0.95);
            pen.glow(at(middle), heart, paint(BULB, 0.85));
        }
        Look::Fan => {
            for petal in 0..FAN.4 {
                for (share, color, alpha) in PETAL {
                    let glass = petal_at(petal, share).map(at).collect();
                    let glass: Vec<_> = glass;
                    pen.polygon(&glass, paint(color, alpha));
                }
            }
        }
    }
}

/// Draws a flame and the light round it, as [`draw_spark`] does a spark.
fn draw_flame(
    pen: &mut Pen<'_, '_>,
    ((x, y), tall, radii): Flame,
    at: impl Fn((f64, f64)) -> (f64, f64),
    light: f64,
) {
    let glow = Paint {
        color: WARM,
        alpha: 0.75 * light,
    };
    let middle = at((x, y - tall * 0.45));
    pen.glow(middle, radii, glow);
    for (share, color) in FLAME_LAYERS {
        let tall = tall * share;
        let side = |way: f64| {
            FLAME.map(|(across, up)| {
                at((x + across * tall * way, y - up * tall))
            })
        };
        let right = side(1.0).into_iter();
        let flame: Vec<_> = right.chain(side(-1.0).into_iter().rev()).collect();
        pen.polygon(
            &flame,
            Paint {
                color,
                alpha: light,
            },
        );
    }
}

/// The outline of one of the fan's petals, or of the `share` of it round
/// its middle.
fn petal_at(petal: u32, share: f64) -> impl Iterator<Item = (f64, f64)> {
    let ((x, y), start, end, each, count) = FAN;
    let middle = f64::from(petal) - f64::from(count.saturating_sub(1)) / 2.0;
    let turn = |share: f64| (share * std::f64::consts::TAU).sin_cos();
    let (sin, cos) = turn(middle * each);
    // `along` the petal from the fan's point, and `aside` from its middle.
    let place = move |along: f64, aside: f64| {
        (x + sin * along + cos * aside, y - cos * along + sin * aside)
    };
    let (half_sin, half_cos) = turn(each / 2.0);
    let wide = share * PANE;
    let first = start + (end - start) * (1.0 - share) / 2.0;
    let last = end - (end - start) * (1.0 - share) / 3.0;
    let foot = first * half_sin * wide;
    let round = (0..=PETAL_STEPS).map(move |step| {
        let share = f64::from(step) / f64::from(PETAL_STEPS);
        let (up, across) = (share * std::f64::consts::PI).sin_cos();
        let radius = last * half_sin * wide;
        place(last * half_cos + up * radius, across * radius)
    });
    let feet = [-foot, foot].map(|aside| place(first * half_cos, aside));
    round.chain(feet)
}

/// Draws one spark in the plasma ball. `at` says where a place is in the
/// widget, and `light` how bright it is.
fn draw_spark(
    pen: &mut Pen<'_, '_>,
    (turn, strays): (f64, [f64; 4]),
    at: impl Fn((f64, f64)) -> (f64, f64),
    light: f64,
) {
    let ((x, y), start, end) = BALL;
    let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
    let place = |out: f64, stray: f64| {
        at((x + sin * out + cos * stray, y - cos * out + sin * stray))
    };
    let mut line = vec![place(start, 0.0)];
    for (step, stray) in (1_u8..).zip(strays) {
        let share = f64::from(step) / 4.0;
        line.push(place(start + (end - start) * share, stray));
    }
    for (width, white, alpha) in SPARK_LINES {
        let color = mix(WHITE, PINK.0, white);
        let alpha = alpha * light;
        pen.line_width(&line, width, Paint { color, alpha });
    }
    let tip = Paint {
        color: PINK.0,
        alpha: 0.7 * light,
    };
    pen.glow(place(end, 0.0), (7.0, 7.0), tip);
}

#[cfg(test)]
mod tests {
    use super::{BLOBS, FLOWS, blobs, wall};

    #[test]
    fn the_lava_stays_in_its_bottle() {
        for second in 0..2_000 {
            let seconds = f64::from(second) * 0.5;
            for ((x, y), (across, down)) in blobs(seconds) {
                let half = wall(y) + 0.001;
                assert!(x.abs() + across <= half, "{seconds}: {x} {y}");
                assert!(y - down >= FLOWS.y0 && y + down <= FLOWS.y1);
            }
        }
    }

    #[test]
    fn the_lava_moves_slowly_from_where_it_was() {
        let near = |a: (f64, f64), b: (f64, f64), by: f64| {
            (a.0 - b.0).abs() < by && (a.1 - b.1).abs() < by
        };
        let lit = blobs(0.0).zip(BLOBS);
        for ((middle, radii), (first, size)) in lit {
            assert!(near(middle, first, 1e-6) && near(radii, size, 1e-6));
        }
        for second in 0..200 {
            let now = f64::from(second);
            let step = blobs(now).zip(blobs(now + 0.066));
            for ((a, _), (b, _)) in step {
                assert!(near(a, b, 1.2), "{now}");
            }
        }
        let moved = blobs(9.0).zip(BLOBS).skip(1);
        assert!(moved.into_iter().all(|((at, _), (b, _))| !near(at, b, 3.0)));
    }
}
