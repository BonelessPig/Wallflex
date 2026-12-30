//! The outline of a TV's screen: a rectangle with rounded corners whose
//! edges curve in towards the corners, like a picture tube's.

use crate::player::Shape;

/// Points along each rounded corner, after its first.
const CORNER_STEPS: u16 = 12;
/// Points along each edge, so it can curve.
const EDGE_STEPS: u16 = 16;
/// The corners, clockwise from the top right: which way each is from
/// the middle (x, y), and the angle its arc starts at, in quarter turns.
const CORNERS: [(f64, f64, f64); 4] = [
    (1.0, -1.0, -1.0),
    (1.0, 1.0, 0.0),
    (-1.0, 1.0, 1.0),
    (-1.0, -1.0, 2.0),
];

/// The outline of `shape` filling a `width` x `height` rectangle,
/// clockwise. Empty for a plain rectangle.
pub fn points(shape: Shape, (width, height): (f64, f64)) -> Vec<(f64, f64)> {
    if shape == Shape::default() || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let half = (width / 2.0, height / 2.0);
    let percent = |p: u8| f64::from(p) / 100.0 * height;
    let radius = percent(shape.corner).min(half.0).min(half.1);
    let bulge = percent(shape.bulge);
    let arcs = CORNERS.map(|(right, down, start)| {
        let centre = (right * (half.0 - radius), down * (half.1 - radius));
        (0..=CORNER_STEPS).map(move |step| {
            let part = f64::from(step) / f64::from(CORNER_STEPS);
            let angle = (start + part) * std::f64::consts::FRAC_PI_2;
            (
                centre.0 + radius * angle.cos(),
                centre.1 + radius * angle.sin(),
            )
        })
    });
    let corners: Vec<_> = arcs.into_iter().flatten().collect();
    let next = corners.iter().cycle().skip(1);
    let mut outline = Vec::new();
    for (from, to) in corners.iter().zip(next) {
        let long = (to.0 - from.0).hypot(to.1 - from.1) > radius.max(1.0);
        let steps = if long { EDGE_STEPS } else { 1 };
        for step in 0..steps {
            let part = f64::from(step) / f64::from(steps);
            let x = from.0 + (to.0 - from.0) * part;
            let y = from.1 + (to.1 - from.1) * part;
            // Each edge moves in by the square of the distance from its
            // middle: not at all there, all the way at the corners.
            let (u, v) = (x / half.0, y / half.1);
            outline.push((
                half.0 + u * (half.0 - bulge * v * v),
                half.1 + v * (half.1 - bulge * u * u),
            ));
        }
    }
    outline
}

#[cfg(test)]
mod tests {
    use super::points;
    use crate::player::Shape;

    #[test]
    fn a_plain_rectangle_needs_no_outline() {
        assert_eq!(points(Shape::default(), (160.0, 90.0)), []);
    }

    #[test]
    fn fills_the_rectangle_but_not_its_corners() {
        let shape = Shape {
            corner: 14,
            bulge: 5,
        };
        let outline = points(shape, (160.0, 90.0));
        let far = |value: fn(&(f64, f64)) -> f64| {
            outline.iter().map(value).fold(f64::MIN, f64::max)
        };
        // It reaches the middle of every edge, and never goes past one.
        assert!((far(|p| p.0) - 160.0).abs() < 0.1);
        assert!((far(|p| p.1) - 90.0).abs() < 0.1);
        assert!(far(|p| -p.0).abs() < 0.1);
        assert!(far(|p| -p.1).abs() < 0.1);
        let nearest = far(|p| -(p.0.hypot(p.1)));
        assert!(nearest < -5.0, "the corner is cut off");
    }

    #[test]
    fn curves_without_rounded_corners() {
        let shape = Shape {
            corner: 0,
            bulge: 10,
        };
        let outline = points(shape, (160.0, 90.0));
        assert!(outline.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
        assert!(outline.len() > 60);
    }
}
