//! The pen the widgets draw with: shapes in design units, and text kept
//! for GDI.

use super::colors::Colors;
use super::{
    Action, Align, BLOCK_MARGIN, Face, Hit, INK, Label, NET_DASH, WEIGHT,
    snap_area,
};
use crate::canvas::{Area, Canvas, Paint, mix};
use crate::color::Rgb;
use crate::dye::Dye;

/// Draws in design units onto a canvas at a scale, collecting labels.
pub(super) struct Pen<'a, 'b> {
    /// Where shapes go.
    pub(super) canvas: &'a mut Canvas<'b>,
    /// Pixels per unit.
    pub(super) scale: f64,
    /// The background, for mixing text opacity.
    pub(super) background: Rgb,
    /// Where (0, 0) is, in units: lets each widget draw in its own
    /// coordinates inside the panel.
    pub(super) origin: (f64, f64),
    /// The colours the widget has instead of its look's own.
    pub(super) colors: Colors,
    /// What changes the colour of every shape, if anything does.
    pub(super) dye: Option<Dye>,
    /// Text collected for GDI.
    pub(super) labels: Vec<Label>,
    /// Clickable areas collected.
    pub(super) hits: Vec<Hit>,
}

/// `paint`, after the `dye` if there's one.
fn dyed(dye: Option<&Dye>, paint: Paint) -> Paint {
    dye.map_or(paint, |dye| Paint {
        color: dye.color(paint.color),
        ..paint
    })
}

impl Pen<'_, '_> {
    /// What `paint` comes to after the dye, if there's one.
    fn ink(&self, paint: Paint) -> Paint {
        dyed(self.dye.as_ref(), paint)
    }

    /// Whether anything drawn in `area` (units, from the origin), give
    /// or take `BLOCK_MARGIN`, would show inside the canvas's clip.
    pub(super) fn reaches(&self, area: Area) -> bool {
        let grown = Area {
            x0: area.x0 - BLOCK_MARGIN,
            y0: area.y0 - BLOCK_MARGIN,
            x1: area.x1 + BLOCK_MARGIN,
            y1: area.y1 + BLOCK_MARGIN,
        };
        self.canvas.touches(self.px(grown))
    }

    /// An area from units to pixels.
    pub(super) fn px(&self, area: Area) -> Area {
        let (ox, oy) = self.origin;
        Area {
            x0: (area.x0 + ox) * self.scale,
            y0: (area.y0 + oy) * self.scale,
            x1: (area.x1 + ox) * self.scale,
            y1: (area.y1 + oy) * self.scale,
        }
    }

    /// A point from units to pixels.
    pub(super) fn point(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (ox, oy) = self.origin;
        ((x + ox) * self.scale, (y + oy) * self.scale)
    }

    /// Points from units to pixels.
    pub(super) fn points(&self, points: &[(f64, f64)]) -> Vec<(f64, f64)> {
        points.iter().map(|&p| self.point(p)).collect()
    }

    /// The line weight in whole pixels, never thinner than one, so
    /// straight lines are solid rather than smoothed.
    pub(super) fn weight(&self) -> f64 {
        (WEIGHT * self.scale).round().max(1.0)
    }

    /// Fills an area, snapped to whole pixels (see [`snap_area`]).
    pub(super) fn fill(&mut self, area: Area, paint: Paint) {
        let area = snap_area(self.px(area));
        let paint = self.ink(paint);
        self.canvas.fill_rect(area, paint);
    }

    /// Fills an area with a colour that changes down it: `color_at`
    /// gets each row's height in units. Snapped to whole pixels.
    pub(super) fn fill_shaded(
        &mut self,
        area: Area,
        color_at: impl Fn(f64) -> Rgb,
    ) {
        let px = snap_area(self.px(area));
        let (scale, oy) = (self.scale, self.origin.1);
        let dye = self.dye.as_ref();
        self.canvas.fill_rect_rows(px, |y| {
            let color = color_at(y / scale - oy);
            dyed(dye, Paint { color, alpha: 1.0 })
        });
    }

    /// Fills `area`, with round corners, with a colour that changes down
    /// it: `color_at` gets how far down each row is, from 0 to 1.
    pub(super) fn shaded_box(
        &mut self,
        area: Area,
        corner: f64,
        color_at: impl Fn(f64) -> Rgb,
    ) {
        self.soft_box(area, corner, |down| Paint {
            color: color_at(down),
            alpha: 1.0,
        });
    }

    /// As [`Self::shaded_box`], but it can be see-through.
    pub(super) fn soft_box(
        &mut self,
        area: Area,
        corner: f64,
        paint_at: impl Fn(f64) -> Paint,
    ) {
        let tall = area.y1 - area.y0;
        // A row for each pixel.
        let step = 1.0 / self.scale;
        let mut y0 = area.y0;
        while y0 < area.y1 {
            let middle = y0 + step / 2.0;
            let from_edge = (middle - area.y0).min(area.y1 - middle);
            let into = (corner - from_edge).max(0.0);
            let round = (corner * corner - into * into).max(0.0).sqrt();
            let row = Area {
                x0: area.x0 + corner - round,
                y0,
                x1: area.x1 - corner + round,
                y1: (y0 + step).min(area.y1),
            };
            self.fill(row, paint_at((middle - area.y0) / tall));
            y0 += step;
        }
    }

    /// An arc from the top clockwise for `fraction` of a turn, with this
    /// radius and width.
    pub(super) fn arc_width(
        &mut self,
        centre: (f64, f64),
        (radius, width): (f64, f64),
        fraction: f64,
        paint: Paint,
    ) {
        let centre = self.point(centre);
        let (radius, width) = (radius * self.scale, width * self.scale);
        let paint = self.ink(paint);
        self.canvas.arc(centre, radius, width, fraction, paint);
    }

    /// Outlines an area in ink at `alpha`, snapped to whole pixels.
    pub(super) fn stroke(&mut self, area: Area, alpha: f64) {
        let (area, weight) = (snap_area(self.px(area)), self.weight());
        self.canvas
            .stroke_rect(area, weight, Paint { color: INK, alpha });
    }

    /// A dashed horizontal ink line at `alpha`, its dashes, gaps and
    /// edges on whole pixels.
    pub(super) fn dashed(&mut self, (x0, x1): (f64, f64), y: f64, alpha: f64) {
        let s = self.scale;
        let weight = self.weight();
        let (start, y) = self.point((x0, y));
        let (end, _) = self.point((x1, 0.0));
        // The line's top on a pixel edge, so it covers whole rows.
        let y = (y - weight / 2.0).round() + weight / 2.0;
        let whole = |v: f64| (v * s).round().max(1.0);
        self.canvas.dashed_hline(
            (start.round(), end.round()),
            y,
            weight,
            (whole(NET_DASH.0), whole(NET_DASH.1)),
            Paint { color: INK, alpha },
        );
    }

    /// A graph's line through points sorted left to right.
    pub(super) fn line(&mut self, points: &[(f64, f64)], paint: Paint) {
        let (points, weight) = (self.points(points), self.weight());
        let paint = self.ink(paint);
        self.canvas.graph_line(&points, weight, paint);
    }

    /// A graph's line whose colour depends on height: `color_at` gets
    /// each row's height in units.
    pub(super) fn line_shaded(
        &mut self,
        points: &[(f64, f64)],
        color_at: impl Fn(f64) -> Rgb,
    ) {
        let (points, weight) = (self.points(points), self.weight());
        let (scale, oy) = (self.scale, self.origin.1);
        let dye = self.dye.as_ref();
        self.canvas.graph_line_rows(&points, weight, |y| {
            let color = color_at(y / scale - oy);
            dyed(dye, Paint { color, alpha: 1.0 })
        });
    }

    /// The area under a line, in one paint.
    pub(super) fn area_under(
        &mut self,
        points: &[(f64, f64)],
        base: f64,
        paint: Paint,
    ) {
        let points = self.points(points);
        let (_, base) = self.point((0.0, base));
        self.canvas.fill_under_rows(&points, base, |_| paint);
    }

    /// The area under a line, shaded by height like
    /// [`Pen::line_shaded`], at `alpha`.
    pub(super) fn area_under_shaded(
        &mut self,
        points: &[(f64, f64)],
        base: f64,
        alpha: f64,
        color_at: impl Fn(f64) -> Rgb,
    ) {
        let points = self.points(points);
        let (_, base) = self.point((0.0, base));
        let (scale, oy) = (self.scale, self.origin.1);
        self.canvas.fill_under_rows(&points, base, |y| Paint {
            color: color_at(y / scale - oy),
            alpha,
        });
    }

    /// A ring arc.
    pub(super) fn arc(
        &mut self,
        (cx, cy): (f64, f64),
        radius: f64,
        fraction: f64,
        paint: Paint,
    ) {
        let weight = self.weight();
        let centre = self.point((cx, cy));
        let paint = self.ink(paint);
        self.canvas
            .arc(centre, radius * self.scale, weight, fraction, paint);
    }

    /// Makes an area (in units) clickable.
    pub(super) fn hit(&mut self, area: Area, action: Action) {
        let area = self.px(area);
        self.hits.push(Hit { area, action });
    }

    /// A filled circle.
    pub(super) fn circle(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        color: Rgb,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let radius = radius * self.scale;
        let paint = self.ink(Paint { color, alpha });
        // A ring as wide as the radius, centred halfway out, is a disc.
        self.canvas.arc(centre, radius / 2.0, radius, 1.0, paint);
    }

    /// An image clipped to a circle.
    pub(super) fn image_circle(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        image: &crate::image::Image,
    ) {
        let centre = self.point(centre);
        self.canvas.image_circle(centre, radius * self.scale, image);
    }

    /// An image clipped to a rounded square.
    pub(super) fn image_rounded(
        &mut self,
        centre: (f64, f64),
        half: f64,
        corner: f64,
        image: &crate::image::Image,
    ) {
        let centre = self.point(centre);
        let s = self.scale;
        self.canvas
            .image_rounded(centre, half * s, corner * s, image);
    }

    /// An image in a circle, turned clockwise by `angle` radians, and
    /// how solid it is.
    pub(super) fn image_turned(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        angle: f64,
        image: (&crate::image::Image, f64),
    ) {
        let centre = self.point(centre);
        self.canvas
            .image_turned(centre, radius * self.scale, angle, image);
    }

    /// A soft glow in an ellipse with these radii.
    pub(super) fn glow(
        &mut self,
        centre: (f64, f64),
        (across, down): (f64, f64),
        paint: Paint,
    ) {
        let centre = self.point(centre);
        let s = self.scale;
        let paint = self.ink(paint);
        self.canvas.glow(centre, (across * s, down * s), paint);
    }

    /// An image stretched over an area.
    pub(super) fn image_area(
        &mut self,
        area: Area,
        image: &crate::image::Image,
    ) {
        let area = snap_area(self.px(area));
        self.canvas.image_area(area, image);
    }

    /// A computer monitor round a panel `height` tall.
    pub(super) fn monitor(
        &mut self,
        monitor: &crate::crt::Monitor,
        height: f64,
    ) {
        let (wide, tall) = monitor.spec.fitted(height);
        let area = snap_area(self.px(Area {
            x0: 0.0,
            y0: 0.0,
            x1: wide,
            y1: tall,
        }));
        if let Some(image) = monitor.image(area.x1 - area.x0) {
            self.canvas.image_grown(area, image, monitor.spec.grows);
        }
    }

    /// The part `from` of a player's picture over `area`, with round
    /// corners, at `alpha`; the player is `wide` units wide, all of
    /// `image`.
    pub(super) fn image_part(
        &mut self,
        (area, corner): (Area, f64),
        from: Area,
        (image, wide): (&crate::image::Image, f64),
        alpha: f64,
    ) {
        let pixels = u32::try_from(image.width).map_or(0.0, f64::from);
        let from = crate::skin::scaled(from, pixels / wide);
        let area = self.px(area);
        let corner = corner * self.scale;
        self.canvas.image_part(area, corner, (image, from), alpha);
    }

    /// A key of a player pressed in by `depth`; the player is `wide` units
    /// wide, all of `image`.
    pub(super) fn pressed_key(
        &mut self,
        key: &crate::deck::Key,
        (image, wide): (&crate::image::Image, f64),
        depth: f64,
    ) {
        self.pressed_part((key.area, key.corner), (image, wide), depth);
    }

    /// As [`Self::pressed_key`], for a button at an area with corners
    /// this round.
    pub(super) fn pressed_part(
        &mut self,
        (area, corner): (Area, f64),
        (image, wide): (&crate::image::Image, f64),
        depth: f64,
    ) {
        let pixels = u32::try_from(image.width).map_or(0.0, f64::from);
        let from = crate::skin::scaled(area, pixels / wide);
        let area = self.px(area);
        let corner = corner * self.scale;
        self.canvas.pressed_key(area, corner, (image, from), depth);
    }

    /// Part of a picture stretched over `area`: see
    /// [`Canvas::image_rows`](crate::canvas::Canvas::image_rows).
    pub(super) fn image_rows(
        &mut self,
        area: Area,
        image: &crate::image::Image,
        rows: (f64, f64),
        light: f64,
    ) {
        let area = snap_area(self.px(area));
        self.canvas.image_rows(area, image, rows, light);
    }

    /// A filled shape with these corners.
    pub(super) fn polygon(&mut self, corners: &[(f64, f64)], paint: Paint) {
        let corners = self.points(corners);
        let paint = self.ink(paint);
        self.canvas.polygon(&corners, paint);
    }

    /// A play triangle in ink at `alpha`, each side `inner` from
    /// `centre`.
    pub(super) fn play_mark(
        &mut self,
        centre: (f64, f64),
        inner: f64,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let paint = Paint { color: INK, alpha };
        self.canvas.play_mark(centre, inner * self.scale, paint);
    }

    /// A filled rounded square.
    pub(super) fn rounded(
        &mut self,
        centre: (f64, f64),
        half: f64,
        corner: f64,
        color: Rgb,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let s = self.scale;
        let paint = self.ink(Paint { color, alpha });
        self.canvas
            .fill_rounded(centre, half * s, corner * s, paint);
    }

    /// A circle outline `width` units wide.
    pub(super) fn ring(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        width: f64,
        color: Rgb,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let width = (width * self.scale).max(1.0);
        let paint = self.ink(Paint { color, alpha });
        self.canvas
            .arc(centre, radius * self.scale, width, 1.0, paint);
    }

    /// A line `width` units wide.
    pub(super) fn line_width(
        &mut self,
        points: &[(f64, f64)],
        width: f64,
        paint: Paint,
    ) {
        let points = self.points(points);
        let width = (width * self.scale).max(1.0);
        let paint = self.ink(paint);
        self.canvas.polyline(&points, width, paint);
    }

    /// Text in `color` at `alpha`.
    pub(super) fn text_in(
        &mut self,
        color: Rgb,
        (x, y): (f64, f64),
        size: f64,
        alpha: f64,
        align: Align,
        text: &str,
    ) {
        if text.is_empty() {
            return;
        }
        let (x, y) = self.point((x, y));
        self.labels.push(Label {
            x,
            y,
            size: size * self.scale,
            color: mix(color, self.background, alpha),
            alpha,
            face: Face::Plain,
            align,
            text: text.to_owned(),
            clip: None,
        });
    }

    /// Text in a typeface and colour.
    pub(super) fn text_face(
        &mut self,
        (face, color): (Face, Rgb),
        at: (f64, f64),
        size: f64,
        align: Align,
        text: &str,
    ) {
        self.text_in(color, at, size, 1.0, align, text);
        if let Some(label) = self.labels.last_mut().filter(|_| !text.is_empty())
        {
            label.face = face;
        }
    }

    /// Left-aligned text in `color` at `alpha`, shown only inside `clip`
    /// (units): for text scrolling through a box.
    pub(super) fn text_clipped(
        &mut self,
        (x, y): (f64, f64),
        size: f64,
        (color, alpha): (Rgb, f64),
        clip: Area,
        text: &str,
    ) {
        if text.is_empty() {
            return;
        }
        let (x, y) = self.point((x, y));
        let clip = self.px(clip);
        self.labels.push(Label {
            x,
            y,
            size: size * self.scale,
            color: mix(color, self.background, alpha),
            alpha,
            face: Face::Plain,
            align: Align::Left,
            text: text.to_owned(),
            clip: Some(clip),
        });
    }

    /// Text in ink at `alpha`.
    pub(super) fn text(
        &mut self,
        (x, y): (f64, f64),
        size: f64,
        alpha: f64,
        align: Align,
        text: &str,
    ) {
        if text.is_empty() {
            return;
        }
        let (x, y) = self.point((x, y));
        self.labels.push(Label {
            x,
            y,
            size: size * self.scale,
            color: mix(INK, self.background, alpha),
            alpha,
            face: Face::Plain,
            align,
            text: text.to_owned(),
            clip: None,
        });
    }
}
