//! The clocks of the looks made of boards: a ship's wheel, a sheriff's
//! star and a lifebuoy, each with a dial in it.

use super::{HOURS, Hand, Time, dot, hands, point, rgb};
use crate::canvas::{Paint, solid};
use crate::color::Rgb;
use crate::widgets::Pen;
use crate::widgets::rustic::{
    Boards, Trim, draw_buoy, draw_sign, draw_star, draw_wheel, star,
};

/// Their width and height.
pub const SIZE: (f64, f64) = (176.0, 176.0);
/// The middle of each.
const CENTRE: (f64, f64) = (88.0, 88.0);
/// The star's, whose points go lower at the top than at the bottom.
const STAR: ((f64, f64), f64) = ((88.0, 92.0), 82.0);
/// Paper, and ink on it.
const PAPER: (Rgb, Rgb) = (rgb(0xF1, 0xDE, 0xB0), rgb(0x3A, 0x22, 0x10));
/// The compass on that.
const COMPASS: Rgb = rgb(0xC4, 0x9A, 0x58);
/// The sea on the lifebuoy's dial, and the sky over it.
const SEA: (Rgb, Rgb) = (rgb(0x23, 0xB9, 0xBF), rgb(0xE9, 0xFB, 0xF8));

/// A dial: where it is, its radius, its ground, and the colour of its
/// marks.
type Dial = ((f64, f64), f64, Rgb, Rgb);

/// Draws the one that goes with these `boards`.
pub fn draw(pen: &mut Pen<'_, '_>, time: Time, boards: &Boards) {
    match boards.trim {
        Trim::Rope => draw_ship(pen, time, boards),
        Trim::Stitches => draw_sheriff(pen, time, boards),
        Trim::Bamboo => draw_lifebuoy(pen, time, boards),
    }
}

/// Draws the ship's wheel.
fn draw_ship(pen: &mut Pen<'_, '_>, time: Time, boards: &Boards) {
    draw_wheel(pen, CENTRE, (40.0, 60.0, 12.0, 84.0), boards, false);
    let (paper, ink) = PAPER;
    pen.circle(CENTRE, 55.0, boards.metal.deep, 1.0);
    pen.circle(CENTRE, 53.8, boards.metal.body, 1.0);
    draw_dial(pen, (CENTRE, 50.0, paper, ink));
    for (reach, inner) in [(26.0, 0.3), (36.0, 0.22)] {
        let rose = star(CENTRE, reach, (4, inner));
        pen.polygon(&rose, solid(COMPASS));
    }
    let red = boards.accent.0;
    let shape = [
        (0.16, 0.5, 5.0, ink),
        (0.16, 0.82, 3.2, ink),
        (0.2, 0.88, 1.3, red),
    ];
    hands(pen, (CENTRE, 50.0), time, shape);
    dot(pen, CENTRE, 4.4, boards.metal.deep);
    dot(pen, CENTRE, 3.2, boards.metal.light);
}

/// Draws the sheriff's star.
fn draw_sheriff(pen: &mut Pen<'_, '_>, time: Time, boards: &Boards) {
    let (middle, radius) = STAR;
    draw_star(pen, middle, radius, boards, false);
    let (paper, ink) = PAPER;
    pen.circle(middle, 46.0, boards.metal.deep, 1.0);
    pen.circle(middle, 44.8, boards.metal.light, 1.0);
    pen.circle(middle, 42.0, boards.wood.deep, 1.0);
    draw_dial(pen, (middle, 40.0, paper, ink));
    draw_sign(pen, (middle.0, middle.1 - 17.0), 5.0, boards);
    let red = boards.accent.0;
    let shape: [Hand; 3] = [
        (0.14, 0.52, 4.6, ink),
        (0.14, 0.82, 3.0, ink),
        (0.2, 0.88, 1.2, red),
    ];
    hands(pen, (middle, 40.0), time, shape);
    dot(pen, middle, 3.6, ink);
}

/// Draws the lifebuoy.
fn draw_lifebuoy(pen: &mut Pen<'_, '_>, time: Time, boards: &Boards) {
    let under = Paint {
        color: Rgb::BLACK,
        alpha: 0.28,
    };
    pen.ring((88.0, 90.0), 68.0, 30.0, under.color, under.alpha);
    draw_buoy(pen, CENTRE, (83.0, 54.0), boards, false);
    let (sea, sky) = SEA;
    draw_dial(pen, (CENTRE, 54.0, sky, boards.button.0));
    // Two waves across the dial's foot.
    for (top, color) in [(12.0, boards.light), (20.0, sea)] {
        pen.polygon(&wave(top, 36.0), solid(color));
    }
    let sun = (CENTRE.0, CENTRE.1 - 20.0);
    dot(pen, sun, 8.0, rgb(0xFF, 0xD2, 0x4A));
    let (coral, dark) = (boards.accent.0, boards.screen);
    let shape: [Hand; 3] = [
        (0.12, 0.5, 5.6, dark),
        (0.12, 0.78, 3.8, dark),
        (0.2, 0.86, 1.5, coral),
    ];
    hands(pen, (CENTRE, 54.0), time, shape);
    dot(pen, CENTRE, 4.6, coral);
}

/// The part of a circle this big under a wavy line `top` below its middle.
fn wave(top: f64, radius: f64) -> Vec<(f64, f64)> {
    /// Points along the line, and along the circle back.
    const POINTS: u8 = 24;
    let (x, y) = CENTRE;
    let half = (radius * radius - top * top).max(0.0).sqrt();
    let line = (0..=POINTS).map(|n| {
        let share = f64::from(n) / f64::from(POINTS);
        let swell = (share * std::f64::consts::TAU * 2.0).sin();
        // Nothing at its ends, which are on the circle.
        (x - half + share * half * 2.0, y + top + swell * 1.8)
    });
    let edge = top.atan2(half);
    let around = (1..POINTS).map(|n| {
        let share = f64::from(n) / f64::from(POINTS);
        let angle = edge + (std::f64::consts::PI - 2.0 * edge) * share;
        (x + angle.cos() * radius, y + angle.sin() * radius)
    });
    line.chain(around).collect()
}

/// Draws a dial with a mark for each hour.
fn draw_dial(pen: &mut Pen<'_, '_>, (middle, radius, ground, ink): Dial) {
    pen.circle(middle, radius, ground, 1.0);
    for hour in 0..HOURS {
        let is_big = hour.is_multiple_of(3);
        let (from, width) = if is_big { (0.76, 4.0) } else { (0.84, 2.0) };
        let turn = f64::from(hour) / f64::from(HOURS);
        let ends =
            [from, 0.94].map(|share| point(middle, radius * share, turn));
        pen.line_width(&ends, width, solid(ink));
    }
}
