//! GDI painting: the background colour plus the widgets a layout places
//! on this monitor. Each widget's shapes are drawn by the software
//! [`Canvas`] straight into a DIB section sized to that widget; GDI draws
//! the text on top and copies it to the window. No buffer is ever the
//! size of the monitor, which is what made Direct2D cost ~100 MB in
//! milestone 1.
//!
//! With a transparent background or a picture, the widgets are *layered*
//! instead: each is drawn see-through around its shapes (text is drawn
//! white on black into a small mask, then blended in by its coverage)
//! and handed to its own [`LayerWindow`]. The surface itself then only
//! shows the background colour, painted once, or nothing at all when
//! it's transparent (the picture has a window of its own).

use windows::Win32::Foundation::{COLORREF, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint,
    BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreateRectRgn, CreateSolidBrush,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint,
    ExcludeClipRect, FONT_QUALITY, FillRect, GdiFlush, GetDC, GetRegionData,
    GetTextExtentPoint32W, GetTextMetricsW, GetUpdateRgn, HBITMAP, HBRUSH, HDC,
    HFONT, HGDIOBJ, HRGN, IntersectClipRect, NULLREGION, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, RGN_ERROR, RGNDATA, RGNDATAHEADER, ReleaseDC, RestoreDC,
    SRCCOPY, SaveDC, SelectObject, SetBkMode, SetTextAlign, SetTextColor,
    TA_BASELINE, TA_CENTER, TA_LEFT, TA_RIGHT, TEXT_ALIGN_OPTIONS, TEXTMETRICW,
    TRANSPARENT, TextOutW,
};
use windows::core::w;

use super::layer::LayerWindow;
use super::{struct_size, to_rect, to_win32_rect};
use crate::backdrop::{Backdrop, Background};
use crate::canvas::{Area, Canvas};
use crate::color::Rgb;
use crate::config::{Layout, Placement};
use crate::geometry::{Point, Rect, join_slices};
use crate::widgets::{
    Action, Align, Colors, Dashboard, Face, Hit, Hold, Knob, Label, Prop,
    UNITS_PER_HEIGHT, Widget,
};

/// Smallest pixels-per-unit, so text stays readable on small monitors
/// (8-unit text would be under 8 pixels below 1000 pixels tall).
const MIN_SCALE: f64 = 1.0;
/// Normal font weight.
const FONT_WEIGHT_NORMAL: i32 = 400;
/// A bold font.
const FONT_WEIGHT_BOLD: i32 = 700;
/// Fonts kept per surface; sizes beyond this are recreated as needed.
const MAX_FONTS: usize = 8;
/// Bits per pixel of the widget buffers.
const BITS_PER_PIXEL: u16 = 32;
/// How far a label's glyphs reach above its baseline, and below it, as
/// shares of its size: enough to tell whether it touches a repainted
/// area.
const LABEL_REACH: (f64, f64) = (1.0, 0.4);
/// Drawn texts kept per surface: a panel's labels and a few titles, a few
/// kilobytes each.
const MAX_DRAWN: usize = 48;
/// `SaveDC`'s "most recent" index for `RestoreDC`.
const LAST_SAVED_DC: i32 = -1;
/// White, for text drawn into a mask.
const MASK_INK: Rgb = Rgb {
    r: 0xFF,
    g: 0xFF,
    b: 0xFF,
};
/// Room around text in its mask, as a share of its size, for glyphs
/// that reach past their advance.
const MASK_PAD: f64 = 0.25;
/// The mask's starting size in pixels; it grows for longer text.
const MASK_MIN: (i32, i32) = (256, 64);
/// A pixel's colour bits, without its alpha.
const COLOR_BITS: u32 = 0x00FF_FFFF;

/// Where a surface is: its monitor and the part the taskbar leaves free
/// (both in client pixels), and its top-left inside its parent window.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// The whole monitor.
    pub bounds: Rect,
    /// The work area.
    pub work: Rect,
    /// The surface's position in its parent.
    pub origin: Point,
}

/// Paints one surface.
pub struct Painter {
    /// The background colour (black when transparent, for text
    /// opacity; nothing is filled with it then).
    background_color: Rgb,
    /// Background brush, deleted on drop.
    background: HBRUSH,
    /// Pixels per design unit on this monitor.
    scale: f64,
    /// The whole monitor, in client pixels.
    bounds: Rect,
    /// The part the taskbar leaves free, in client pixels.
    work: Rect,
    /// The placed widgets, drawn in order.
    slots: Vec<Slot>,
    /// Fonts by pixel size, shared by the widgets.
    fonts: Fonts,
    /// Whether the widgets have windows of their own.
    layered: bool,
    /// Where the surface's top-left is inside its parent, for placing
    /// the widgets' windows (which share that parent).
    origin: Point,
    /// The layered background colour still needs painting. Once
    /// painted, the window keeps it.
    backdrop_pending: bool,
}

/// One placed widget.
struct Slot {
    /// What and where.
    placement: Placement,
    /// Its pixels, kept between paints and recreated only when its size
    /// changes.
    buffer: Option<DibBuffer>,
    /// Where it was last drawn, so a move repaints the old area too.
    last: Option<Rect>,
    /// Its clickable areas from the last paint.
    hits: Vec<Hit>,
    /// Its own window, when the widgets are layered.
    layer: Option<LayerWindow>,
    /// Another program's window covers all of it, so it isn't drawn.
    hidden: bool,
}

impl Painter {
    /// Creates a painter for a monitor at `place`, drawing `layout`'s
    /// widgets (none if `None`) over `backdrop`. When the backdrop is
    /// [layered](Backdrop::layered), give it the widgets' windows with
    /// [`Painter::attach_layers`] before it paints.
    ///
    /// # Errors
    ///
    /// When the background brush can't be created.
    pub fn new(
        backdrop: &Backdrop,
        place: Place,
        layout: Option<&Layout>,
    ) -> windows::core::Result<Self> {
        let layered = backdrop.layered();
        let (background, fill) = match backdrop.background {
            Background::Color(color) => (color, true),
            Background::Transparent => (Rgb::BLACK, false),
        };
        // SAFETY: takes a plain colour value.
        let brush = unsafe { CreateSolidBrush(colorref(background)) };
        if brush.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        let size = layout.map_or(1.0, |l| l.size);
        let slots = layout
            .map(|l| l.widgets.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|&placement| Slot {
                placement,
                buffer: None,
                last: None,
                hits: Vec::new(),
                layer: None,
                hidden: false,
            })
            .collect();
        let quality = if layered {
            ANTIALIASED_QUALITY
        } else {
            CLEARTYPE_QUALITY
        };
        Ok(Self {
            background_color: background,
            background: brush,
            scale: monitor_scale(place.bounds.height()) * size,
            bounds: place.bounds,
            work: place.work,
            slots,
            fonts: Fonts::new(quality),
            layered,
            origin: place.origin,
            backdrop_pending: layered && fill,
        })
    }

    /// Takes the monitor's new work area (client pixels), after an app
    /// bar or the taskbar took or gave back room. Returns whether it
    /// changed; the widgets move on their next paint.
    pub fn set_work(&mut self, work: Rect) -> bool {
        let changed = self.work != work;
        self.work = work;
        changed
    }

    /// Pixels per unit inside the widget at `placement`.
    fn scale_of(&self, placement: Placement) -> f64 {
        self.scale * placement.size
    }

    /// How many widgets this monitor shows.
    pub fn widget_count(&self) -> usize {
        self.slots.len()
    }

    /// Gives the widgets their own windows (one each, in order), for a
    /// layered backdrop.
    pub fn attach_layers(&mut self, layers: Vec<LayerWindow>) {
        for (slot, layer) in self.slots.iter_mut().zip(layers) {
            slot.layer = Some(layer);
        }
    }

    /// The widgets' own windows, when layered.
    pub fn layers(&self) -> impl Iterator<Item = &LayerWindow> {
        self.slots.iter().filter_map(|slot| slot.layer.as_ref())
    }

    /// The areas to repaint after new data: where each widget is now
    /// and, if it moved or changed size, where it was.
    pub fn dirty_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.changed_rects(dashboard, |_| true)
    }

    /// The same as [`Self::dirty_rects`], without the `YouTube`,
    /// visualizer, guides and clock widgets, which no reading changes.
    pub fn data_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.changed_rects(dashboard, |w| {
            dashboard.shows_data(w)
                && !matches!(
                    w,
                    Widget::Youtube(..)
                        | Widget::Visualizer(_)
                        | Widget::Guides(_)
                        | Widget::Settings(_)
                        | Widget::Camera(_)
                        | Widget::Clock(_)
                        | Widget::Weather(_)
                        | Widget::Prop(..)
                )
        })
    }

    /// What the latest second changed on the clocks.
    pub fn clock_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| dashboard.clock_areas(widget))
    }

    /// The same as [`Self::dirty_rects`], for just the `widget`s, on a
    /// pane or not.
    pub fn widget_rects(
        &self,
        dashboard: &Dashboard,
        widget: Widget,
    ) -> Vec<RECT> {
        self.changed_rects(dashboard, |w| w.bare() == widget.bare())
    }

    /// Where the widgets `wanted` picks are now, plus where they were
    /// last painted if that differs, in client pixels.
    pub fn changed_rects(
        &self,
        dashboard: &Dashboard,
        wanted: impl Fn(Widget) -> bool,
    ) -> Vec<RECT> {
        let mut rects = Vec::new();
        let shown = self.slots.iter().filter(|slot| !slot.hidden);
        for slot in shown.filter(|s| wanted(s.placement.widget)) {
            let now = self.slot_rect(slot.placement, dashboard);
            rects.extend(now.map(to_win32_rect));
            if slot.last != now {
                rects.extend(slot.last.map(to_win32_rect));
            }
        }
        rects
    }

    /// The areas to repaint for one frame of a glide: each widget's
    /// moving parts, in client pixels.
    pub fn moving_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| dashboard.moving_areas(widget))
    }

    /// Where the visualizer is, in client pixels.
    pub fn visualizer_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| dashboard.visualizer_areas(widget))
    }

    /// Whether anything that moves with the sound can be seen here.
    pub fn shows_sound(&self, dashboard: &Dashboard) -> bool {
        self.slots
            .iter()
            .filter(|slot| !slot.hidden)
            .any(|s| !dashboard.visualizer_areas(s.placement.widget).is_empty())
    }

    /// The lava lamps' bottles, in client pixels: what moves by itself.
    pub fn flowing_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|w| dashboard.flowing_area(w).into_iter().collect())
    }

    /// Whether a lava lamp that's on can be seen here.
    pub fn shows_flow(&self, dashboard: &Dashboard) -> bool {
        self.slots
            .iter()
            .filter(|slot| !slot.hidden)
            .any(|s| dashboard.flowing_area(s.placement.widget).is_some())
    }

    /// The players' buttons that are only in while the mouse holds them,
    /// where they were last drawn, in client pixels.
    pub fn spring_rects(&self, dashboard: &Dashboard) -> Vec<Rect> {
        let mut found = Vec::new();
        for slot in &self.slots {
            let Some(at) = slot.last else {
                continue;
            };
            found.extend(slot.hits.iter().filter_map(|hit| {
                let Action::PlayerButton(look, _) = hit.action else {
                    return None;
                };
                dashboard.keys_spring(look).then(|| hit_rect(at, hit))
            }));
        }
        found
    }

    /// The areas of the `YouTube` widgets and the panels that change while
    /// the TV or monitor turns on or off, in client pixels.
    pub fn power_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| match widget {
            Widget::Youtube(width, set)
                if dashboard.tvs.at(set.into()).is_switching() =>
            {
                vec![dashboard.tvs.at(set.into()).power_area(width)]
            }
            widget => dashboard.panel_power_areas(widget),
        })
    }

    /// The areas of the `YouTube` widgets that move after a dial is
    /// turned, in client pixels.
    pub fn tuning_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| dashboard.tuning_areas(widget))
    }

    /// The areas of the `YouTube` widgets that change with the button
    /// under the pointer, in client pixels.
    pub fn youtube_highlight_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| match widget {
            Widget::Youtube(width, tv) => {
                dashboard.tvs.at(tv.into()).highlight_areas(width)
            }
            _ => Vec::new(),
        })
    }

    /// Where the books on the shelf are, in client pixels.
    pub fn prop_hover_rects(&self) -> Vec<RECT> {
        self.rects_of(Dashboard::prop_hover_areas)
    }

    /// The panels' power buttons, in client pixels.
    pub fn panel_key_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| dashboard.panel_key_areas(widget))
    }

    /// The areas a quick reading (CPU and network) changes, in client
    /// pixels.
    pub fn quick_rects(&self, dashboard: &Dashboard) -> Vec<RECT> {
        self.rects_of(|widget| dashboard.quick_areas(widget))
    }

    /// Where widgets with hover highlights (Discord, guides,
    /// `YouTube`) were last drawn, in client pixels.
    pub fn hover_rects(&self) -> Vec<Rect> {
        self.slots
            .iter()
            .filter(|slot| {
                matches!(
                    slot.placement.widget.bare(),
                    Widget::Discord
                        | Widget::Guides(_)
                        | Widget::Settings(_)
                        | Widget::Camera(_)
                        | Widget::Prop(Prop::Books(_), _)
                        | Widget::Youtube(..)
                ) || matches!(slot.placement.widget, Widget::Panel(_))
                    && !slot.hits.is_empty()
            })
            .filter_map(|slot| slot.last)
            .collect()
    }

    /// The TV's dials that could be turned when it was last drawn, and
    /// the records that could be scratched, in client pixels. A dial is
    /// where its two halves can be clicked.
    pub fn hold_rects(&self) -> Vec<(Hold, Rect)> {
        let mut found = Vec::new();
        for slot in &self.slots {
            let Some(at) = slot.last else {
                continue;
            };
            let place = |hit: &Hit| hit_rect(at, hit);
            found.extend(slot.hits.iter().filter_map(|hit| match hit.action {
                Action::Record(look) => Some((Hold::Record(look), place(hit))),
                _ => None,
            }));
            for knob in [Knob::Channel, Knob::Volume] {
                let halves = slot.hits.iter().filter(|hit| {
                    matches!(hit.action, Action::YoutubeTurn(k, _) if k == knob)
                });
                let whole = halves.map(place).reduce(Rect::union);
                found.extend(whole.map(|rect| (Hold::Dial(knob), rect)));
            }
        }
        found
    }

    /// Each `YouTube` widget: all of it, and the part the video covers,
    /// in client pixels.
    pub fn youtube_rects(&self, dashboard: &Dashboard) -> Vec<(Rect, Rect)> {
        let mut found = Vec::new();
        for slot in &self.slots {
            let Widget::Youtube(width, tv) = slot.placement.widget else {
                continue;
            };
            let Some(whole) = self.slot_rect(slot.placement, dashboard) else {
                continue;
            };
            let video = dashboard.tvs.at(tv.into()).video_area(width);
            let scale = self.scale_of(slot.placement);
            let px = |units: f64| round_px((units * scale).round());
            found.push((
                whole,
                Rect {
                    left: whole.left.saturating_add(px(video.x0)),
                    top: whole.top.saturating_add(px(video.y0)),
                    right: whole.left.saturating_add(px(video.x1)),
                    bottom: whole.top.saturating_add(px(video.y1)),
                },
            ));
        }
        found
    }

    /// `areas_of` each widget (in its units) as client pixels, where the
    /// widget was last drawn.
    fn rects_of(&self, areas_of: impl Fn(Widget) -> Vec<Area>) -> Vec<RECT> {
        let mut rects = Vec::new();
        for slot in self.slots.iter().filter(|slot| !slot.hidden) {
            let Some(rect) = slot.last else {
                continue;
            };
            let scale = self.scale_of(slot.placement);
            for area in areas_of(slot.placement.widget) {
                let px = |units: f64, round: fn(f64) -> f64| {
                    round_px(round(units * scale))
                };
                let part = Rect {
                    left: rect.left.saturating_add(px(area.x0, f64::floor)),
                    top: rect.top.saturating_add(px(area.y0, f64::floor)),
                    right: rect.left.saturating_add(px(area.x1, f64::ceil)),
                    bottom: rect.top.saturating_add(px(area.y1, f64::ceil)),
                };
                rects.extend(part.intersection(rect).map(to_win32_rect));
            }
        }
        rects
    }

    /// Handles `WM_PAINT`: the parts of the widgets that need it, the
    /// background everywhere else. Only the areas Windows says changed
    /// are redrawn, so a frame that moves the bars doesn't redraw the
    /// text and graphs around them.
    pub fn paint(&mut self, hwnd: HWND, dashboard: &Dashboard) {
        if self.layered {
            self.paint_layered(hwnd, dashboard);
            return;
        }
        let rects: Vec<Option<Rect>> = self
            .slots
            .iter()
            .map(|slot| self.slot_rect(slot.placement, dashboard))
            .collect();
        let update = update_rects(hwnd);
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: called from `hwnd`'s WM_PAINT handler with a valid
        // PAINTSTRUCT, and always paired with EndPaint below.
        let hdc = unsafe { BeginPaint(hwnd, &raw mut ps) };
        if !hdc.is_invalid() {
            let dirty = to_rect(ps.rcPaint);
            let changed = if update.is_empty() {
                vec![dirty]
            } else {
                update
            };
            for (slot, rect) in self.slots.iter_mut().zip(&rects) {
                if slot.hidden {
                    continue;
                }
                if let Some(rect) = *rect {
                    let parts: Vec<Rect> = if slot.last == Some(rect) {
                        changed
                            .iter()
                            .filter_map(|c| c.intersection(rect))
                            .collect()
                    } else {
                        // Moved or resized: all of it.
                        rect.intersection(dirty)
                            .map(|_| rect)
                            .into_iter()
                            .collect()
                    };
                    let job = WidgetJob {
                        widget: slot.placement.widget,
                        colors: slot.placement.colors,
                        scale: self.scale * slot.placement.size,
                        background: self.background_color,
                        layered: false,
                    };
                    let target = Target { hdc, rect };
                    if let Some(hits) = draw_widget(
                        target,
                        &parts,
                        &mut slot.buffer,
                        &mut self.fonts,
                        job,
                        dashboard,
                    ) {
                        slot.hits = hits;
                    }
                }
                slot.last = *rect;
            }
            for rect in rects.iter().flatten() {
                // Keep the fill below off the widgets so they can't
                // flicker.
                // SAFETY: `hdc` is valid; the result is the new clip
                // region type, not an error worth acting on.
                let _ = unsafe {
                    ExcludeClipRect(
                        hdc,
                        rect.left,
                        rect.top,
                        rect.right,
                        rect.bottom,
                    )
                };
            }
            // SAFETY: `hdc` and `rcPaint` come from BeginPaint above. A
            // failed fill only leaves the area unpainted until the next
            // WM_PAINT.
            let _ = unsafe {
                FillRect(hdc, &raw const ps.rcPaint, self.background)
            };
        }
        // SAFETY: pairs the BeginPaint above. It cannot fail.
        let _ = unsafe { EndPaint(hwnd, &raw const ps) };
    }

    /// [`Painter::paint`] for layered widgets: each widget's changed
    /// parts go to its own window, and the surface's background is
    /// painted only the first time (the window keeps it after that).
    fn paint_layered(&mut self, hwnd: HWND, dashboard: &Dashboard) {
        let rects: Vec<Option<Rect>> = self
            .slots
            .iter()
            .map(|slot| self.slot_rect(slot.placement, dashboard))
            .collect();
        let update = update_rects(hwnd);
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: called from `hwnd`'s WM_PAINT handler with a valid
        // PAINTSTRUCT, and always paired with EndPaint below.
        let hdc = unsafe { BeginPaint(hwnd, &raw mut ps) };
        if !hdc.is_invalid() {
            let changed = if update.is_empty() {
                vec![to_rect(ps.rcPaint)]
            } else {
                update
            };
            for (slot, rect) in self.slots.iter_mut().zip(rects) {
                if slot.hidden {
                    continue;
                }
                let job = WidgetJob {
                    widget: slot.placement.widget,
                    colors: slot.placement.colors,
                    scale: self.scale * slot.placement.size,
                    background: Rgb::BLACK,
                    layered: true,
                };
                draw_layer(
                    slot,
                    rect.map(|rect| Target { hdc, rect }),
                    (&changed, self.origin),
                    &mut self.fonts,
                    job,
                    dashboard,
                );
            }
            if self.backdrop_pending {
                self.backdrop_pending = false;
                self.paint_backdrop(hdc);
            }
        }
        // SAFETY: pairs the BeginPaint above. It cannot fail.
        let _ = unsafe { EndPaint(hwnd, &raw const ps) };
    }

    /// Paints the layered background colour.
    fn paint_backdrop(&self, hdc: HDC) {
        let whole = to_win32_rect(self.bounds);
        // SAFETY: `hdc` is the paint DC; a failed fill only leaves the
        // area unpainted.
        let _ = unsafe { FillRect(hdc, &raw const whole, self.background) };
    }

    /// The widgets here.
    pub fn widgets(&self) -> impl Iterator<Item = Widget> {
        self.slots.iter().map(|slot| slot.placement.widget)
    }

    /// Whether this monitor's layout places any widgets.
    pub fn has_widgets(&self) -> bool {
        !self.slots.is_empty()
    }

    /// Notes which widgets `is_covered` (given where each is, in client
    /// pixels) says can't be seen. Those aren't drawn and their buffers
    /// are freed. Returns what to repaint: the ones that show again.
    pub fn hide_covered(
        &mut self,
        dashboard: &Dashboard,
        is_covered: impl Fn(Rect) -> bool,
    ) -> Vec<RECT> {
        let mut shown = Vec::new();
        for index in 0..self.slots.len() {
            let Some(slot) = self.slots.get_mut(index) else {
                continue;
            };
            let hidden = slot.last.is_some_and(&is_covered);
            if hidden == slot.hidden {
                continue;
            }
            slot.hidden = hidden;
            if hidden {
                slot.buffer = None;
                continue;
            }
            // Its size may have changed meanwhile.
            let (last, placement) = (slot.last, slot.placement);
            shown.extend(last.map(to_win32_rect));
            let now = self.slot_rect(placement, dashboard);
            shown.extend(now.map(to_win32_rect));
        }
        if self.all_hidden() {
            self.fonts = Fonts::new(self.fonts.quality);
        }
        shown
    }

    /// Whether there are widgets and none of them can be seen.
    pub fn all_hidden(&self) -> bool {
        self.has_widgets() && self.slots.iter().all(|slot| slot.hidden)
    }

    /// What a click at `point` (client pixels) would do, if anything.
    pub fn hit_test(&self, (x, y): (i32, i32)) -> Option<Action> {
        self.slots.iter().rev().find_map(|slot| {
            let rect = slot.last?;
            let inside = rect.left <= x
                && x < rect.right
                && rect.top <= y
                && y < rect.bottom;
            if !inside {
                return None;
            }
            let local_x = f64::from(x.saturating_sub(rect.left));
            let local_y = f64::from(y.saturating_sub(rect.top));
            slot.hits
                .iter()
                .rev()
                .find(|hit| {
                    let a = hit.area;
                    a.x0 <= local_x
                        && local_x < a.x1
                        && a.y0 <= local_y
                        && local_y < a.y1
                })
                .map(|hit| hit.action.clone())
        })
    }

    /// Where a widget goes on this monitor, or `None` if it has nothing
    /// to show.
    fn slot_rect(
        &self,
        placement: Placement,
        dashboard: &Dashboard,
    ) -> Option<Rect> {
        let (width, height) = dashboard.size(placement.widget);
        let scale = self.scale_of(placement);
        let size = (
            round_px((width * scale).ceil()),
            round_px((height * scale).ceil()),
        );
        if size.0 <= 0 || size.1 <= 0 {
            return None;
        }
        let offset = (
            round_px(placement.offset.0 * self.scale),
            round_px(placement.offset.1 * self.scale),
        );
        Some(placement.anchor.place(self.work, size, offset, self.bounds))
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        // SAFETY: created in `new`, not selected into any DC. Nothing
        // useful can be done on failure.
        let _ = unsafe { DeleteObject(self.background.into()) };
    }
}

/// Renders `widget` as it'd look on a monitor `monitor_height` pixels
/// tall, for `--preview`. Returns width, height and pixels (rows top to
/// bottom): `0x00RRGGBB` over `background`, or without one see-through
/// around its shapes, `0xAARRGGBB` with the colours premultiplied.
pub fn preview(
    dashboard: &Dashboard,
    (widget, colors): (Widget, Colors),
    monitor_height: u32,
    background: Option<Rgb>,
) -> Option<(u32, u32, Vec<u32>)> {
    let height_px = i32::try_from(monitor_height).ok()?;
    let scale = monitor_scale(height_px);
    let (width, height) = dashboard.size(widget);
    let width = round_px((width * scale).ceil());
    let height = round_px((height * scale).ceil());
    let mut buffer = None;
    let mut fonts = Fonts::new(if background.is_some() {
        CLEARTYPE_QUALITY
    } else {
        ANTIALIASED_QUALITY
    });
    // SAFETY: a DC for the whole screen, released below.
    let screen = unsafe { GetDC(None) };
    if screen.is_invalid() {
        return None;
    }
    let job = WidgetJob {
        widget,
        colors,
        scale,
        background: background.unwrap_or(Rgb::BLACK),
        layered: background.is_none(),
    };
    let rendered = render(
        screen,
        (width, height),
        &[],
        &mut buffer,
        &mut fonts,
        job,
        dashboard,
    );
    // SAFETY: pairs the GetDC above; the result can't usefully be
    // handled.
    let _ = unsafe { ReleaseDC(None, screen) };
    rendered?;
    // On a colour, without alpha: some viewers would take it as opacity,
    // and GDI's text leaves it at 0.
    let kept = background.map_or(u32::MAX, |_| COLOR_BITS);
    let pixels = buffer
        .as_mut()?
        .pixels()
        .iter()
        .map(|pixel| pixel & kept)
        .collect();
    Some((
        u32::try_from(width).ok()?,
        u32::try_from(height).ok()?,
        pixels,
    ))
}

/// A see-through picture drawn off-screen, for a window of its own.
pub struct Sheet {
    /// Its pixels.
    buffer: DibBuffer,
    /// The fonts and text it has used.
    fonts: Fonts,
}

impl Sheet {
    /// An empty one of this size in pixels.
    pub fn new(width: i32, height: i32) -> Option<Self> {
        // SAFETY: a DC for the whole screen, released below.
        let screen = unsafe { GetDC(None) };
        if screen.is_invalid() {
            return None;
        }
        let buffer = DibBuffer::new(screen, width, height);
        // SAFETY: pairs the GetDC above; the result can't usefully be
        // handled.
        let _ = unsafe { ReleaseDC(None, screen) };
        Some(Self {
            buffer: buffer?,
            fonts: Fonts::new(ANTIALIASED_QUALITY),
        })
    }

    /// Clears it, has `shapes` draw on it and adds the text that returns.
    pub fn draw(&mut self, shapes: impl FnOnce(&mut Canvas) -> Vec<Label>) {
        let (width, height) = (self.buffer.width, self.buffer.height);
        let columns = usize::try_from(width).unwrap_or(0);
        let rows = usize::try_from(height).unwrap_or(0);
        let labels = {
            let pixels = self.buffer.pixels();
            let Some(mut canvas) = Canvas::new(columns, rows, pixels) else {
                return;
            };
            canvas.clear();
            shapes(&mut canvas)
        };
        let whole = Rect {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        let (dc, fonts) = (self.buffer.dc, &mut self.fonts);
        draw_labels_layered(dc, &mut self.buffer, fonts, &labels, whole);
    }

    /// The DC it can be copied from: premultiplied BGRA.
    pub fn dc(&self) -> HDC {
        self.buffer.dc
    }
}

/// Where `hit` is, in client pixels, in a widget drawn `at`.
fn hit_rect(at: Rect, hit: &Hit) -> Rect {
    Rect {
        left: at.left.saturating_add(round_px(hit.area.x0)),
        top: at.top.saturating_add(round_px(hit.area.y0)),
        right: at.left.saturating_add(round_px(hit.area.x1)),
        bottom: at.top.saturating_add(round_px(hit.area.y1)),
    }
}

/// Pixels per design unit for a monitor `height` pixels tall.
fn monitor_scale(height: i32) -> f64 {
    (f64::from(height) / UNITS_PER_HEIGHT).max(MIN_SCALE)
}

/// How many pixels `units` are on a monitor `height` pixels tall.
pub fn pixels(units: f64, height: i32) -> u32 {
    let pixels = round_px((units * monitor_scale(height)).ceil());
    u32::try_from(pixels).unwrap_or(0)
}

/// What to render.
#[derive(Clone, Copy)]
struct WidgetJob {
    /// The widget.
    widget: Widget,
    /// The colours it has instead of its look's own.
    colors: Colors,
    /// Pixels per unit.
    scale: f64,
    /// Background colour.
    background: Rgb,
    /// See-through around its shapes, for its own window.
    layered: bool,
}

/// Where a widget goes: the window's paint DC and the widget's place.
#[derive(Clone, Copy)]
struct Target {
    /// The window's DC.
    hdc: HDC,
    /// The widget's rectangle, in client pixels.
    rect: Rect,
}

/// Renders `parts` of a widget (client pixels) off-screen, then copies
/// them to the window. Returns its clickable areas, or `None` if nothing
/// was drawn.
fn draw_widget(
    target: Target,
    parts: &[Rect],
    buffer: &mut Option<DibBuffer>,
    fonts: &mut Fonts,
    job: WidgetJob,
    dashboard: &Dashboard,
) -> Option<Vec<Hit>> {
    let Target { hdc, rect } = target;
    if parts.is_empty() {
        return None;
    }
    let origin = Point {
        x: rect.left,
        y: rect.top,
    };
    let local: Vec<Rect> =
        parts.iter().map(|p| p.relative_to(origin)).collect();
    let size = (rect.width(), rect.height());
    let (source, hits, drawn) =
        render(hdc, size, &local, buffer, fonts, job, dashboard)?;
    for part in drawn {
        // SAFETY: both DCs are valid and the area is inside each. A
        // failed copy only leaves that part stale until the next paint.
        let _ = unsafe {
            BitBlt(
                hdc,
                rect.left.saturating_add(part.left),
                rect.top.saturating_add(part.top),
                part.width(),
                part.height(),
                Some(source),
                part.left,
                part.top,
                SRCCOPY,
            )
        };
    }
    Some(hits)
}

/// Draws one layered widget into its own window: the parts of it in
/// `changed` (client pixels), or all of it if it's new, moved or
/// resized. A widget with nothing to show (no `target`) has its window
/// hidden. `origin` is the surface's top-left inside the windows'
/// parent.
fn draw_layer(
    slot: &mut Slot,
    target: Option<Target>,
    (changed, origin): (&[Rect], Point),
    fonts: &mut Fonts,
    job: WidgetJob,
    dashboard: &Dashboard,
) {
    let Some(layer) = slot.layer.as_mut() else {
        return;
    };
    let Some(Target { hdc, rect }) = target else {
        layer.hide();
        slot.last = None;
        return;
    };
    let moved = layer.place(rect.moved_by(origin));
    let whole = moved || slot.last != Some(rect);
    slot.last = Some(rect);
    let corner = Point {
        x: rect.left,
        y: rect.top,
    };
    // Empty means all of it, to `render`.
    let local: Vec<Rect> = if whole {
        Vec::new()
    } else {
        let parts: Vec<Rect> = changed
            .iter()
            .filter_map(|c| c.intersection(rect))
            .map(|part| part.relative_to(corner))
            .collect();
        if parts.is_empty() {
            return;
        }
        parts
    };
    let size = (rect.width(), rect.height());
    let kept = slot
        .buffer
        .as_ref()
        .is_some_and(|b| (b.width, b.height) == size);
    let Some((source, hits, drawn)) =
        render(hdc, size, &local, &mut slot.buffer, fonts, job, dashboard)
    else {
        return;
    };
    slot.hits = hits;
    let dirty = if whole || !kept {
        None
    } else {
        drawn.into_iter().reduce(Rect::union)
    };
    // A refused update only leaves the old pixels up until the next
    // paint.
    let _ = layer.update(source, dirty);
}

/// Renders a widget into `buffer` (recreated if the size changed):
/// shapes from the canvas, then the text on top, only inside `parts`
/// (widget pixels; all of it when empty or the buffer is new). Returns
/// the buffer's DC, the clickable areas and the parts drawn.
fn render(
    hdc: HDC,
    (width, height): (i32, i32),
    parts: &[Rect],
    buffer: &mut Option<DibBuffer>,
    fonts: &mut Fonts,
    job: WidgetJob,
    dashboard: &Dashboard,
) -> Option<(HDC, Vec<Hit>, Vec<Rect>)> {
    let w = usize::try_from(width).ok()?;
    let h = usize::try_from(height).ok()?;
    let fits = buffer
        .as_ref()
        .is_some_and(|b| b.width == width && b.height == height);
    if !fits {
        // Free the old buffer before making the new one.
        *buffer = None;
        *buffer = DibBuffer::new(hdc, width, height);
    }
    let whole = Rect {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    let parts: Vec<Rect> = if fits && !parts.is_empty() {
        parts.iter().filter_map(|p| p.intersection(whole)).collect()
    } else {
        vec![whole]
    };
    let buffer = buffer.as_mut()?;
    let mut hits = Vec::new();
    for part in &parts {
        let drawing = {
            let mut canvas = Canvas::new(w, h, buffer.pixels())?;
            let span = |a: i32, b: i32| {
                usize::try_from(a).unwrap_or(0)..usize::try_from(b).unwrap_or(0)
            };
            canvas.set_clip(
                span(part.left, part.right),
                span(part.top, part.bottom),
            );
            if job.layered {
                canvas.clear();
            } else {
                canvas.fill(job.background);
            }
            dashboard.draw_in(
                (job.widget, job.colors),
                &mut canvas,
                job.scale,
                job.background,
            )
        };
        if job.layered {
            draw_labels_layered(hdc, buffer, fonts, &drawing.labels, *part);
        } else {
            draw_labels(buffer.dc, fonts, &drawing.labels, *part);
        }
        hits = drawing.hits;
    }
    Some((buffer.dc, hits, parts))
}

/// Draws the labels that touch `part` into `dc`, clipped to it.
fn draw_labels(dc: HDC, fonts: &mut Fonts, labels: &[Label], part: Rect) {
    // SAFETY: `dc` is a buffer's memory DC. Its state is saved and
    // restored around the clip; the results are informational.
    let saved = unsafe {
        let saved = SaveDC(dc);
        let _ =
            IntersectClipRect(dc, part.left, part.top, part.right, part.bottom);
        let _ = SetBkMode(dc, TRANSPARENT);
        saved
    };
    let (top, bottom) = (f64::from(part.top), f64::from(part.bottom));
    for label in labels {
        let above = label.y - label.size * LABEL_REACH.0;
        let below = label.y + label.size * LABEL_REACH.1;
        if below < top || above > bottom {
            continue;
        }
        match label.clip {
            Some(clip) => {
                // SAFETY: as above; this label's own clip is undone
                // right after drawing it.
                unsafe {
                    let _ = SaveDC(dc);
                    let _ = IntersectClipRect(
                        dc,
                        round_px(clip.x0),
                        round_px(clip.y0),
                        round_px(clip.x1),
                        round_px(clip.y1),
                    );
                }
                fonts.draw_label(dc, label);
                // SAFETY: undoes the SaveDC just above.
                let _ = unsafe { RestoreDC(dc, LAST_SAVED_DC) };
            }
            None => fonts.draw_label(dc, label),
        }
    }
    if saved != 0 {
        // SAFETY: undoes the SaveDC above.
        let _ = unsafe { RestoreDC(dc, LAST_SAVED_DC) };
    }
}

/// Draws the labels that touch `part` onto a see-through widget's
/// `buffer`: each is drawn white on black into the fonts' mask, then
/// blended in by how much of each pixel the glyphs cover.
fn draw_labels_layered(
    hdc: HDC,
    buffer: &mut DibBuffer,
    fonts: &mut Fonts,
    labels: &[Label],
    part: Rect,
) {
    let (top, bottom) = (f64::from(part.top), f64::from(part.bottom));
    for label in labels {
        let above = label.y - label.size * LABEL_REACH.0;
        let below = label.y + label.size * LABEL_REACH.1;
        if below < top || above > bottom {
            continue;
        }
        let clip = match label.clip {
            Some(c) => part.intersection(Rect {
                left: round_px(c.x0),
                top: round_px(c.y0),
                right: round_px(c.x1),
                bottom: round_px(c.y1),
            }),
            None => Some(part),
        };
        let Some(clip) = clip else {
            continue;
        };
        if let Some(text) = fonts.drawn(hdc, label) {
            blend_mask(buffer, text, (text.spot(label), clip), label);
        }
    }
}

/// Blends `label`'s colour into `buffer` wherever `text` (placed at
/// `spot`, widget pixels) has text, inside `clip`.
fn blend_mask(
    buffer: &mut DibBuffer,
    text: &DrawnText,
    (spot, clip): (Rect, Rect),
    label: &Label,
) {
    let Some(area) = spot.intersection(clip) else {
        return;
    };
    let (Ok(width), Ok(height), Ok(mask_width)) = (
        usize::try_from(buffer.width),
        usize::try_from(buffer.height),
        usize::try_from(text.width),
    ) else {
        return;
    };
    let Some(mut canvas) = Canvas::new(width, height, buffer.pixels()) else {
        return;
    };
    let channel = |c: u8| f64::from(c) / 255.0;
    let Rgb { r, g, b } = label.color;
    let ink = [channel(r), channel(g), channel(b), label.alpha];
    let index = |n: i32| usize::try_from(n).ok();
    for y in area.top..area.bottom {
        let (Some(row), Some(mask_row)) =
            (index(y), index(y.saturating_sub(spot.top)))
        else {
            continue;
        };
        let start = mask_row.checked_mul(mask_width);
        for x in area.left..area.right {
            let at = index(x.saturating_sub(spot.left))
                .zip(start)
                .and_then(|(col, start)| start.checked_add(col));
            let (Some(column), Some(&cover)) =
                (index(x), at.and_then(|i| text.coverage.get(i)))
            else {
                continue;
            };
            if cover > 0 {
                canvas.cover(column, row, ink, channel(cover));
            }
        }
    }
}

/// The rectangles Windows has marked for repainting in `hwnd` (empty if
/// it can't say). Call before `BeginPaint`, which clears them.
fn update_rects(hwnd: HWND) -> Vec<Rect> {
    // SAFETY: an empty region, deleted below.
    let region = unsafe { CreateRectRgn(0, 0, 0, 0) };
    if region.is_invalid() {
        return Vec::new();
    }
    let rects = join_slices(region_rects(hwnd, region));
    // SAFETY: created above and not selected anywhere.
    let _ = unsafe { DeleteObject(region.into()) };
    rects
}

/// Copies `hwnd`'s update region into `region` and lists its
/// rectangles.
fn region_rects(hwnd: HWND, region: HRGN) -> Vec<Rect> {
    // SAFETY: valid window and region; doesn't erase anything.
    let kind = unsafe { GetUpdateRgn(hwnd, region, false) };
    if kind == NULLREGION || kind == RGN_ERROR {
        return Vec::new();
    }
    rects_in(region)
}

/// The rectangles `region` is made of, as Windows keeps them: in rows,
/// top to bottom.
fn rects_in(region: HRGN) -> Vec<Rect> {
    // SAFETY: no buffer, so it only returns the size needed.
    let size = unsafe { GetRegionData(region, 0, None) };
    let Ok(len) = usize::try_from(size) else {
        return Vec::new();
    };
    let header_size = std::mem::size_of::<RGNDATAHEADER>();
    if len < header_size {
        return Vec::new();
    }
    // Stored as u32s so the header and rectangles are aligned.
    let words = len.div_ceil(std::mem::size_of::<u32>());
    let mut data = vec![0_u32; words];
    // SAFETY: `data` holds at least `size` bytes.
    let written = unsafe {
        GetRegionData(region, size, Some(data.as_mut_ptr().cast::<RGNDATA>()))
    };
    if written == 0 {
        return Vec::new();
    }
    let base = data.as_ptr().cast::<u8>();
    // SAFETY: Windows wrote a header at the start of the buffer.
    let header = unsafe { base.cast::<RGNDATAHEADER>().read_unaligned() };
    let start = usize::try_from(header.dwSize).unwrap_or(header_size);
    let rect_size = std::mem::size_of::<RECT>();
    let fits = len
        .saturating_sub(start)
        .checked_div(rect_size)
        .unwrap_or(0);
    let count = usize::try_from(header.nCount).unwrap_or(0).min(fits);
    (0..count)
        .filter_map(|index| {
            let offset = index
                .checked_mul(rect_size)
                .and_then(|o| o.checked_add(start))?;
            // SAFETY: `offset + rect_size` is within the `len` bytes
            // written (checked above via `fits`).
            let rect =
                unsafe { base.add(offset).cast::<RECT>().read_unaligned() };
            Some(to_rect(rect))
        })
        .collect()
}

/// Fonts by pixel size, created on first use, and the scratch mask
/// text is drawn into for see-through widgets.
struct Fonts {
    /// The fonts made so far, by typeface and em height in pixels.
    list: Vec<((Face, i32), Font)>,
    /// How glyph edges are smoothed: `ClearType` on a solid background,
    /// greyscale for see-through widgets (`ClearType`'s coloured edges
    /// only work over a known colour).
    quality: FONT_QUALITY,
    /// Where one label at a time is drawn white on black, made on first
    /// use and grown for longer text.
    mask: Option<DibBuffer>,
    /// Text drawn lately, the latest last: a scrolling title is the same
    /// every frame, and most of a panel's labels every reading.
    drawn: Vec<DrawnText>,
}

/// Text as drawn by GDI: how much of each pixel its glyphs cover.
struct DrawnText {
    /// The text.
    text: String,
    /// The font: its typeface, and em height in pixels.
    font: (Face, i32),
    /// The size of the box it's in, which has [`Self::pad`] all round.
    width: i32,
    /// See `width`.
    height: i32,
    /// Room round the text.
    pad: i32,
    /// How far the text advances, for aligning it.
    advance: i32,
    /// From the box's top, inside the room, to the baseline.
    ascent: i32,
    /// Row by row, 0 (none of the pixel) to 255 (all of it).
    coverage: Vec<u8>,
}

impl DrawnText {
    /// Where its box goes on the widget for `label`.
    fn spot(&self, label: &Label) -> Rect {
        let shift = match label.align {
            Align::Left => 0,
            Align::Right => self.advance,
            Align::Center => self.advance / 2,
        };
        let left = round_px(label.x)
            .saturating_sub(shift)
            .saturating_sub(self.pad);
        let top = round_px(label.y)
            .saturating_sub(self.ascent)
            .saturating_sub(self.pad);
        Rect {
            left,
            top,
            right: left.saturating_add(self.width),
            bottom: top.saturating_add(self.height),
        }
    }
}

/// A GDI font, deleted on drop.
struct Font(HFONT);

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: created by `Fonts::get`, no longer selected into any
        // DC. Nothing useful can be done on failure.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

impl Fonts {
    /// No fonts yet; they'll be made at `quality`.
    fn new(quality: FONT_QUALITY) -> Self {
        Self {
            list: Vec::new(),
            quality,
            mask: None,
            drawn: Vec::new(),
        }
    }

    /// `label`'s text, drawn now unless it was lately.
    fn drawn(&mut self, hdc: HDC, label: &Label) -> Option<&DrawnText> {
        let wanted = (label.face, round_px(label.size));
        let known = self
            .drawn
            .iter()
            .position(|d| d.font == wanted && d.text == label.text);
        let text = match known {
            Some(index) => self.drawn.remove(index),
            None => self.rasterize(hdc, label)?,
        };
        if self.drawn.len() >= MAX_DRAWN {
            // The one not used for longest.
            let _ = self.drawn.remove(0);
        }
        self.drawn.push(text);
        self.drawn.last()
    }

    /// Draws `label`'s text white on black into the mask (its top-left
    /// corner), and copies how much of each pixel that covers.
    fn rasterize(&mut self, hdc: HDC, label: &Label) -> Option<DrawnText> {
        let wanted = (label.face, round_px(label.size));
        let font = self.get(wanted)?;
        if self.mask.is_none() {
            self.mask = DibBuffer::new(hdc, MASK_MIN.0, MASK_MIN.1);
        }
        let wide: Vec<u16> = label.text.encode_utf16().collect();
        let (extent, metrics) = measure(self.mask.as_ref()?.dc, font, &wide)?;
        let pad = round_px(label.size * MASK_PAD).max(1);
        let width = extent.cx.saturating_add(pad.saturating_mul(2));
        let height = metrics.tmHeight.saturating_add(pad.saturating_mul(2));
        let mask = self.mask_at_least(hdc, (width, height))?;
        mask.clear(width, height);
        let baseline = pad.saturating_add(metrics.tmAscent);
        // SAFETY: the mask's DC is valid; the old font is restored before
        // returning. Results are informational.
        unsafe {
            let old = SelectObject(mask.dc, font.into());
            let _ = SetTextAlign(
                mask.dc,
                TEXT_ALIGN_OPTIONS(TA_LEFT.0 | TA_BASELINE.0),
            );
            let _ = SetTextColor(mask.dc, colorref(MASK_INK));
            let _ = SetBkMode(mask.dc, TRANSPARENT);
            let _ = TextOutW(mask.dc, pad, baseline, &wide);
            let _ = SelectObject(mask.dc, old);
        }
        Some(DrawnText {
            text: label.text.clone(),
            font: wanted,
            width,
            height,
            pad,
            advance: extent.cx,
            ascent: metrics.tmAscent,
            coverage: mask.coverage(width, height),
        })
    }

    /// The mask, remade bigger first if it's smaller than `size`.
    fn mask_at_least(
        &mut self,
        hdc: HDC,
        (width, height): (i32, i32),
    ) -> Option<&mut DibBuffer> {
        let fits = self
            .mask
            .as_ref()
            .is_some_and(|m| m.width >= width && m.height >= height);
        if !fits {
            let (old_w, old_h) =
                self.mask.as_ref().map_or(MASK_MIN, |m| (m.width, m.height));
            // Free the old mask before making the new one.
            self.mask = None;
            self.mask =
                DibBuffer::new(hdc, width.max(old_w), height.max(old_h));
        }
        self.mask.as_mut()
    }

    /// Draws one label.
    fn draw_label(&mut self, dc: HDC, label: &Label) {
        let Some(font) = self.get((label.face, round_px(label.size))) else {
            return;
        };
        let align = match label.align {
            Align::Left => TA_LEFT,
            Align::Right => TA_RIGHT,
            Align::Center => TA_CENTER,
        };
        let wide: Vec<u16> = label.text.encode_utf16().collect();
        // SAFETY: `dc` is a valid memory DC; the old font is restored
        // before returning. Results are informational.
        unsafe {
            let old = SelectObject(dc, font.into());
            let _ =
                SetTextAlign(dc, TEXT_ALIGN_OPTIONS(align.0 | TA_BASELINE.0));
            let _ = SetTextColor(dc, colorref(label.color));
            let _ = TextOutW(dc, round_px(label.x), round_px(label.y), &wide);
            let _ = SelectObject(dc, old);
        }
    }

    /// The font with this typeface and em height in pixels.
    fn get(&mut self, wanted: (Face, i32)) -> Option<HFONT> {
        if let Some((_, font)) =
            self.list.iter().find(|(made, _)| *made == wanted)
        {
            return Some(font.0);
        }
        if self.list.len() >= MAX_FONTS {
            self.list.clear();
        }
        // Negative height asks for the character (em) height, like CSS.
        let (face, pixels) = wanted;
        let height = pixels.checked_neg()?;
        let (name, weight) = match face {
            Face::Plain => (w!("Bahnschrift"), FONT_WEIGHT_NORMAL),
            Face::Serif => (w!("Georgia"), FONT_WEIGHT_NORMAL),
            Face::SerifBold => (w!("Georgia"), FONT_WEIGHT_BOLD),
        };
        // SAFETY: plain values and a constant face name.
        let handle = unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                self.quality,
                0,
                name,
            )
        };
        if handle.is_invalid() {
            return None;
        }
        self.list.push((wanted, Font(handle)));
        Some(handle)
    }
}

/// How big `text` is in `font`, and the font's measurements, using
/// `dc` to measure.
fn measure(dc: HDC, font: HFONT, text: &[u16]) -> Option<(SIZE, TEXTMETRICW)> {
    let mut extent = SIZE::default();
    let mut metrics = TEXTMETRICW::default();
    // SAFETY: `dc` is a valid memory DC; the old font is restored before
    // returning, and both out-parameters are locals.
    let ok = unsafe {
        let old = SelectObject(dc, font.into());
        let sized = GetTextExtentPoint32W(dc, text, &raw mut extent).as_bool();
        let measured = GetTextMetricsW(dc, &raw mut metrics).as_bool();
        let _ = SelectObject(dc, old);
        sized && measured
    };
    ok.then_some((extent, metrics))
}

/// A 32-bit DIB section selected into its own memory DC: GDI can draw
/// text into it and Rust can write its pixels directly, so nothing is
/// copied between the two. Cleaned up on drop.
struct DibBuffer {
    /// Memory DC with the bitmap selected.
    dc: HDC,
    /// The DIB section.
    bitmap: HBITMAP,
    /// The DC's original bitmap, restored before deleting ours.
    original: HGDIOBJ,
    /// The bitmap's pixels, owned by GDI.
    bits: *mut u32,
    /// Width in pixels.
    width: i32,
    /// Height in pixels.
    height: i32,
}

impl DibBuffer {
    /// Creates a `width` x `height` buffer whose DC is compatible with
    /// `hdc`.
    fn new(hdc: HDC, width: i32, height: i32) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: struct_size::<BITMAPINFOHEADER>(),
                biWidth: width,
                // Negative: rows run top to bottom, as the canvas expects.
                biHeight: height.checked_neg()?,
                biPlanes: 1,
                biBitCount: BITS_PER_PIXEL,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` describes the bitmap and `bits` receives the
        // address of its pixels.
        let bitmap = unsafe {
            CreateDIBSection(
                Some(hdc),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        }
        .ok()?;
        // SAFETY: `hdc` is a valid DC.
        let dc = unsafe { CreateCompatibleDC(Some(hdc)) };
        if bits.is_null() || dc.is_invalid() {
            // SAFETY: deletes what was created just above.
            unsafe {
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(dc);
            }
            return None;
        }
        // SAFETY: both handles were created just above.
        let original = unsafe { SelectObject(dc, bitmap.into()) };
        Some(Self {
            dc,
            bitmap,
            original,
            bits: bits.cast(),
            width,
            height,
        })
    }

    /// The pixels, for the canvas to draw into or to read back.
    fn pixels(&mut self) -> &mut [u32] {
        let count = usize::try_from(self.width)
            .ok()
            .zip(usize::try_from(self.height).ok())
            .and_then(|(w, h)| w.checked_mul(h))
            .unwrap_or(0);
        // SAFETY: GdiFlush finishes any pending GDI drawing first. `bits`
        // points to `width` x `height` 32-bit pixels that live as long as
        // the bitmap (until drop), and `&mut self` means nothing else in
        // Rust is using them.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, count)
        }
    }
}

impl DibBuffer {
    /// How bright each of the top-left `width` x `height` pixels is, row
    /// by row.
    fn coverage(&mut self, width: i32, height: i32) -> Vec<u8> {
        let stride = usize::try_from(self.width).unwrap_or(0).max(1);
        let cols = usize::try_from(width).unwrap_or(0);
        let rows = usize::try_from(height).unwrap_or(0);
        self.pixels()
            .chunks_exact(stride)
            .take(rows)
            .flat_map(|row| row.iter().take(cols))
            .map(|pixel| {
                let [blue, green, red, _] = pixel.to_le_bytes();
                red.max(green).max(blue)
            })
            .collect()
    }

    /// Blackens the top-left `width` x `height` pixels.
    fn clear(&mut self, width: i32, height: i32) {
        let stride = usize::try_from(self.width).unwrap_or(0);
        let cols = usize::try_from(width).unwrap_or(0).min(stride);
        let rows = usize::try_from(height).unwrap_or(0);
        let pixels = self.pixels();
        for row in pixels.chunks_exact_mut(stride.max(1)).take(rows) {
            if let Some(span) = row.get_mut(..cols) {
                span.fill(0);
            }
        }
    }
}

impl Drop for DibBuffer {
    fn drop(&mut self) {
        // SAFETY: restores the original bitmap so ours can be deleted,
        // then deletes what `new` created. Failures can't be handled.
        unsafe {
            let _ = SelectObject(self.dc, self.original);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A colour as a GDI `COLORREF`.
fn colorref(color: Rgb) -> COLORREF {
    COLORREF(color.to_colorref())
}

/// A pixel position or size rounded to a whole pixel.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "clamped to the i32 range first, so the cast is exact"
)]
pub(super) fn round_px(value: f64) -> i32 {
    value
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, GetDC, HDC, RGN_OR, ReleaseDC,
    };

    use super::super::{images, monitors, sensors::Sensors, to_rect};
    use super::{Painter, Place, WidgetJob, rects_in, render, round_px};
    use crate::color::Rgb;
    use crate::config::{MonitorInfo, Settings};
    use crate::geometry::{Point, Rect, join_slices};
    use crate::pace::Level;
    use crate::sensors::Snapshot;
    use crate::widgets::{Dashboard, Widget};

    /// `rects` as Windows hands them back for a repaint.
    fn sliced(rects: &[Rect]) -> Vec<Rect> {
        // SAFETY: regions made and deleted here.
        unsafe {
            let all = CreateRectRgn(0, 0, 0, 0);
            for r in rects {
                let one = CreateRectRgn(r.left, r.top, r.right, r.bottom);
                let _ = CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
                let _ = DeleteObject(one.into());
            }
            let found = rects_in(all);
            let _ = DeleteObject(all.into());
            found
        }
    }

    /// Draws the parts of `painter`'s widgets that `changed` touches.
    /// Returns how many there were.
    fn draw(
        painter: &mut Painter,
        hdc: HDC,
        changed: &[Rect],
        dashboard: &Dashboard,
    ) -> usize {
        let mut count = 0_usize;
        for slot in &mut painter.slots {
            let Some(rect) = slot.last else { continue };
            let corner = Point {
                x: rect.left,
                y: rect.top,
            };
            let parts: Vec<Rect> = changed
                .iter()
                .filter_map(|c| c.intersection(rect))
                .map(|part| part.relative_to(corner))
                .collect();
            if parts.is_empty() {
                continue;
            }
            count = count.saturating_add(parts.len());
            let job = WidgetJob {
                widget: slot.placement.widget,
                colors: slot.placement.colors,
                scale: painter.scale * slot.placement.size,
                background: Rgb::BLACK,
                layered: true,
            };
            let size = (rect.width(), rect.height());
            let fonts = &mut painter.fonts;
            let buffer = &mut slot.buffer;
            render(hdc, size, &parts, buffer, fonts, job, dashboard).unwrap();
        }
        count
    }

    /// A dashboard with real readings and the looks `settings` ask for,
    /// and a painter for each of this PC's monitors.
    fn real(settings: &Settings) -> (Dashboard, Vec<Painter>) {
        let mut dashboard = Dashboard::default();
        dashboard.set_pace(Level::Smooth.pace());
        let mut sensors = Sensors::new();
        dashboard.update(sensors.sample());
        let mut painters = Vec::new();
        let mut widths: Vec<(Widget, f64)> = Vec::new();
        for monitor in monitors::list() {
            let info = MonitorInfo {
                name: &monitor.name,
                width: monitor.rect.width(),
                height: monitor.rect.height(),
                primary: monitor.primary,
            };
            let layout = settings.layout_for(&info);
            let backdrop = settings.backdrop_for(layout);
            let corner = Point {
                x: monitor.rect.left,
                y: monitor.rect.top,
            };
            let place = Place {
                bounds: monitor.rect.relative_to(corner),
                work: monitor.work.relative_to(corner),
                origin: Point { x: 0, y: 0 },
            };
            let painter = Painter::new(&backdrop, place, layout).unwrap();
            for slot in &painter.slots {
                let scale = painter.scale_of(slot.placement);
                widths.push((slot.placement.widget, scale));
            }
            painters.push(painter);
        }
        let shown = |wanted: Widget, units: f64| -> Vec<u32> {
            let pixels = widths.iter().filter(|(w, _)| *w == wanted);
            pixels
                .map(|(_, scale)| {
                    u32::try_from(round_px((units * scale).ceil())).unwrap()
                })
                .collect()
        };
        let players = (1_u8..).zip(&settings.players).map(|(n, choice)| {
            let widget = Widget::Visualizer(n);
            images::load_deck(choice, |s| shown(widget, s.size.0)).ok()
        });
        dashboard.set_players(players.collect());
        if let Some(choice) = &settings.monitor {
            let widths =
                |s: &crate::crt::Spec| shown(Widget::Panel(0), s.width());
            dashboard.set_monitor(images::load_monitor(choice, widths).ok());
        }
        if let Some(choice) = &settings.tv {
            let widest = |spec: &crate::tv::Spec| {
                let all = widths.iter().filter_map(|(w, scale)| match w {
                    Widget::Youtube(width, _) => {
                        let units = spec.units(*width).0;
                        u32::try_from(round_px((units * scale).ceil())).ok()
                    }
                    _ => None,
                });
                all.max().unwrap_or(0)
            };
            dashboard.tvs.set_tv(images::load_tv(choice, widest).ok());
        }
        std::thread::sleep(Duration::from_millis(300));
        dashboard.update(sensors.sample());
        (dashboard, painters)
    }

    /// Times a second of animation of a real setup on this PC's
    /// monitors, drawn off-screen, with the changed areas as Windows
    /// slices them and joined again. Run with
    /// `WALLFLEX_BENCH=<config.toml> cargo test --release bench_setup --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark, not a check"]
    fn bench_setup() {
        const FRAMES: u32 = 32;
        let path = std::env::var("WALLFLEX_BENCH").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let dir = std::path::Path::new(&path).parent().unwrap();
        let settings = crate::config::parse(&text).unwrap().with_base_dir(dir);
        let (mut dashboard, mut painters) = real(&settings);
        dashboard.show_visualizer_demo();
        let props = (0..u8::MAX).map(|at| format!("prop {at}"));
        dashboard.props.set_places(props.collect());
        let mut sensors = Sensors::new();
        // SAFETY: a DC for the whole screen, released below.
        let hdc = unsafe { GetDC(None) };
        for painter in &mut painters {
            for index in 0..painter.slots.len() {
                let placement = painter.slots[index].placement;
                painter.slots[index].last =
                    painter.slot_rect(placement, &dashboard);
            }
            let whole = [painter.bounds];
            draw(painter, hdc, &whole, &dashboard);
        }
        let frame = Duration::from_micros(31_250);
        for (name, joined) in [("sliced", false), ("joined", true)] {
            for (kind, sound) in [("sound", true), ("glide", false)] {
                let mut spent = Duration::ZERO;
                let (mut wanted, mut drawn) = (0_usize, 0_usize);
                for step in 0..FRAMES {
                    // A new reading, as four times a second.
                    if step.is_multiple_of(8) {
                        dashboard.update(sensors.sample());
                    }
                    if sound {
                        let samples: Vec<f32> = (0_u16..4096)
                            .map(|i| {
                                let t = f32::from(i) / 48_000.0;
                                let hz = 80.0
                                    + 40.0
                                        * f32::from(
                                            u8::try_from(step).unwrap(),
                                        );
                                (t * hz * std::f32::consts::TAU).sin() * 0.4
                            })
                            .collect();
                        dashboard.feed_audio(&samples, 48_000, frame);
                    } else {
                        let _ = dashboard.advance(frame);
                    }
                    for painter in &mut painters {
                        let rects = if sound {
                            painter.visualizer_rects(&dashboard)
                        } else {
                            painter.moving_rects(&dashboard)
                        };
                        let rects: Vec<Rect> =
                            rects.into_iter().map(to_rect).collect();
                        wanted += rects.len();
                        let start = Instant::now();
                        let mut changed = sliced(&rects);
                        if joined {
                            changed = join_slices(changed);
                        }
                        drawn += draw(painter, hdc, &changed, &dashboard);
                        spent += start.elapsed();
                    }
                }
                println!(
                    "{name} {kind}: {:?} a frame, {wanted} areas -> {drawn} drawn",
                    spent / FRAMES
                );
            }
        }
        let mut spent = Duration::ZERO;
        for _ in 0..FRAMES {
            dashboard.props.flow(frame);
            for painter in &mut painters {
                let rects = painter.flowing_rects(&dashboard);
                let rects: Vec<Rect> = rects.into_iter().map(to_rect).collect();
                let start = Instant::now();
                draw(painter, hdc, &rects, &dashboard);
                spent += start.elapsed();
            }
        }
        println!("lava: {:?} a frame", spent / FRAMES);
        // SAFETY: pairs the GetDC above.
        let _ = unsafe { ReleaseDC(None, hdc) };
    }

    /// What one widget costs on the primary monitor, in percent of one
    /// core: at the Smooth level and at Light, while its readings keep
    /// changing, and what music (or lava) adds to that at Smooth. `base` is
    /// a real reading.
    fn costs(
        widget: &str,
        looks: &str,
        base: &Snapshot,
    ) -> Result<[f64; 3], String> {
        const TIMES: u8 = 16;
        let text = format!(
            "{looks}\n[[layout]]\nmonitor = \"primary\"\n\
             [[layout.widget]]\n{widget}\nanchor = \"center\"\n\
             [[layout]]\nmonitor = \"*\"\n"
        );
        let settings =
            crate::config::parse(&text).map_err(|e| format!("{e:?}"))?;
        let (mut dashboard, mut painters) = real(&settings);
        dashboard.set_parts(settings.parts.clone());
        dashboard.show_visualizer_demo();
        dashboard.show_discord_demo(crate::widgets::Demo::Names);
        let props = (0..u8::MAX).map(|at| format!("prop {at}"));
        dashboard.props.set_places(props.collect());
        let painter = painters
            .iter_mut()
            .find(|painter| !painter.slots.is_empty())
            .unwrap();
        for slot in 0..painter.slots.len() {
            let placement = painter.slots[slot].placement;
            painter.slots[slot].last = painter.slot_rect(placement, &dashboard);
        }
        let frame = Duration::from_micros(31_250);
        let samples: Vec<f32> = (0_u16..4096)
            .map(|i| (f32::from(i) * 0.02).sin() * 0.4)
            .collect();
        // SAFETY: a DC for the whole screen, released below.
        let hdc = unsafe { GetDC(None) };
        // The first time makes the buffers and the text.
        let whole = painter.dirty_rects(&dashboard);
        let whole: Vec<Rect> = whole.into_iter().map(to_rect).collect();
        draw(painter, hdc, &whole, &dashboard);
        let mut spent = [Duration::ZERO; 6];
        for step in 0..TIMES {
            // A new reading, as four times a second, always moving.
            if step.is_multiple_of(8) {
                let percent = if step == 0 { 70.0 } else { 20.0 };
                let mut reading = base.clone();
                reading.cpu.per_core.fill(percent);
                for gpu in &mut reading.gpus {
                    gpu.usage = Some(percent);
                    gpu.power_percent = Some(percent);
                }
                dashboard.update(reading);
            }
            for (phase, spent) in spent.iter_mut().enumerate() {
                let start = Instant::now();
                let rects = match phase {
                    0 => painter.data_rects(&dashboard),
                    1 => painter.quick_rects(&dashboard),
                    2 => {
                        let _ = dashboard.advance(frame);
                        painter.moving_rects(&dashboard)
                    }
                    3 => {
                        dashboard.feed_audio(&samples, 48_000, frame);
                        painter.visualizer_rects(&dashboard)
                    }
                    4 => {
                        dashboard.props.flow(frame);
                        painter.flowing_rects(&dashboard)
                    }
                    _ => {
                        let _ = dashboard.set_time(crate::widgets::Time {
                            hour: 10,
                            minute: 8,
                            second: step,
                            twelve: false,
                        });
                        painter.clock_rects(&dashboard)
                    }
                };
                if rects.is_empty() {
                    continue;
                }
                let rects: Vec<Rect> = rects.into_iter().map(to_rect).collect();
                draw(painter, hdc, &join_slices(sliced(&rects)), &dashboard);
                *spent = spent.saturating_add(start.elapsed());
            }
        }
        // SAFETY: pairs the GetDC above.
        let _ = unsafe { ReleaseDC(None, hdc) };
        // A share of a second is 100 times that in percent.
        let [reading, quick, glide, sound, lava, clock] =
            spent.map(|all| all.as_secs_f64() * 100.0 / f64::from(TIMES));
        let light = reading + clock;
        let smooth = 3.0f64.mul_add(quick, 32.0f64.mul_add(glide, light));
        let active = 32.0f64.mul_add(sound, 16.0 * lava);
        Ok([smooth, light, active])
    }

    /// What each widget costs on its own in each look, for `COSTS` in the
    /// settings app's page, and what the readings cost. It takes about a
    /// minute. Run with `cargo test --release --bin wallflex bench_widgets
    /// -- --ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark, not a check"]
    fn bench_widgets() {
        const READINGS: u32 = 10;
        const GELS: [&str; 7] =
            ["none", "jelly", "brat", "deco", "pirate", "west", "beach"];
        const PARTS: [&str; 4] = ["cpu", "network", "ram", "ssd"];
        let mut sensors = Sensors::new();
        let mut base = sensors.sample();
        let (mut full, mut quick) = (Duration::ZERO, Duration::ZERO);
        for _ in 0..READINGS {
            std::thread::sleep(Duration::from_millis(100));
            let start = Instant::now();
            base = sensors.sample();
            full += start.elapsed();
            let start = Instant::now();
            let _ = sensors.sample_quick();
            quick += start.elapsed();
        }
        println!("a reading {:?}", full / READINGS);
        println!("a quick one {:?}", quick / READINGS);
        println!("percent of a core: smooth, light, active adds");
        let mut all: Vec<(String, String, String)> = Vec::new();
        for kind in ["cpu", "network", "gpus", "gpu", "info", "discord"] {
            for look in GELS.iter().chain(&["hologram"]) {
                let number = if kind == "gpu" { "\ngpu = 1" } else { "" };
                let widget =
                    format!("kind = \"{kind}\"{number}\nstyle = \"{look}\"");
                all.push((format!("{kind} {look}"), widget, String::new()));
            }
        }
        for (kind, looks) in [
            (
                "visualizer",
                &[
                    "hologram",
                    "turntable",
                    "portable",
                    "cassette",
                    "eight-track",
                    "cd-player",
                ][..],
            ),
            (
                "clock",
                &["sunburst", "flip", "hologram", "orbit", "segments", "dock"],
            ),
        ] {
            for look in GELS.iter().chain(looks) {
                let widget = format!("kind = \"{kind}\"\nstyle = \"{look}\"");
                all.push((format!("{kind} {look}"), widget, String::new()));
            }
        }
        let lava = "kind = \"lamp\"\nstyle = \"jelly\"";
        all.push(("lamp jelly".into(), lava.into(), String::new()));
        for look in GELS.iter().chain(&["hologram", "crt"]) {
            let looks = format!("[panel]\nstyle = \"{look}\"");
            all.push((
                format!("panel {look}"),
                "kind = \"panel\"".into(),
                looks,
            ));
        }
        for look in GELS.iter().chain(&["hologram", "vintage"]) {
            let looks = format!("[youtube]\ntv = \"{look}\"");
            let widget = "kind = \"youtube\"".into();
            all.push((format!("youtube {look}"), widget, looks));
        }
        for part in PARTS {
            let off: Vec<String> = PARTS
                .iter()
                .filter(|other| **other != part)
                .map(|other| format!("{other} = false"))
                .collect();
            let off = off.join("\n");
            let looks = format!("[panel]\ngpus = []\n{off}");
            let widget = "kind = \"panel\"".into();
            all.push((format!("part {part}"), widget, looks));
        }
        for (name, widget, looks) in all {
            match costs(&widget, &looks, &base) {
                Ok([smooth, light, active]) => {
                    println!("{name}: {smooth:.2} {light:.2} {active:.2}");
                }
                Err(error) => println!("{name}: {error}"),
            }
        }
    }
}
