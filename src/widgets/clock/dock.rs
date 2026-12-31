//! The dock: a digital clock between two speakers, in see-through plastic,
//! with a pocket player standing in it. The player's track is the minute.

use super::{SIXTY, Time, rgb};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;
use crate::widgets::gel::{self, Tint};
use crate::widgets::{Align, INK, Pen};

/// Its width and height.
pub const SIZE: (f64, f64) = (216.0, 182.0);
/// The dock, its corners and its plastic.
const DOCK: (Area, f64, Tint) = (area(3.0, 98.0, 213.0, 174.0), 24.0, gel::ICE);
/// The speakers: their middles, and their radii: the rim's, the cone's and
/// the cap's.
const SPEAKERS: ([(f64, f64); 2], [f64; 3]) =
    ([(34.0, 136.0), (182.0, 136.0)], [23.0, 19.5, 7.0]);
/// The rings on a speaker's cone.
const CONE_RINGS: [f64; 3] = [16.5, 13.5, 10.5];
/// The clock's display, its corners, and its colours at the top and
/// bottom.
const DISPLAY: (Area, f64, Rgb, Rgb) = (
    area(62.0, 109.0, 154.0, 152.0),
    7.0,
    rgb(0x7F, 0xE4, 0xF6),
    rgb(0xC6, 0xFA, 0xFF),
);
/// The digits: where their foot is, their size and colour.
const DIGITS: ((f64, f64), f64, Rgb) =
    ((108.0, 142.0), 34.0, rgb(0x06, 0x2A, 0x3C));
/// AM or PM: its right end and foot, and its size.
const HALF_DAY: ((f64, f64), f64) = ((151.0, 118.5), 8.0);
/// The pear under the display, and its size.
const PEAR: ((f64, f64), f64) = ((108.0, 163.0), 6.5);
/// The feet: left and right, and their bottom.
const FEET: ([(f64, f64); 2], f64) = ([(34.0, 58.0), (158.0, 182.0)], 178.0);
/// The slot the player stands in.
const SLOT: Area = area(78.0, 95.0, 138.0, 102.0);
/// The player, its corners and its colour.
const PLAYER: (Area, f64, Tint) =
    (area(84.0, 2.0, 132.0, 99.0), 8.0, gel::BERRY);
/// Its screen, and the corners.
const SCREEN: (Area, f64) = (area(88.5, 7.0, 127.5, 42.0), 2.5);
/// The screen's colours: its ground and the bar along its top.
const SCREEN_COLORS: (Rgb, Rgb) =
    (rgb(0xF2, 0xF8, 0xFF), rgb(0x9F, 0xC4, 0xEA));
/// The bar's height.
const BAR: f64 = 5.0;
/// The cover on the screen.
const COVER: Area = area(91.0, 14.5, 107.0, 30.5);
/// The lines of the title beside it: how far down, and to where.
const TITLE: [(f64, f64); 3] = [(17.0, 125.0), (21.5, 121.0), (26.0, 116.0)];
/// The track's line, which the seconds fill.
const TRACK: Area = area(91.5, 35.0, 124.5, 38.0);
/// What to redraw when only the seconds have moved on.
pub const SECONDS: Area = area(90.5, 34.0, 125.5, 39.0);
/// The wheel: its middle, its radius and its button's.
const WHEEL: ((f64, f64), f64, f64) = ((108.0, 69.0), 18.5, 7.0);
/// The signs on the wheel: how far out they are, and their size.
const SIGNS: (f64, f64) = (12.8, 2.4);
/// The wheel's white, and the grey of its signs.
const WHITES: (Rgb, Rgb) = (rgb(0xFA, 0xFC, 0xFE), rgb(0x9A, 0xA6, 0xB2));

/// An area from its left, top, right and bottom.
const fn area(x0: f64, y0: f64, x1: f64, y1: f64) -> Area {
    Area { x0, y0, x1, y1 }
}

/// Solid paint.
const fn solid(color: Rgb) -> Paint {
    Paint { color, alpha: 1.0 }
}

/// Draws it.
pub fn draw(pen: &mut Pen<'_, '_>, time: Time) {
    let (feet, floor) = FEET;
    let shadow = Paint {
        color: Rgb::BLACK,
        alpha: 0.5,
    };
    pen.glow((SIZE.0 / 2.0, floor), (SIZE.0 / 2.0, 4.0), shadow);
    let (dock, corner, plastic) = DOCK;
    for (x0, x1) in feet {
        let foot = area(x0, dock.y1 - 2.0, x1, floor);
        pen.fill(foot, solid(gel::NIGHT));
    }
    gel::plastic(pen, dock, corner, plastic, 0.88);
    let gloss = area(dock.x0 + 14.0, dock.y0 + 2.0, dock.x1 - 14.0, 106.0);
    gel::shine(pen, gloss, 4.0, 0.9);
    let (speakers, radii) = SPEAKERS;
    for middle in speakers {
        draw_speaker(pen, middle, radii);
    }
    draw_display(pen, time);
    let (at, size) = PEAR;
    let color = plastic.deep;
    gel::draw_pear(pen, at, size, Paint { color, alpha: 1.0 });
    pen.soft_box(SLOT, 3.0, |_| solid(mix(Rgb::BLACK, plastic.deep, 0.6)));
    draw_player(pen, time);
}

/// Draws a speaker.
fn draw_speaker(
    pen: &mut Pen<'_, '_>,
    middle: (f64, f64),
    [rim, cone, cap]: [f64; 3],
) {
    pen.circle(middle, rim, gel::BONDI.deep, 1.0);
    pen.circle(middle, rim - 1.0, gel::BONDI.body, 1.0);
    pen.ring(middle, rim - 1.8, 1.0, gel::BONDI.light, 0.9);
    pen.circle(middle, cone, rgb(0x1C, 0x2A, 0x36), 1.0);
    for radius in CONE_RINGS {
        pen.ring(middle, radius, 0.8, INK, 0.16);
    }
    pen.circle(middle, cap, gel::BONDI.deep, 1.0);
    let (x, y) = middle;
    let light = Paint {
        color: gel::BONDI.light,
        alpha: 0.8,
    };
    pen.glow((x - 1.5, y - 2.0), (cap * 0.8, cap * 0.7), light);
}

/// Draws the clock's display.
fn draw_display(pen: &mut Pen<'_, '_>, time: Time) {
    let (display, corner, top, bottom) = DISPLAY;
    let frame = gel::inset(display, -2.0);
    pen.soft_box(frame, corner + 2.0, |_| solid(DIGITS.2));
    pen.soft_box(display, corner, |down| solid(mix(bottom, top, down)));
    let (at, size, color) = DIGITS;
    pen.text_in(color, at, size, 1.0, Align::Center, &time.text());
    if let Some(half) = time.half_day() {
        let (at, size) = HALF_DAY;
        pen.text_in(color, at, size, 1.0, Align::Right, half);
    }
}

/// Draws the player: its screen and its wheel.
fn draw_player(pen: &mut Pen<'_, '_>, time: Time) {
    let (body, corner, metal) = PLAYER;
    gel::plastic(pen, body, corner, metal, 1.0);
    let side = area(body.x0 + 2.0, 8.0, body.x0 + 3.6, body.y1 - 8.0);
    pen.soft_box(side, 0.8, |_| Paint {
        color: INK,
        alpha: 0.55,
    });
    let (screen, round) = SCREEN;
    let (ground, bar) = SCREEN_COLORS;
    let frame = gel::inset(screen, -1.2);
    pen.soft_box(frame, round + 1.2, |_| solid(gel::NIGHT));
    pen.soft_box(screen, round, |_| solid(ground));
    let top = Area {
        y1: screen.y0 + BAR,
        ..screen
    };
    pen.soft_box(top, round, |_| solid(bar));
    pen.shaded_box(COVER, 1.0, |down| {
        mix(gel::GRAPE.body, gel::TANGERINE.body, down)
    });
    let sign = (
        f64::midpoint(COVER.x0, COVER.x1),
        f64::midpoint(COVER.y0, COVER.y1),
    );
    gel::draw_pear(pen, sign, 5.0, solid(INK));
    for (y0, x1) in TITLE {
        let line = area(COVER.x1 + 3.0, y0, x1, y0 + 1.8);
        pen.fill(line, solid(DIGITS.2));
    }
    pen.fill(TRACK, solid(bar));
    let share = f64::from(time.second) / SIXTY;
    let played = Area {
        x1: TRACK.x0 + (TRACK.x1 - TRACK.x0) * share,
        ..TRACK
    };
    if played.x1 > played.x0 {
        pen.fill(played, solid(gel::BLUE.body));
    }
    draw_wheel(pen, metal);
}

/// Draws the player's wheel, with a button like its case.
fn draw_wheel(pen: &mut Pen<'_, '_>, metal: Tint) {
    let (middle, radius, button) = WHEEL;
    let (white, grey) = WHITES;
    pen.circle(middle, radius, metal.deep, 0.6);
    pen.circle(middle, radius - 0.7, white, 1.0);
    pen.circle(middle, button, metal.deep, 0.7);
    pen.circle(middle, button - 0.6, metal.body, 1.0);
    let (x, y) = middle;
    let (out, size) = SIGNS;
    // The menu, then back and forward, then play.
    let menu = area(x - size, y - out - 0.6, x + size, y - out + 0.6);
    pen.fill(menu, solid(grey));
    for way in [-1.0, 1.0] {
        for start in [0.0, size] {
            let foot = x + way * (out - size + start);
            let sign = [
                (foot, y - size * 0.7),
                (foot + way * size, y),
                (foot, y + size * 0.7),
            ];
            pen.polygon(&sign, solid(grey));
        }
    }
    let low = y + out;
    let play = [(x - size, low - 1.7), (x, low), (x - size, low + 1.7)];
    pen.polygon(&play, solid(grey));
    for left in [x + 0.8, x + 2.3] {
        pen.fill(area(left, low - 1.7, left + 0.8, low + 1.7), solid(grey));
    }
}
