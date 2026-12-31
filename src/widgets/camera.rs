//! The security camera widget. It's off whenever Wallflex starts; a click
//! turns it on, and then the TVs' security camera channel shows the PC's
//! camera. Another click turns it off, which closes that at once.

use super::book::ICON;
use super::{Action, Align, INK, Pen, projector};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;

/// How it looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraLook {
    /// A camera on a wall bracket.
    #[default]
    Wall,
    /// One in light, above a small projector.
    Hologram,
}

impl CameraLook {
    /// Each of them.
    pub const ALL: [Self; 2] = [Self::Wall, Self::Hologram];

    /// The one the config calls `style`, if there is one.
    pub fn named(style: Option<&str>) -> Option<Self> {
        match style {
            None | Some(crate::skin::NONE) => Some(Self::Wall),
            Some("hologram") => Some(Self::Hologram),
            Some(_) => None,
        }
    }
}

/// The wall camera's width and height.
const SIZE: (f64, f64) = (92.0, 78.0);
/// A grey.
const fn grey(level: u8) -> Rgb {
    Rgb {
        r: level,
        g: level,
        b: level,
    }
}
/// The bracket: the plate on the wall, the arm's corners and its width.
const PLATE: Area = Area {
    x0: 3.0,
    y0: 34.0,
    x1: 10.0,
    y1: 62.0,
};
/// The arm from the plate up to the camera.
const ARM: [(f64, f64); 3] = [(9.0, 48.0), (34.0, 48.0), (34.0, 34.0)];
/// How thick the arm is, and the lit line along it.
const ARM_WIDTH: (f64, f64) = (6.0, 1.6);
/// The body.
const BODY: Area = Area {
    x0: 14.0,
    y0: 11.0,
    x1: 76.0,
    y1: 36.0,
};
/// The hood over it, which reaches past the lens.
const HOOD: [(f64, f64); 4] =
    [(11.0, 7.0), (87.0, 7.0), (87.0, 12.0), (11.0, 13.0)];
/// The lens' housing.
const FRONT: Area = Area {
    x0: 75.0,
    y0: 13.0,
    x1: 83.0,
    y1: 34.0,
};
/// The glass at its end.
const GLASS: Area = Area {
    x0: 83.0,
    y0: 16.0,
    x1: 85.5,
    y1: 31.0,
};
/// The glass' colour.
const BLUE: Rgb = Rgb {
    r: 0x5b,
    g: 0x8d,
    b: 0xc9,
};
/// The lamp: where it is and its radius, and how far its glow reaches.
const LAMP: ((f64, f64), f64, f64) = ((23.0, 28.0), 2.6, 6.5);
/// The lamp's colours, on and off.
const LAMP_COLOR: (Rgb, Rgb) = (
    Rgb {
        r: 0xff,
        g: 0x3b,
        b: 0x30,
    },
    grey(0x4a),
);
/// Roundness of the body's corners.
const CORNER: f64 = 4.0;
/// How much lighter it is when pointed at.
const GLOW: f64 = 0.2;
/// What it says underneath: where and how big.
const WORDS: ((f64, f64), f64) = ((56.0, 62.0), 11.0);
/// The hologram's lamp, in the icon's square.
const LIGHT_LAMP: (f64, f64) = (15.0, 21.0);

/// The widget's size in design units.
pub fn size(look: CameraLook) -> (f64, f64) {
    match look {
        CameraLook::Wall => SIZE,
        CameraLook::Hologram => projector::SIZE,
    }
}

/// Draws it, brighter when `hovered`, and makes it clickable. Its lamp is
/// red while it's `on`.
pub fn draw(pen: &mut Pen<'_, '_>, look: CameraLook, on: bool, hovered: bool) {
    match look {
        CameraLook::Wall => draw_wall(pen, on, hovered),
        CameraLook::Hologram => {
            projector::draw(pen, hovered, Action::Camera, draw_lines);
            let (x, y) = LIGHT_LAMP;
            let left = f64::midpoint(projector::SIZE.0, -ICON);
            draw_lamp(pen, (left + x, 3.0 + y), on);
        }
    }
}

/// Draws the camera on its bracket.
fn draw_wall(pen: &mut Pen<'_, '_>, on: bool, hovered: bool) {
    let glow = if hovered { GLOW } else { 0.0 };
    let lit = |color| mix(INK, color, glow);
    let solid = |color| Paint {
        color: lit(color),
        alpha: 1.0,
    };
    pen.line_width(&ARM, ARM_WIDTH.0, solid(grey(0x5a)));
    pen.line_width(&ARM, ARM_WIDTH.1, solid(grey(0x9a)));
    pen.shaded_box(PLATE, 2.0, |down| lit(mix(grey(0x48), grey(0x88), down)));
    pen.shaded_box(BODY, CORNER, |down| lit(mix(grey(0x8c), grey(0xe6), down)));
    pen.fill(FRONT, solid(grey(0x22)));
    pen.fill(GLASS, solid(BLUE));
    pen.polygon(&HOOD, solid(grey(0xf2)));
    draw_lamp(pen, LAMP.0, on);
    if on || hovered {
        let words = if on { "CAMERA ON" } else { "CAMERA OFF" };
        let (at, size) = WORDS;
        pen.text(at, size, 1.0, Align::Center, words);
    }
    let whole = Area {
        x0: 0.0,
        y0: 0.0,
        x1: SIZE.0,
        y1: SIZE.1,
    };
    pen.hit(whole, Action::Camera);
}

/// Draws the camera as lines this wide.
fn draw_lines(pen: &mut Pen<'_, '_>, width: f64, ink: Paint) {
    let shapes: [&[(f64, f64)]; 4] = [
        // The body, the lens, the hood and the arm to the wall.
        &[
            (9.0, 13.0),
            (33.0, 13.0),
            (33.0, 25.0),
            (9.0, 25.0),
            (9.0, 13.0),
        ],
        &[(33.0, 15.0), (38.0, 15.0), (38.0, 23.0), (33.0, 23.0)],
        &[(6.0, 9.0), (41.0, 9.0)],
        &[(18.0, 25.0), (18.0, 33.0), (5.0, 33.0)],
    ];
    for line in shapes {
        pen.line_width(line, width, ink);
    }
    pen.line_width(&[(5.0, 27.0), (5.0, 39.0)], width, ink);
}

/// Draws the lamp at `at`, glowing red while it's `on`.
fn draw_lamp(pen: &mut Pen<'_, '_>, at: (f64, f64), on: bool) {
    let (_, radius, reach) = LAMP;
    let (red, dark) = LAMP_COLOR;
    if on {
        for share in [1.0, 0.7] {
            pen.circle(at, reach * share, red, 0.25);
        }
    }
    pen.circle(at, radius, if on { red } else { dark }, 1.0);
}

#[cfg(test)]
mod tests {
    use super::CameraLook;
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::widgets::{Action, Dashboard, Widget};

    #[test]
    fn a_click_works_it_and_its_lamp_shows() {
        for look in CameraLook::ALL {
            let mut dashboard = Dashboard::default();
            dashboard.tvs.set_camera_there(true);
            let widget = Widget::Camera(look);
            let draw = |dashboard: &Dashboard| {
                let (width, height) = dashboard.size(widget);
                assert!(width <= 100.0 && height <= 100.0);
                let mut pixels = vec![0; 100 * 100];
                let mut canvas = Canvas::new(100, 100, &mut pixels).unwrap();
                canvas.fill(Rgb::BLACK);
                let drawing =
                    dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
                assert_eq!(drawing.hits[0].action, Action::Camera);
                pixels
            };
            let off = draw(&dashboard);
            dashboard.tvs.switch_camera();
            assert_ne!(draw(&dashboard), off);
        }
    }
}
