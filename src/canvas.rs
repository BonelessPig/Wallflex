//! A small anti-aliased software canvas: rectangles, ring arcs,
//! polylines and the area under a line, drawn into a borrowed 32-bit
//! pixel buffer (in practice a GDI DIB section's memory, so nothing is
//! copied). It only ever covers the widgets, so it stays small, and it
//! needs no graphics library.
//!
//! Coordinates are in pixels as `f64`; a pixel's centre is at +0.5.
//! Edges are smoothed by how much of each pixel a shape covers.

use std::f64::consts::TAU;

use crate::color::Rgb;
use crate::image::Image;

/// A colour with an opacity, 0.0 (invisible) to 1.0 (solid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// The colour.
    pub color: Rgb,
    /// Opacity, 0.0 to 1.0.
    pub alpha: f64,
}

/// A rectangle in pixels, as floats so sizes can be fractional.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// Left edge.
    pub x0: f64,
    /// Top edge.
    pub y0: f64,
    /// Right edge.
    pub x1: f64,
    /// Bottom edge.
    pub y1: f64,
}

/// Draws into a pixel buffer. Each `u32` is premultiplied `0xAARRGGBB`,
/// the layout of a 32-bit GDI DIB and of a layered window's pixels.
/// After [`Canvas::fill`] everything stays opaque; after
/// [`Canvas::clear`] what isn't drawn on stays see-through.
pub struct Canvas<'a> {
    /// Width in pixels.
    width: usize,
    /// Height in pixels.
    height: usize,
    /// Rows top to bottom, `width` pixels each.
    pixels: &'a mut [u32],
    /// Only these pixel columns and rows are drawn (the whole canvas
    /// unless [`Canvas::set_clip`] narrows it).
    clip: (std::ops::Range<usize>, std::ops::Range<usize>),
}

/// Where a pixel's alpha is.
const ALPHA_SHIFT: u32 = 24;
/// Alpha of a pixel that hides what's under it.
const OPAQUE_ALPHA: u32 = 0xFF;
/// Half a pixel: the distance from a pixel's edge to its centre.
const HALF: f64 = 0.5;

impl<'a> Canvas<'a> {
    /// A canvas over `pixels`, which must hold at least `width` x
    /// `height` pixels. `None` if it's too small.
    pub fn new(
        width: usize,
        height: usize,
        pixels: &'a mut [u32],
    ) -> Option<Self> {
        let count = width.checked_mul(height)?;
        let pixels = pixels.get_mut(..count)?;
        Some(Self {
            width,
            height,
            pixels,
            clip: (0..width, 0..height),
        })
    }

    /// Limits drawing to columns `x` and rows `y` (clamped to the
    /// canvas), so a small change can be redrawn without touching the
    /// rest.
    pub fn set_clip(
        &mut self,
        x: std::ops::Range<usize>,
        y: std::ops::Range<usize>,
    ) {
        let clamp = |r: std::ops::Range<usize>, limit: usize| {
            let start = r.start.min(limit);
            start..r.end.clamp(start, limit)
        };
        self.clip = (clamp(x, self.width), clamp(y, self.height));
    }

    /// Fills the canvas (inside the clip) with `color`.
    pub fn fill(&mut self, color: Rgb) {
        self.fill_with(pack(color));
    }

    /// Makes the canvas (inside the clip) fully see-through.
    pub fn clear(&mut self) {
        self.fill_with(TRANSPARENT);
    }

    /// Sets every pixel inside the clip to `value`.
    fn fill_with(&mut self, value: u32) {
        let (cols, rows) = self.clip.clone();
        if cols.len() == self.width && rows.len() == self.height {
            self.pixels.fill(value);
            return;
        }
        for y in rows {
            let start = y.checked_mul(self.width);
            let span = start.and_then(|s| {
                let from = s.checked_add(cols.start)?;
                Some(from..s.checked_add(cols.end)?)
            });
            if let Some(row) = span.and_then(|r| self.pixels.get_mut(r)) {
                row.fill(value);
            }
        }
    }

    /// Fills `area` with a colour that changes down it: `paint_at`
    /// gets each pixel row's centre (y, in pixels).
    pub fn fill_rect_rows(
        &mut self,
        area: Area,
        paint_at: impl Fn(f64) -> Paint,
    ) {
        let (rows, cols) =
            (self.span_y(area.y0, area.y1), self.span_x(area.x0, area.x1));
        for y in rows {
            let centre = index_to_f64(y) + HALF;
            let paint = paint_at(centre);
            let cover_y = overlap(index_to_f64(y), area.y0, area.y1);
            for x in cols.clone() {
                let cover_x = overlap(index_to_f64(x), area.x0, area.x1);
                self.blend(x, y, paint, cover_x * cover_y);
            }
        }
    }

    /// Fills `area`, smoothing fractional edges.
    pub fn fill_rect(&mut self, area: Area, paint: Paint) {
        let (rows, cols) =
            (self.span_y(area.y0, area.y1), self.span_x(area.x0, area.x1));
        // With opaque paint, pixels the area covers completely just take
        // its colour (blending at full strength gives exactly that), so
        // they're written straight in: most of a solid bar. Only the
        // smoothed edges are blended.
        let full = within(
            f64_to_index(area.x0.ceil())..f64_to_index(area.x1.floor()),
            &cols,
        );
        let solid = (paint.alpha >= 1.0).then(|| pack(paint.color));
        let channel = |c: u8| f64::from(c) / 255.0;
        let ink = [
            channel(paint.color.r),
            channel(paint.color.g),
            channel(paint.color.b),
            1.0,
        ];
        // Translucent paint over a plain background gives the same
        // result pixel after pixel: the last blend is reused when the
        // pixel underneath and the strength match.
        let mut last: Option<(u32, u64, u32)> = None;
        for y in rows {
            let cover_y = overlap(index_to_f64(y), area.y0, area.y1);
            let fast = solid.filter(|_| cover_y >= 1.0);
            if let Some(value) = fast {
                self.fill_span(y, full.clone(), value);
            }
            for x in cols.clone() {
                if fast.is_some() && full.contains(&x) {
                    continue;
                }
                let cover_x = overlap(index_to_f64(x), area.x0, area.x1);
                let amount = unit(cover_x * cover_y * paint.alpha);
                if amount <= 0.0 {
                    continue;
                }
                let Some(pixel) = self.pixel_mut(x, y) else {
                    continue;
                };
                let key = amount.to_bits();
                *pixel = match last {
                    Some((under, k, out)) if under == *pixel && k == key => out,
                    _ => {
                        // Premultiplied, so see-through canvases keep
                        // their alpha.
                        let out = over(*pixel, ink, amount);
                        last = Some((*pixel, key, out));
                        out
                    }
                };
            }
        }
    }

    /// The pixel at (`x`, `y`), if it's on the canvas.
    fn pixel_mut(&mut self, x: usize, y: usize) -> Option<&mut u32> {
        let index = y.checked_mul(self.width)?.checked_add(x)?;
        self.pixels.get_mut(index)
    }

    /// Sets columns `cols` of row `y` to `value`.
    fn fill_span(
        &mut self,
        y: usize,
        cols: std::ops::Range<usize>,
        value: u32,
    ) {
        let start = y.checked_mul(self.width);
        let span = start.and_then(|s| {
            Some(s.checked_add(cols.start)?..s.checked_add(cols.end)?)
        });
        if let Some(row) = span.and_then(|r| self.pixels.get_mut(r)) {
            row.fill(value);
        }
    }

    /// Draws `area`'s outline, `weight` pixels wide, inside its edges
    /// (like a CSS border).
    pub fn stroke_rect(&mut self, area: Area, weight: f64, paint: Paint) {
        let Area { x0, y0, x1, y1 } = area;
        let inner_top = y0 + weight;
        let inner_bottom = y1 - weight;
        self.fill_rect(
            Area {
                x0,
                y0,
                x1,
                y1: inner_top,
            },
            paint,
        );
        self.fill_rect(
            Area {
                x0,
                y0: inner_bottom,
                x1,
                y1,
            },
            paint,
        );
        let sides = Area {
            x0,
            y0: inner_top,
            x1: x0 + weight,
            y1: inner_bottom,
        };
        self.fill_rect(sides, paint);
        self.fill_rect(
            Area {
                x0: x1 - weight,
                x1,
                ..sides
            },
            paint,
        );
    }

    /// Draws a ring arc centred on (`cx`, `cy`), starting at the top and
    /// running clockwise for `fraction` of a full turn (0.0 to 1.0), with
    /// square ends.
    pub fn arc(
        &mut self,
        (cx, cy): (f64, f64),
        radius: f64,
        weight: f64,
        fraction: f64,
        paint: Paint,
    ) {
        if fraction <= 0.0 {
            return;
        }
        let sweep = fraction.min(1.0) * TAU;
        let outer = radius + weight / 2.0 + 1.0;
        let inner = (radius - weight / 2.0 - 1.0).max(0.0);
        for y in self.span_y(cy - outer, cy + outer) {
            let dy = index_to_f64(y) + HALF - cy;
            // Only the band between the inner and outer circles.
            let half_outer = (outer * outer - dy * dy).max(0.0).sqrt();
            let half_inner = (inner * inner - dy * dy).max(0.0).sqrt();
            let left = self.span_x(cx - half_outer, cx - half_inner + 1.0);
            let right = self.span_x(cx + half_inner - 1.0, cx + half_outer);
            let right = right.start.max(left.end)..right.end;
            for x in left.chain(right) {
                let dx = index_to_f64(x) + HALF - cx;
                let distance = dx.hypot(dy);
                let radial =
                    unit(weight / 2.0 + HALF - (distance - radius).abs());
                if radial <= 0.0 {
                    continue;
                }
                let along = if sweep >= TAU {
                    1.0
                } else {
                    arc_coverage(dx.atan2(-dy).rem_euclid(TAU), sweep, distance)
                };
                self.blend(x, y, paint, radial * along);
            }
        }
    }

    /// Draws a line through `points`, `weight` pixels wide, with round
    /// joins and ends.
    pub fn polyline(
        &mut self,
        points: &[(f64, f64)],
        weight: f64,
        paint: Paint,
    ) {
        let reach = weight / 2.0 + 1.0;
        let Some(bounds) = bounds(points, reach) else {
            return;
        };
        let rows = self.span_y(bounds.y0, bounds.y1);
        let cols = self.span_x(bounds.x0, bounds.x1);
        // Coverage per pixel in the line's box. Each segment only visits
        // the pixels near it and keeps the highest coverage, so joins
        // aren't drawn twice.
        let box_w = cols.len();
        let cells = box_w.checked_mul(rows.len()).unwrap_or(0);
        let mut coverage = vec![0.0_f64; cells];
        let cell = |x: usize, y: usize| {
            let col = x.checked_sub(cols.start)?;
            y.checked_sub(rows.start)?
                .checked_mul(box_w)?
                .checked_add(col)
        };
        for pair in points.windows(2) {
            let [a, b] = pair else {
                continue;
            };
            let near_y =
                self.span_y(a.1.min(b.1) - reach, a.1.max(b.1) + reach);
            let near_x =
                self.span_x(a.0.min(b.0) - reach, a.0.max(b.0) + reach);
            for y in near_y {
                let py = index_to_f64(y) + HALF;
                for x in near_x.clone() {
                    let px = index_to_f64(x) + HALF;
                    let distance = segment_distance((px, py), *a, *b);
                    let cover = unit(weight / 2.0 + HALF - distance);
                    if let Some(slot) =
                        cell(x, y).and_then(|i| coverage.get_mut(i))
                    {
                        *slot = slot.max(cover);
                    }
                }
            }
        }
        for y in rows.clone() {
            for x in cols.clone() {
                let cover = cell(x, y).and_then(|i| coverage.get(i)).copied();
                if let Some(cover) = cover.filter(|c| *c > 0.0) {
                    self.blend(x, y, paint, cover);
                }
            }
        }
    }

    /// Draws a graph's line through `points` (sorted left to right),
    /// `weight` pixels wide, with round joins. Unlike
    /// [`Canvas::polyline`] it never visits the whole box around the
    /// line: each pixel column only looks at the segments passing
    /// through it, so a long, spiky graph stays cheap to redraw.
    pub fn graph_line(
        &mut self,
        points: &[(f64, f64)],
        weight: f64,
        paint: Paint,
    ) {
        self.graph_line_rows(points, weight, |_| paint);
    }

    /// [`Canvas::graph_line`] with a colour that depends on height:
    /// `paint_at` gets each pixel row's centre (y, in pixels) and is
    /// asked once per row.
    pub fn graph_line_rows(
        &mut self,
        points: &[(f64, f64)],
        weight: f64,
        paint_at: impl Fn(f64) -> Paint,
    ) {
        let reach = weight / 2.0 + 1.0;
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let rows = self.row_paints(points, reach, &paint_at);
        let mut start = 0_usize;
        for x in self.span_x(first.0 - reach, last.0 + reach) {
            let px = index_to_f64(x) + HALF;
            let (left, right) = (px - reach, px + reach);
            // Skip segments that end before this column.
            while let Some([_, b]) = pair_at(points, start) {
                if b.0 >= left {
                    break;
                }
                start = start.saturating_add(1);
            }
            // The segments touching this column, and their height range
            // within it.
            let mut end = start;
            let (mut top, mut bottom) = (f64::MAX, f64::MIN);
            while let Some([a, b]) = pair_at(points, end) {
                if a.0 > right {
                    break;
                }
                for edge in [a.0.max(left), b.0.min(right)] {
                    let y = height_on(a, b, edge);
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
                end = end.saturating_add(1);
            }
            if top > bottom {
                continue;
            }
            for y in self.span_y(top - reach, bottom + reach) {
                let py = index_to_f64(y) + HALF;
                let distance = (start..end)
                    .filter_map(|i| pair_at(points, i))
                    .map(|[a, b]| segment_distance((px, py), a, b))
                    .fold(f64::MAX, f64::min);
                let cover = unit(weight / 2.0 + HALF - distance);
                if cover > 0.0 {
                    let paint = rows.paint(y);
                    self.blend(x, y, paint, cover);
                }
            }
        }
    }

    /// Each pixel row's paint over the rows `points` (± `reach`) cover.
    fn row_paints(
        &self,
        points: &[(f64, f64)],
        reach: f64,
        paint_at: &impl Fn(f64) -> Paint,
    ) -> RowPaints {
        let top = points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let bottom = points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        let span = self.span_y(top - reach, bottom + reach);
        let table = span
            .clone()
            .map(|y| paint_at(index_to_f64(y) + HALF))
            .collect();
        RowPaints {
            first: span.start,
            paints: table,
        }
    }

    /// Fills between a line through `points` (sorted left to right) and
    /// the horizontal line `base`, smoothing the top edge.
    /// `paint_at` gets each pixel row's centre (y, in pixels) and is
    /// asked once per row, so the colour can depend on height.
    pub fn fill_under_rows(
        &mut self,
        points: &[(f64, f64)],
        base: f64,
        paint_at: impl Fn(f64) -> Paint,
    ) {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let mut edges: Vec<(f64, f64)> = points.to_vec();
        edges.push((last.0, base));
        let rows = self.row_paints(&edges, 0.0, &paint_at);
        for x in self.span_x(first.0, last.0) {
            let Some(top) = height_at(points, index_to_f64(x) + HALF) else {
                continue;
            };
            for y in self.span_y(top, base) {
                let cover = overlap(index_to_f64(y), top, base);
                let paint = rows.paint(y);
                self.blend(x, y, paint, cover);
            }
        }
    }

    /// Draws a dashed horizontal line centred on `y`.
    pub fn dashed_hline(
        &mut self,
        (x0, x1): (f64, f64),
        y: f64,
        weight: f64,
        (dash, gap): (f64, f64),
        paint: Paint,
    ) {
        if dash <= 0.0 {
            return;
        }
        let mut start = x0;
        while start < x1 {
            let area = Area {
                x0: start,
                y0: y - weight / 2.0,
                x1: (start + dash).min(x1),
                y1: y + weight / 2.0,
            };
            self.fill_rect(area, paint);
            start += dash + gap;
        }
    }

    /// Draws `image` scaled into a circle of `radius` around (`cx`,
    /// `cy`), with a smooth edge.
    pub fn image_circle(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        image: &Image,
    ) {
        self.image_rounded(centre, radius, radius, image);
    }

    /// Draws `image` scaled into a square `half` from `centre` to each
    /// side, with corners rounded to `corner` and smooth edges.
    pub fn image_rounded(
        &mut self,
        (cx, cy): (f64, f64),
        half: f64,
        corner: f64,
        image: &Image,
    ) {
        if half <= 0.0 || image.width == 0 || image.height == 0 {
            return;
        }
        let scale_x = index_to_f64(image.width) / (half * 2.0);
        let scale_y = index_to_f64(image.height) / (half * 2.0);
        for y in self.span_y(cy - half - 1.0, cy + half + 1.0) {
            let dy = index_to_f64(y) + HALF - cy;
            for x in self.span_x(cx - half - 1.0, cx + half + 1.0) {
                let dx = index_to_f64(x) + HALF - cx;
                let cover =
                    unit(HALF - rounded_distance((dx, dy), half, corner));
                if cover <= 0.0 {
                    continue;
                }
                let sample = bilinear(
                    image,
                    (dx + half) * scale_x,
                    (dy + half) * scale_y,
                );
                self.blend_premultiplied(x, y, sample, cover);
            }
        }
    }

    /// Draws `image` in a circle of `radius` around (`cx`, `cy`), turned
    /// clockwise by `angle` radians, with a smooth edge.
    pub fn image_turned(
        &mut self,
        (cx, cy): (f64, f64),
        radius: f64,
        angle: f64,
        image: &Image,
    ) {
        if radius <= 0.0 {
            return;
        }
        let (sin, cos) = angle.sin_cos();
        let scale_x = index_to_f64(image.width) / (radius * 2.0);
        let scale_y = index_to_f64(image.height) / (radius * 2.0);
        for y in self.span_y(cy - radius - 1.0, cy + radius + 1.0) {
            let dy = index_to_f64(y) + HALF - cy;
            for x in self.span_x(cx - radius - 1.0, cx + radius + 1.0) {
                let dx = index_to_f64(x) + HALF - cx;
                let cover = unit(radius + HALF - dx.hypot(dy));
                if cover <= 0.0 {
                    continue;
                }
                let across = dx * cos + dy * sin + radius;
                let down = dy * cos - dx * sin + radius;
                let sample = bilinear(image, across * scale_x, down * scale_y);
                self.blend_premultiplied(x, y, sample, cover);
            }
        }
    }

    /// Draws `image` stretched over `area` (whole pixels). Within a
    /// pixel of the same size it's copied as it is, which is far quicker.
    pub fn image_area(&mut self, area: Area, image: &Image) {
        let (width, height) = (area.x1 - area.x0, area.y1 - area.y0);
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let same = |pixels: f64, count: usize| {
            (pixels - index_to_f64(count)).abs() <= 1.0
        };
        if same(width, image.width) && same(height, image.height) {
            self.copy_image(area, image);
            return;
        }
        let scale_x = index_to_f64(image.width) / width;
        let scale_y = index_to_f64(image.height) / height;
        for y in self.span_y(area.y0, area.y1) {
            let from_y = (index_to_f64(y) + HALF - area.y0) * scale_y;
            for x in self.span_x(area.x0, area.x1) {
                let from_x = (index_to_f64(x) + HALF - area.x0) * scale_x;
                let sample = bilinear(image, from_x, from_y);
                self.blend_premultiplied(x, y, sample, 1.0);
            }
        }
    }

    /// Draws part of `image` stretched over `area` (whole pixels): the
    /// rows from `rows.0` to `rows.1`, as shares of its height, at
    /// `light` times their brightness (0 to 1).
    pub fn image_rows(
        &mut self,
        area: Area,
        image: &Image,
        rows: (f64, f64),
        light: f64,
    ) {
        let (width, height) = (area.x1 - area.x0, area.y1 - area.y0);
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let tall = index_to_f64(image.height);
        let scale_x = index_to_f64(image.width) / width;
        let scale_y = tall * (rows.1 - rows.0) / height;
        for y in self.span_y(area.y0, area.y1) {
            let down = (index_to_f64(y) + HALF - area.y0) * scale_y;
            let from_y = tall * rows.0 + down;
            for x in self.span_x(area.x0, area.x1) {
                let from_x = (index_to_f64(x) + HALF - area.x0) * scale_x;
                let [r, g, b, alpha] = bilinear(image, from_x, from_y);
                let rgba = [r * light, g * light, b * light, alpha];
                self.blend_premultiplied(x, y, rgba, 1.0);
            }
        }
    }

    /// Draws `image` at its own size from `area`'s top-left, up to its
    /// far edges.
    fn copy_image(&mut self, area: Area, image: &Image) {
        let (left, top) = (f64_to_index(area.x0), f64_to_index(area.y0));
        let columns = self.span_x(area.x0, area.x1);
        for y in self.span_y(area.y0, area.y1) {
            let start = y.saturating_sub(top).checked_mul(image.width);
            let row = start
                .and_then(|start| image.pixels.get(start..))
                .and_then(|rest| rest.get(..image.width))
                .unwrap_or_default();
            let skipped = columns.start.saturating_sub(left);
            for (x, &pixel) in columns.clone().zip(row.iter().skip(skipped)) {
                self.copy_pixel(x, y, pixel);
            }
        }
    }

    /// Lays a picture's `pixel` over pixel (`x`, `y`).
    fn copy_pixel(&mut self, x: usize, y: usize, pixel: u32) {
        match pixel >> ALPHA_SHIFT {
            0 => {}
            OPAQUE_ALPHA => {
                if let Some(under) = self.pixel_mut(x, y) {
                    *under = pixel;
                }
            }
            _ => {
                let [blue, green, red, alpha] = pixel.to_le_bytes();
                let rgba = [red, green, blue, alpha];
                let rgba = rgba.map(|c| f64::from(c) / 255.0);
                self.blend_premultiplied(x, y, rgba, 1.0);
            }
        }
    }

    /// Draws `image` as wide as `area` (whole pixels) and made to fit its
    /// height: the rows from `grows.0` to `grows.1`, as shares of the
    /// image's height, are repeated or left out as needed. Best at the
    /// image's own width, as pixels are copied, not mixed.
    pub fn image_grown(
        &mut self,
        area: Area,
        image: &Image,
        grows: (f64, f64),
    ) {
        let width = area.x1 - area.x0;
        if width <= 0.0 {
            return;
        }
        let wide = index_to_f64(image.width);
        let same = (width - wide).abs() <= 1.0;
        let scale = if same { 1.0 } else { wide / width };
        let tall = index_to_f64(image.height);
        // Whole rows, so that nothing between them is lost.
        let from = (tall * grows.0).round();
        let to = (tall * grows.1).round().max(from + 1.0);
        let height = (area.y1 - area.y0) * scale;
        let columns = self.span_x(area.x0, area.x1);
        for y in self.span_y(area.y0, area.y1) {
            let down = (index_to_f64(y) + HALF - area.y0) * scale;
            let up = height - down;
            let row = if up < tall - to {
                tall - up
            } else if down < from {
                down
            } else {
                from + (down - from) % (to - from)
            };
            let start = f64_to_index(row).checked_mul(image.width);
            let row = start
                .and_then(|start| image.pixels.get(start..))
                .and_then(|rest| rest.get(..image.width))
                .unwrap_or_default();
            for x in columns.clone() {
                let across = (index_to_f64(x) + HALF - area.x0) * scale;
                if let Some(&pixel) = row.get(f64_to_index(across)) {
                    self.copy_pixel(x, y, pixel);
                }
            }
        }
    }

    /// Fills an equilateral triangle pointing right, each side `inner`
    /// from `centre`, with smooth edges.
    pub fn play_mark(
        &mut self,
        (cx, cy): (f64, f64),
        inner: f64,
        paint: Paint,
    ) {
        // The slanted sides' normals are 60 degrees off the axis.
        const NORMAL: (f64, f64) = (0.5, 0.866_025);
        // The corners are twice as far out as the sides.
        let reach = inner * 2.0 + 1.0;
        for y in self.span_y(cy - reach, cy + reach) {
            let dy = (index_to_f64(y) + HALF - cy).abs();
            for x in self.span_x(cx - reach, cx + reach) {
                let dx = index_to_f64(x) + HALF - cx;
                let out = (-dx).max(dx * NORMAL.0 + dy * NORMAL.1) - inner;
                let cover = unit(HALF - out);
                if cover > 0.0 {
                    self.blend(x, y, paint, cover);
                }
            }
        }
    }

    /// Fills the shape with these corners, with smooth edges.
    pub fn polygon(&mut self, corners: &[(f64, f64)], paint: Paint) {
        /// Lines each pixel row is measured along.
        const LINES: u32 = 4;
        let Some(bounds) = bounds(corners, 0.0) else {
            return;
        };
        let cols = self.span_x(bounds.x0, bounds.x1);
        let mut coverage = vec![0.0_f64; cols.len()];
        for y in self.span_y(bounds.y0, bounds.y1) {
            coverage.fill(0.0);
            for line in 0..LINES {
                let down = (f64::from(line) + HALF) / f64::from(LINES);
                let edges = crossings(corners, index_to_f64(y) + down);
                for &[from, to] in edges.as_chunks().0 {
                    for (x, cover) in cols.clone().zip(&mut coverage) {
                        let left = index_to_f64(x);
                        let inside = to.min(left + 1.0) - from.max(left);
                        *cover += inside.max(0.0) / f64::from(LINES);
                    }
                }
            }
            for (x, cover) in cols.clone().zip(&coverage) {
                if *cover > 0.0 {
                    self.blend(x, y, paint, *cover);
                }
            }
        }
    }

    /// Fills a square `half` from `centre` to each side, corners rounded
    /// to `corner`.
    pub fn fill_rounded(
        &mut self,
        (cx, cy): (f64, f64),
        half: f64,
        corner: f64,
        paint: Paint,
    ) {
        for y in self.span_y(cy - half - 1.0, cy + half + 1.0) {
            let dy = index_to_f64(y) + HALF - cy;
            for x in self.span_x(cx - half - 1.0, cx + half + 1.0) {
                let dx = index_to_f64(x) + HALF - cx;
                let cover =
                    unit(HALF - rounded_distance((dx, dy), half, corner));
                if cover > 0.0 {
                    self.blend(x, y, paint, cover);
                }
            }
        }
    }

    /// Lays a premultiplied (r, g, b, a) colour, each 0.0 to 1.0, over
    /// pixel (`x`, `y`) at `coverage`, if that pixel is inside the clip.
    pub fn cover(&mut self, x: usize, y: usize, rgba: [f64; 4], coverage: f64) {
        if self.clip.0.contains(&x) && self.clip.1.contains(&y) {
            self.blend_premultiplied(x, y, rgba, unit(coverage));
        }
    }

    /// Mixes a premultiplied (r, g, b, a) colour into pixel (`x`, `y`) at
    /// `coverage`.
    fn blend_premultiplied(
        &mut self,
        x: usize,
        y: usize,
        rgba: [f64; 4],
        coverage: f64,
    ) {
        let index =
            y.checked_mul(self.width).and_then(|row| row.checked_add(x));
        let Some(pixel) = index.and_then(|i| self.pixels.get_mut(i)) else {
            return;
        };
        *pixel = over(*pixel, rgba, coverage);
    }

    /// Whether any of `area` (pixels) is inside the clip, so a caller
    /// can skip work that a clipped repaint wouldn't show.
    pub fn touches(&self, area: Area) -> bool {
        !self.span_x(area.x0, area.x1).is_empty()
            && !self.span_y(area.y0, area.y1).is_empty()
    }

    /// Pixel columns that `x0..x1` touches, clipped to the canvas.
    fn span_x(&self, x0: f64, x1: f64) -> std::ops::Range<usize> {
        within(clip_span(x0, x1, self.width), &self.clip.0)
    }

    /// Pixel rows that `y0..y1` touches, clipped to the canvas.
    fn span_y(&self, y0: f64, y1: f64) -> std::ops::Range<usize> {
        within(clip_span(y0, y1, self.height), &self.clip.1)
    }

    /// Mixes `paint` into pixel (`x`, `y`) at `coverage` (0.0 to 1.0).
    fn blend(&mut self, x: usize, y: usize, paint: Paint, coverage: f64) {
        let amount = unit(coverage * paint.alpha);
        if amount <= 0.0 {
            return;
        }
        let index =
            y.checked_mul(self.width).and_then(|row| row.checked_add(x));
        if let Some(pixel) = index.and_then(|i| self.pixels.get_mut(i)) {
            let channel = |c: u8| f64::from(c) / 255.0;
            let Rgb { r, g, b } = paint.color;
            let solid = [channel(r), channel(g), channel(b), 1.0];
            *pixel = over(*pixel, solid, amount);
        }
    }
}

/// `top` over `bottom` at `amount` (0.0 = all bottom, 1.0 = all top).
pub fn mix(top: Rgb, bottom: Rgb, amount: f64) -> Rgb {
    let channel = |t: u8, b: u8| {
        let (t, b) = (f64::from(t), f64::from(b));
        unit_to_u8((b + (t - b) * amount) / 255.0)
    };
    Rgb {
        r: channel(top.r, bottom.r),
        g: channel(top.g, bottom.g),
        b: channel(top.b, bottom.b),
    }
}

/// A fully see-through pixel.
const TRANSPARENT: u32 = 0;
/// A fully opaque pixel's alpha.
const OPAQUE: u8 = 255;

/// A colour as an opaque DIB pixel.
fn pack(color: Rgb) -> u32 {
    u32::from_le_bytes([color.b, color.g, color.r, OPAQUE])
}

/// A premultiplied (r, g, b, a) colour, each 0..=1, laid over `pixel`
/// at `coverage`.
fn over(pixel: u32, [red, green, blue, alpha]: [f64; 4], coverage: f64) -> u32 {
    let keep = 1.0 - alpha * coverage;
    let [old_b, old_g, old_r, old_a] = pixel.to_le_bytes();
    let channel = |src: f64, dst: u8| {
        unit_to_u8(src * coverage + f64::from(dst) / 255.0 * keep)
    };
    u32::from_le_bytes([
        channel(blue, old_b),
        channel(green, old_g),
        channel(red, old_r),
        channel(alpha, old_a),
    ])
}

/// A DIB pixel as a colour, ignoring its alpha.
#[cfg(test)]
fn unpack(pixel: u32) -> Rgb {
    let [b, g, r, _] = pixel.to_le_bytes();
    Rgb { r, g, b }
}

/// Clamps to 0.0..=1.0.
fn unit(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

/// How much of the pixel row/column starting at `cell` lies inside
/// `start..end`.
fn overlap(cell: f64, start: f64, end: f64) -> f64 {
    unit(end.min(cell + 1.0) - start.max(cell))
}

/// How much of a pixel at `angle` (radians clockwise from the top) and
/// `distance` from the centre lies inside an arc of `sweep` radians,
/// measured along the arc so the square ends are smooth.
fn arc_coverage(angle: f64, sweep: f64, distance: f64) -> f64 {
    if angle <= sweep {
        unit(angle.min(sweep - angle) * distance + HALF)
    } else {
        let outside = (angle - sweep).min(TAU - angle) * distance;
        unit(HALF - outside)
    }
}

/// Signed distance from `(dx, dy)` (relative to the centre) to the edge
/// of a rounded square `half` to each side with corner radius `corner`:
/// negative inside.
fn rounded_distance((dx, dy): (f64, f64), half: f64, corner: f64) -> f64 {
    let corner = corner.clamp(0.0, half);
    let qx = dx.abs() - (half - corner);
    let qy = dy.abs() - (half - corner);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - corner
}

/// `image` sampled at (`x`, `y`) in its own pixels, blending the four
/// nearest pixels.
fn bilinear(image: &Image, x: f64, y: f64) -> [f64; 4] {
    let (x, y) = (x - HALF, y - HALF);
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (x0, y0) = (f64_to_index(fx), f64_to_index(fy));
    let x1 = x0.saturating_add(1).min(image.width.saturating_sub(1));
    let y1 = y0.saturating_add(1).min(image.height.saturating_sub(1));
    let corners = [
        (image.pixel(x0, y0), (1.0 - tx) * (1.0 - ty)),
        (image.pixel(x1, y0), tx * (1.0 - ty)),
        (image.pixel(x0, y1), (1.0 - tx) * ty),
        (image.pixel(x1, y1), tx * ty),
    ];
    let mut out = [0.0; 4];
    for (pixel, weight) in corners {
        for (sum, channel) in out.iter_mut().zip(pixel) {
            *sum += channel * weight;
        }
    }
    out
}

/// Paints worked out once per pixel row.
struct RowPaints {
    /// The row of the first paint.
    first: usize,
    /// One paint per row from `first`.
    paints: Vec<Paint>,
}

impl RowPaints {
    /// Row `y`'s paint (the nearest known one outside the range).
    fn paint(&self, y: usize) -> Paint {
        let index = y.saturating_sub(self.first);
        self.paints
            .get(index)
            .or_else(|| self.paints.last())
            .copied()
            .unwrap_or(Paint {
                color: Rgb {
                    r: 255,
                    g: 255,
                    b: 255,
                },
                alpha: 0.0,
            })
    }
}

/// The segment from `points[index]` to the next point, if both exist.
fn pair_at(points: &[(f64, f64)], index: usize) -> Option<[(f64, f64); 2]> {
    let pair = points.get(index..index.checked_add(2)?)?;
    <[(f64, f64); 2]>::try_from(pair).ok()
}

/// The height of the segment `a`-`b` at `x` (clamped to its ends).
fn height_on(a: (f64, f64), b: (f64, f64), x: f64) -> f64 {
    let span = b.0 - a.0;
    if span.abs() <= f64::EPSILON {
        return a.1;
    }
    let t = ((x - a.0) / span).clamp(0.0, 1.0);
    a.1 + (b.1 - a.1) * t
}

/// Distance from `p` to the segment `a`-`b`.
fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq > 0.0 {
        unit(((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_sq)
    } else {
        0.0
    };
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

/// The y of a left-to-right line through `points` at `x`, or `None`
/// outside it.
fn height_at(points: &[(f64, f64)], x: f64) -> Option<f64> {
    points.windows(2).find_map(|pair| match pair {
        [a, b] if a.0 <= x && x <= b.0 => {
            let span = b.0 - a.0;
            let t = if span > 0.0 { (x - a.0) / span } else { 0.0 };
            Some(a.1 + (b.1 - a.1) * t)
        }
        _ => None,
    })
}

/// The box around `points`, grown by `margin`.
fn bounds(points: &[(f64, f64)], margin: f64) -> Option<Area> {
    let first = points.first()?;
    let start = Area {
        x0: first.0,
        y0: first.1,
        x1: first.0,
        y1: first.1,
    };
    let area = points.iter().fold(start, |a, &(x, y)| Area {
        x0: a.x0.min(x),
        y0: a.y0.min(y),
        x1: a.x1.max(x),
        y1: a.y1.max(y),
    });
    Some(Area {
        x0: area.x0 - margin,
        y0: area.y0 - margin,
        x1: area.x1 + margin,
        y1: area.y1 + margin,
    })
}

/// Where the outline through `corners` crosses the height `y`, from left
/// to right. There's always an even number: in, out, in, out.
fn crossings(corners: &[(f64, f64)], y: f64) -> Vec<f64> {
    let next = corners.iter().cycle().skip(1);
    let mut found: Vec<f64> = corners
        .iter()
        .zip(next)
        .filter(|(a, b)| (a.1 <= y) != (b.1 <= y))
        .map(|(a, b)| a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1))
        .collect();
    found.sort_by(f64::total_cmp);
    found
}

/// Whole pixels touched by `start..end`, clipped to `0..limit`.
fn clip_span(start: f64, end: f64, limit: usize) -> std::ops::Range<usize> {
    let first = f64_to_index(start.floor()).min(limit);
    let last = f64_to_index(end.ceil()).min(limit);
    first..last.max(first)
}

/// The part of `span` inside `clip` (empty if none).
fn within(
    span: std::ops::Range<usize>,
    clip: &std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    let start = span.start.max(clip.start);
    start..span.end.min(clip.end).max(start)
}

/// A pixel index as `f64`.
fn index_to_f64(index: usize) -> f64 {
    u32::try_from(index).map_or(f64::MAX, f64::from)
}

/// A non-negative pixel position as an index; negatives become 0.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=u32::MAX first, so the cast is exact"
)]
fn f64_to_index(value: f64) -> usize {
    value.clamp(0.0, f64::from(u32::MAX)) as usize
}

/// 0.0..=1.0 as a colour channel.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped and rounded to 0..=255 first, so the cast is exact"
)]
fn unit_to_u8(value: f64) -> u8 {
    (unit(value) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::{Area, Canvas, Paint, mix, unpack};
    use crate::color::Rgb;

    /// `fill_rect` as it was before its fast path: every pixel blended.
    fn fill_rect_reference(
        pixels: &mut [u32],
        width: usize,
        area: Area,
        paint: Paint,
    ) {
        for (i, pixel) in pixels.iter_mut().enumerate() {
            let (x, y) =
                (i.checked_rem(width).unwrap(), i.checked_div(width).unwrap());
            let cover = |cell: usize, start: f64, end: f64| {
                let cell = f64::from(u32::try_from(cell).unwrap());
                (end.min(cell + 1.0) - start.max(cell)).clamp(0.0, 1.0)
            };
            let amount = (cover(x, area.x0, area.x1)
                * cover(y, area.y0, area.y1)
                * paint.alpha)
                .clamp(0.0, 1.0);
            if amount > 0.0 {
                *pixel = super::pack(mix(paint.color, unpack(*pixel), amount));
            }
        }
    }

    #[test]
    fn fast_fills_match_blended_fills() {
        let background = super::pack(Rgb {
            r: 30,
            g: 60,
            b: 90,
        });
        let areas = [
            (1.0, 1.0, 9.0, 7.0),
            (0.3, 0.6, 8.7, 9.2),
            (2.5, -3.0, 3.4, 12.0),
            (-4.0, 4.25, 20.0, 4.75),
            (6.9, 2.0, 6.95, 9.0),
        ];
        for alpha in [1.0, 0.5] {
            for (x0, y0, x1, y1) in areas {
                let area = Area { x0, y0, x1, y1 };
                let paint = Paint {
                    color: Rgb {
                        r: 200,
                        g: 120,
                        b: 10,
                    },
                    alpha,
                };
                let mut expected = vec![background; 100];
                fill_rect_reference(&mut expected, 10, area, paint);
                let mut pixels = vec![background; 100];
                Canvas::new(10, 10, &mut pixels)
                    .unwrap()
                    .fill_rect(area, paint);
                assert_eq!(pixels, expected, "{area:?} at alpha {alpha}");
                // And inside a clip.
                let mut clipped = vec![background; 100];
                let mut canvas = Canvas::new(10, 10, &mut clipped).unwrap();
                canvas.set_clip(3..6, 2..8);
                canvas.fill_rect(area, paint);
                for (i, (got, want)) in
                    clipped.iter().zip(&expected).enumerate()
                {
                    let (x, y) = (
                        i.checked_rem(10).unwrap(),
                        i.checked_div(10).unwrap(),
                    );
                    let inside = (3..6).contains(&x) && (2..8).contains(&y);
                    let want = if inside { *want } else { background };
                    assert_eq!(*got, want, "({x}, {y}) of {area:?}");
                }
            }
        }
    }

    #[test]
    fn knows_what_the_clip_touches() {
        let mut pixels = vec![0_u32; 100];
        let mut canvas = Canvas::new(10, 10, &mut pixels).unwrap();
        let area = |x0, y0, x1, y1| Area { x0, y0, x1, y1 };
        assert!(canvas.touches(area(2.0, 2.0, 4.0, 4.0)));
        canvas.set_clip(5..8, 5..8);
        assert!(!canvas.touches(area(2.0, 2.0, 4.0, 4.0)));
        assert!(!canvas.touches(area(2.0, 6.0, 4.9, 7.0)));
        // Any part of a pixel counts: smoothed edges reach it.
        assert!(canvas.touches(area(2.0, 6.0, 5.1, 7.0)));
        assert!(!canvas.touches(area(20.0, 20.0, 30.0, 30.0)));
    }

    #[test]
    fn graph_line_matches_polyline() {
        let points = [(1.0, 18.0), (6.0, 3.0), (9.0, 15.0), (18.0, 10.0)];
        let paint = Paint {
            color: WHITE,
            alpha: 1.0,
        };
        let mut a = vec![0_u32; 400];
        let mut b = vec![0_u32; 400];
        Canvas::new(20, 20, &mut a)
            .unwrap()
            .polyline(&points, 1.5, paint);
        Canvas::new(20, 20, &mut b)
            .unwrap()
            .graph_line(&points, 1.5, paint);
        assert_eq!(a, b);
    }

    #[test]
    fn clip_limits_drawing() {
        let mut pixels = vec![0_u32; 16];
        let mut canvas = Canvas::new(4, 4, &mut pixels).unwrap();
        canvas.set_clip(1..3, 1..2);
        canvas.fill(WHITE);
        let area = Area {
            x0: 0.0,
            y0: 0.0,
            x1: 4.0,
            y1: 4.0,
        };
        canvas.fill_rect(
            area,
            Paint {
                color: WHITE,
                alpha: 1.0,
            },
        );
        let lit: Vec<usize> = (0..16).filter(|&i| pixels[i] != 0).collect();
        assert_eq!(lit, vec![5, 6]);
    }

    const WHITE: Rgb = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    const SOLID: Paint = Paint {
        color: WHITE,
        alpha: 1.0,
    };

    fn pixel(canvas: &Canvas<'_>, x: usize, y: usize) -> u8 {
        let row = canvas.pixels.chunks_exact(canvas.width).nth(y).unwrap();
        unpack(row[x]).r
    }

    #[test]
    fn cleared_canvas_keeps_coverage_as_alpha() {
        let mut buffer = vec![0; 3];
        let mut canvas = Canvas::new(3, 1, &mut buffer).unwrap();
        canvas.fill(WHITE);
        canvas.clear();
        let area = Area {
            x0: 0.5,
            y0: 0.0,
            x1: 2.0,
            y1: 1.0,
        };
        canvas.fill_rect(area, SOLID);
        // Half covered: half the colour and half opaque (premultiplied).
        assert_eq!(buffer[0], 0x8080_8080);
        assert_eq!(buffer[1], 0xFFFF_FFFF);
        assert_eq!(buffer[2], 0);
    }

    #[test]
    fn filled_canvas_stays_opaque() {
        let mut buffer = vec![0; 1];
        let mut canvas = Canvas::new(1, 1, &mut buffer).unwrap();
        canvas.fill(Rgb::BLACK);
        let paint = Paint {
            color: WHITE,
            alpha: 0.5,
        };
        canvas.fill_rect(
            Area {
                x0: 0.0,
                y0: 0.0,
                x1: 1.0,
                y1: 1.0,
            },
            paint,
        );
        assert_eq!(buffer[0], 0xFF80_8080);
    }

    #[test]
    fn mixes_colours() {
        let grey = mix(WHITE, Rgb::BLACK, 0.5);
        assert_eq!((grey.r, grey.g, grey.b), (128, 128, 128));
    }

    #[test]
    fn fills_with_smooth_edges() {
        let mut buffer = vec![0; 4];
        let mut canvas = Canvas::new(4, 1, &mut buffer).unwrap();
        canvas.fill_rect(
            Area {
                x0: 0.5,
                y0: 0.0,
                x1: 2.0,
                y1: 1.0,
            },
            SOLID,
        );
        assert_eq!(pixel(&canvas, 0, 0), 128); // half covered
        assert_eq!(pixel(&canvas, 1, 0), 255);
        assert_eq!(pixel(&canvas, 2, 0), 0);
    }

    #[test]
    fn half_alpha_blends() {
        let mut buffer = vec![0; 1];
        let mut canvas = Canvas::new(1, 1, &mut buffer).unwrap();
        let paint = Paint {
            color: WHITE,
            alpha: 0.5,
        };
        canvas.fill_rect(
            Area {
                x0: 0.0,
                y0: 0.0,
                x1: 1.0,
                y1: 1.0,
            },
            paint,
        );
        assert_eq!(pixel(&canvas, 0, 0), 128);
    }

    #[test]
    fn quarter_arc_covers_top_right_only() {
        let mut buffer = vec![0; 1600];
        let mut canvas = Canvas::new(40, 40, &mut buffer).unwrap();
        canvas.arc((20.0, 20.0), 15.0, 2.0, 0.25, SOLID);
        assert_eq!(pixel(&canvas, 20, 5), 255, "top");
        assert_eq!(pixel(&canvas, 34, 19), 255, "right");
        assert_eq!(pixel(&canvas, 20, 34), 0, "bottom");
        assert_eq!(pixel(&canvas, 5, 19), 0, "left");
        assert_eq!(pixel(&canvas, 20, 20), 0, "centre");
    }

    #[test]
    fn full_arc_is_a_ring() {
        let mut buffer = vec![0; 1600];
        let mut canvas = Canvas::new(40, 40, &mut buffer).unwrap();
        canvas.arc((20.0, 20.0), 15.0, 2.0, 1.0, SOLID);
        assert_eq!(pixel(&canvas, 5, 19), 255, "left");
        assert_eq!(pixel(&canvas, 20, 34), 255, "bottom");
    }

    #[test]
    fn polyline_and_fill_under() {
        let mut buffer = vec![0; 100];
        let mut canvas = Canvas::new(10, 10, &mut buffer).unwrap();
        let line = [(0.0, 2.5), (10.0, 2.5)];
        canvas.polyline(&line, 1.0, SOLID);
        assert_eq!(pixel(&canvas, 5, 2), 255);
        assert_eq!(pixel(&canvas, 5, 5), 0);
        canvas.fill_under_rows(&line, 8.0, |_| SOLID);
        assert_eq!(pixel(&canvas, 5, 5), 255);
        assert_eq!(pixel(&canvas, 5, 9), 0);
    }

    #[test]
    fn fills_polygons() {
        let mut buffer = vec![0; 100];
        let mut canvas = Canvas::new(10, 10, &mut buffer).unwrap();
        // A U: the gap in the middle stays empty.
        let corners = [
            (1.0, 1.0),
            (3.0, 1.0),
            (3.0, 6.0),
            (6.0, 6.0),
            (6.0, 1.0),
            (8.5, 1.0),
            (8.5, 9.0),
            (1.0, 9.0),
        ];
        canvas.polygon(&corners, SOLID);
        assert_eq!(pixel(&canvas, 1, 1), 255);
        assert_eq!(pixel(&canvas, 4, 3), 0, "the gap");
        assert_eq!(pixel(&canvas, 4, 7), 255);
        assert_eq!(pixel(&canvas, 0, 5), 0);
        assert!((120..=135).contains(&pixel(&canvas, 8, 5)), "half");
        canvas.polygon(&[], SOLID);
    }

    #[test]
    fn stroke_leaves_inside_empty() {
        let mut buffer = vec![0; 100];
        let mut canvas = Canvas::new(10, 10, &mut buffer).unwrap();
        let area = Area {
            x0: 0.0,
            y0: 0.0,
            x1: 10.0,
            y1: 10.0,
        };
        canvas.stroke_rect(area, 1.0, SOLID);
        assert_eq!(pixel(&canvas, 0, 5), 255);
        assert_eq!(pixel(&canvas, 9, 5), 255);
        assert_eq!(pixel(&canvas, 5, 0), 255);
        assert_eq!(pixel(&canvas, 5, 5), 0);
    }

    #[test]
    fn copies_images_of_the_same_size() {
        let image = crate::image::Image {
            width: 3,
            height: 2,
            pixels: vec![
                0xFF10_2030,
                0,
                0x8000_0080,
                0xFF40_5060,
                0xFF70_8090,
                0,
            ],
        };
        let mut pixels = vec![0_u32; 20];
        let mut canvas = Canvas::new(5, 4, &mut pixels).unwrap();
        canvas.fill(Rgb::BLACK);
        // The clip starts inside the picture.
        canvas.set_clip(2..5, 0..4);
        let area = Area {
            x0: 1.0,
            y0: 1.0,
            x1: 4.0,
            y1: 3.0,
        };
        canvas.image_area(area, &image);
        let rgb = |i: usize| pixels[i] & 0xFF_FFFF;
        assert_eq!((rgb(6), rgb(7), rgb(8)), (0, 0, 0x80));
        assert_eq!((rgb(11), rgb(12), rgb(13)), (0, 0x70_8090, 0));
    }

    #[test]
    fn draws_images_in_circles() {
        let image = crate::image::Image {
            width: 2,
            height: 2,
            pixels: vec![0xFFFF_FFFF; 4],
        };
        let mut buffer = vec![0; 400];
        let mut canvas = Canvas::new(20, 20, &mut buffer).unwrap();
        canvas.image_circle((10.0, 10.0), 8.0, &image);
        assert_eq!(pixel(&canvas, 10, 10), 255, "centre");
        assert_eq!(pixel(&canvas, 0, 0), 0, "outside the circle");
    }

    #[test]
    fn rejects_small_buffers() {
        let mut buffer = vec![0; 3];
        assert!(Canvas::new(2, 2, &mut buffer).is_none());
    }

    #[test]
    fn drawing_off_canvas_is_clipped() {
        let mut buffer = vec![0; 16];
        let mut canvas = Canvas::new(4, 4, &mut buffer).unwrap();
        canvas.arc((-50.0, -50.0), 10.0, 2.0, 1.0, SOLID);
        canvas.polyline(&[(-5.0, -5.0), (100.0, 100.0)], 1.0, SOLID);
        assert_eq!(pixel(&canvas, 0, 0), 255);
    }
}
