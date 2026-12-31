//! A surface: one window per monitor, between the wallpaper and the
//! desktop icons.

use std::path::Path;

use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, InvalidateRect, ScreenToClient,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetParent, HTTRANSPARENT,
    HWND_TOP, IsWindow, LWA_ALPHA, RegisterClassExW, SW_SHOWNA, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetLayeredWindowAttributes, SetWindowPos,
    ShowWindow, WINDOW_EX_STYLE, WM_DPICHANGED_AFTERPARENT, WM_ERASEBKGND,
    WM_NCHITTEST, WM_PAINT, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
    WS_EX_LAYERED, WS_EX_NOACTIVATE,
};
use windows::core::{PCWSTR, w};

use super::app;
use super::desktop::{DesktopHost, Layout};
use super::layer::{LayerWindow, PictureWindow};
use super::monitors::Monitor;
use super::mouse::Grip;
use super::paint::{Painter, Place};
use super::struct_size;
use super::wallpaper::Picture;
use crate::backdrop::{self, Backdrop, Background, Mapping, View};
use crate::color::Rgb;
use crate::config::Layout as ConfigLayout;
use crate::geometry::{Point, Rect};
use crate::log;
use crate::widgets::{Action, Dashboard, Hold, Widget};

/// Window class for surfaces.
const SURFACE_CLASS: PCWSTR = w!("WallflexSurface");
/// Fully opaque, for the layered-window alpha.
const OPAQUE: u8 = 255;

/// One monitor's window and the painter that paints it.
pub struct Surface {
    /// The window, destroyed on drop.
    hwnd: HWND,
    /// Paints the window.
    painter: Painter,
    /// The picture behind the widgets, in a window of its own.
    picture: Option<PictureWindow>,
    /// The monitor it covers, in desktop pixels.
    monitor: crate::geometry::Rect,
}
impl Surface {
    /// Whether this monitor shows anything that moves with the sound:
    /// the visualizer or a TV with bars, that can be seen.
    pub fn shows_sound(&self, dashboard: &Dashboard) -> bool {
        self.painter.shows_sound(dashboard)
    }

    /// Whether a lava lamp that's on can be seen here.
    pub fn shows_flow(&self, dashboard: &Dashboard) -> bool {
        self.painter.shows_flow(dashboard)
    }

    /// Asks Windows to repaint the lava lamps' bottles.
    pub fn invalidate_flow(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.flowing_rects(dashboard));
    }

    /// The monitor it covers, in desktop pixels.
    pub fn monitor(&self) -> Rect {
        self.monitor
    }

    /// The widgets on it, each TV and player with its own number.
    pub fn widgets(&self) -> impl Iterator<Item = Widget> {
        self.painter.widgets()
    }

    /// Whether this monitor's layout places any widgets.
    pub fn has_widgets(&self) -> bool {
        self.painter.has_widgets()
    }

    /// Whether it has widgets and other windows cover them all.
    pub fn all_hidden(&self) -> bool {
        self.painter.all_hidden()
    }

    /// Stops drawing the widgets `is_covered` (given where each is, in
    /// desktop pixels) says can't be seen, and draws those that can again.
    pub fn hide_covered(
        &mut self,
        dashboard: &Dashboard,
        is_covered: impl Fn(Rect) -> bool,
    ) {
        let corner = Point {
            x: self.monitor.left,
            y: self.monitor.top,
        };
        let covered = |rect: Rect| is_covered(rect.moved_by(corner));
        let shown = self.painter.hide_covered(dashboard, covered);
        self.invalidate_rects(&shown);
    }

    /// The surface's window.
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Whether `hwnd` is one of this surface's windows: its own, its
    /// picture's or a widget's.
    pub fn owns(&self, hwnd: HWND) -> bool {
        self.windows().any(|own| own == hwnd)
    }

    /// The surface's windows, back to front.
    fn windows(&self) -> impl Iterator<Item = HWND> {
        std::iter::once(self.hwnd)
            .chain(self.picture.as_ref().map(PictureWindow::hwnd))
            .chain(self.painter.layers().map(LayerWindow::hwnd))
    }

    /// Whether the window still exists inside `host`. Explorer
    /// restarting destroys it.
    pub fn is_attached(&self, host: &DesktopHost) -> bool {
        // SAFETY: both calls only read window state.
        unsafe {
            IsWindow(Some(self.hwnd)).as_bool()
                && GetParent(self.hwnd).ok() == Some(host.parent)
        }
    }

    /// Moves the window back just below the icons, with its picture and
    /// widgets' windows (if any) in front of it.
    ///
    /// # Errors
    ///
    /// When Windows refuses the z-order change.
    pub fn place_below_icons(
        &self,
        host: &DesktopHost,
    ) -> windows::core::Result<()> {
        // In the raised layout the icons share our parent, so go directly
        // behind them; in the classic one we're alone in the layer. Each
        // window placed goes in front of the ones placed before it.
        let after = match host.layout {
            Layout::Raised => host.icons,
            Layout::Classic => HWND_TOP,
        };
        for hwnd in self.windows() {
            // SAFETY: plain handles and flags; size and position are kept.
            unsafe {
                SetWindowPos(
                    hwnd,
                    Some(after),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            }?;
        }
        Ok(())
    }

    /// Moves the widgets into the monitor's new work area (`work`, in
    /// desktop pixels), repainting where they were and where they go.
    pub fn set_work_area(&mut self, work: Rect, dashboard: &Dashboard) {
        let corner = Point {
            x: self.monitor.left,
            y: self.monitor.top,
        };
        if self.painter.set_work(work.relative_to(corner)) {
            // The old places come from where each widget was last drawn.
            self.invalidate_widgets(dashboard);
        }
    }

    /// Asks Windows to repaint the whole window.
    pub fn invalidate(&self) {
        // SAFETY: plain handle; failure only skips one repaint.
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    /// Asks Windows to repaint just the widgets.
    pub fn invalidate_widgets(&self, dashboard: &Dashboard) {
        for rect in self.painter.dirty_rects(dashboard) {
            // SAFETY: plain handle and rectangle; failure only skips one
            // repaint.
            let _ = unsafe {
                InvalidateRect(Some(self.hwnd), Some(&raw const rect), false)
            };
        }
    }

    /// Asks Windows to repaint the `YouTube` widgets' buttons.
    pub fn invalidate_youtube_highlights(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.youtube_highlight_rects(dashboard));
    }

    /// Asks Windows to repaint the dials of the `YouTube` widgets, the
    /// screen while a new channel's logo shows, and what's being handled
    /// on a player.
    pub fn invalidate_tuning(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.tuning_rects(dashboard));
    }

    /// Asks Windows to repaint what changes while a TV or a panel's
    /// monitor turns on or off.
    pub fn invalidate_power(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.power_rects(dashboard));
    }

    /// Asks Windows to repaint the widgets new data can change: all but
    /// the `YouTube` one and the visualizer, which are repainted when
    /// they change themselves, as a TV or a player is a big picture to
    /// draw.
    pub fn invalidate_data(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.data_rects(dashboard));
    }

    /// Asks Windows to repaint every `widget` on this monitor (and where
    /// it was, if it moved or changed size).
    pub fn invalidate_widget(&self, dashboard: &Dashboard, widget: Widget) {
        self.invalidate_rects(&self.painter.widget_rects(dashboard, widget));
    }

    /// Asks Windows to repaint the clocks.
    pub fn invalidate_clocks(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.clock_rects(dashboard));
    }

    /// Asks Windows to repaint just the parts of the widgets that are
    /// gliding (bars and rings).
    pub fn invalidate_moving(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.moving_rects(dashboard));
    }

    /// Asks Windows to repaint just what a quick reading changed (the
    /// CPU and network).
    pub fn invalidate_quick(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.quick_rects(dashboard));
    }

    /// Asks Windows to repaint the widgets whose highlights
    /// [`Dashboard::set_hover`] changes.
    pub fn invalidate_hoverable(&self, dashboard: &Dashboard) {
        self.invalidate_widget(dashboard, Widget::Discord);
        let highlights = |widget| {
            matches!(
                widget,
                Widget::Guides(_) | Widget::Settings(_) | Widget::Camera(_)
            )
        };
        let rects = self.painter.changed_rects(dashboard, highlights);
        self.invalidate_rects(&rects);
        self.invalidate_rects(&self.painter.panel_key_rects(dashboard));
        self.invalidate_rects(&self.painter.prop_hover_rects());
    }

    /// Where the widgets with hover highlights are, in desktop pixels.
    pub fn hover_zones(&self) -> Vec<Rect> {
        self.on_desktop(self.painter.hover_rects())
    }

    /// The TV's dials that can be turned and the records that can be
    /// scratched, and where they are.
    pub fn holds(&self) -> Vec<(Hold, Grip)> {
        let (holds, rects): (Vec<_>, Vec<_>) =
            self.painter.hold_rects().into_iter().unzip();
        let grip = |(hold, rect)| {
            let round = matches!(hold, Hold::Record(_));
            (hold, Grip { rect, round })
        };
        let places = self.on_desktop(rects);
        holds.into_iter().zip(places).map(grip).collect()
    }

    /// The players' buttons that are only in while the mouse holds them,
    /// in desktop pixels.
    pub fn springs(&self, dashboard: &Dashboard) -> Vec<Rect> {
        self.on_desktop(self.painter.spring_rects(dashboard))
    }

    /// `rects` in this window as desktop pixels; none if it's gone.
    fn on_desktop(&self, rects: Vec<Rect>) -> Vec<Rect> {
        let mut origin = POINT::default();
        // SAFETY: `origin` is a valid place for the call to update.
        if !unsafe { ClientToScreen(self.hwnd, &raw mut origin) }.as_bool() {
            return Vec::new();
        }
        let shift = Point {
            x: origin.x.saturating_neg(),
            y: origin.y.saturating_neg(),
        };
        rects.into_iter().map(|r| r.relative_to(shift)).collect()
    }

    /// Each `YouTube` widget: all of it, and the part the video covers,
    /// in desktop pixels.
    pub fn youtube_rects(&self, dashboard: &Dashboard) -> Vec<(Rect, Rect)> {
        let corner = Point {
            x: self.monitor.left.saturating_neg(),
            y: self.monitor.top.saturating_neg(),
        };
        self.painter
            .youtube_rects(dashboard)
            .into_iter()
            .map(|(whole, video)| {
                (whole.relative_to(corner), video.relative_to(corner))
            })
            .collect()
    }

    /// Asks Windows to repaint the visualizer and a TV's bars.
    pub fn invalidate_visualizer(&self, dashboard: &Dashboard) {
        self.invalidate_rects(&self.painter.visualizer_rects(dashboard));
    }

    /// Asks Windows to repaint `rects` (client pixels).
    fn invalidate_rects(&self, rects: &[RECT]) {
        for rect in rects {
            // SAFETY: plain handle and rectangle; failure only skips one
            // frame.
            let _ = unsafe {
                InvalidateRect(Some(self.hwnd), Some(&raw const *rect), false)
            };
        }
    }

    /// What a click at `screen` (desktop pixels) would do, if anything.
    pub fn hit_test(&self, screen: POINT) -> Option<Action> {
        let mut point = screen;
        // SAFETY: `point` is a valid place for the call to update.
        if !unsafe { ScreenToClient(self.hwnd, &raw mut point) }.as_bool() {
            return None;
        }
        self.painter.hit_test((point.x, point.y))
    }

    /// Handles `WM_PAINT`.
    pub fn paint(&mut self, dashboard: &Dashboard) {
        self.painter.paint(self.hwnd, dashboard);
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this object. It may already be
        // gone if Explorer restarted, so failure is expected and ignored.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Registers the surface window class. Call once at startup.
///
/// # Errors
///
/// When the class can't be registered.
pub fn register_class(instance: HINSTANCE) -> windows::core::Result<()> {
    let class = WNDCLASSEXW {
        cbSize: struct_size::<WNDCLASSEXW>(),
        lpfnWndProc: Some(surface_proc),
        hInstance: instance,
        lpszClassName: SURFACE_CLASS,
        ..Default::default()
    };
    // SAFETY: `class` is fully initialised and its strings are constants.
    if unsafe { RegisterClassExW(&raw const class) } == 0 {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// Creates a surface covering `monitor` (desktop coordinates) inside
/// `host`, just below the icons, showing `backdrop` behind `layout`'s
/// widgets, with its picture (the file, and how it's placed here), if
/// any.
///
/// # Errors
///
/// When the windows or the painter can't be created or placed.
pub fn create(
    host: &DesktopHost,
    monitor: &Monitor,
    instance: HINSTANCE,
    (backdrop, picture): (&Backdrop, Option<(&Path, View)>),
    layout: Option<&ConfigLayout>,
) -> windows::core::Result<Surface> {
    let mut origin = POINT::default();
    // SAFETY: `origin` is a valid place for the call to write to.
    if !unsafe { ClientToScreen(host.parent, &raw mut origin) }.as_bool() {
        return Err(windows::core::Error::from_thread());
    }
    let area = monitor.rect.relative_to(Point {
        x: origin.x,
        y: origin.y,
    });

    // The painter works in the surface's own coordinates: (0, 0) is the
    // monitor's top-left.
    let corner = Point {
        x: monitor.rect.left,
        y: monitor.rect.top,
    };
    let place = Place {
        bounds: monitor.rect.relative_to(corner),
        work: monitor.work.relative_to(corner),
        origin: Point {
            x: area.left,
            y: area.top,
        },
    };
    let painter = Painter::new(backdrop, place, layout)?;

    // The raised layout needs a layered window to composite between
    // Explorer's own children (this is also why the manifest declares
    // Windows 8+), and so does a background that lets the wallpaper
    // through.
    let layered = host.layout == Layout::Raised || backdrop.layered();
    let ex_style = if layered {
        WS_EX_NOACTIVATE | WS_EX_LAYERED
    } else {
        WS_EX_NOACTIVATE | WINDOW_EX_STYLE::default()
    };

    // SAFETY: the class is registered, the strings are constants and the
    // parent is a live window found just before.
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            SURFACE_CLASS,
            w!("Wallflex"),
            WS_CHILD | WS_CLIPSIBLINGS,
            area.left,
            area.top,
            area.width(),
            area.height(),
            Some(host.parent),
            None,
            Some(instance),
            None,
        )
    }?;
    // From here on, dropping `surface` destroys the window.
    let mut surface = Surface {
        hwnd,
        painter,
        picture: None,
        monitor: monitor.rect,
    };

    if layered {
        // A transparent surface is fully see-through (its children would
        // be too, which is why the picture and widgets are its siblings).
        let alpha = match backdrop.background {
            Background::Transparent => 0,
            Background::Color(_) => OPAQUE,
        };
        // SAFETY: our own layered window; plain values.
        unsafe {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA)
        }?;
    }
    // The picture file stays open until it's painted, below.
    let mut pending = None;
    if backdrop.layered() {
        if let Some((path, view)) = picture {
            let place = (monitor.rect, area);
            match prepare_picture((host.parent, instance), path, view, place) {
                Ok(Some((window, picture, mapping))) => {
                    surface.picture = Some(window);
                    pending = Some((picture, mapping));
                }
                // None of it reaches this monitor.
                Ok(None) => {}
                Err(error) => {
                    log!("can't show {}: {error}", path.display());
                }
            }
        }
        let layers = (0..surface.painter.widget_count())
            .map(|_| LayerWindow::create(host.parent, instance))
            .collect::<windows::core::Result<Vec<_>>>()?;
        surface.painter.attach_layers(layers);
    }
    surface.place_below_icons(host)?;
    // SAFETY: our own window. The result is the previous visibility, not
    // an error, so it's deliberately ignored.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNA) };
    if let (Some(window), Some((picture, mapping))) =
        (&surface.picture, pending)
    {
        let matte = match backdrop.background {
            Background::Color(color) => color,
            Background::Transparent => Rgb::BLACK,
        };
        if let Err(error) = window.show(|dc| picture.paint(dc, mapping, matte))
        {
            log!("can't draw the picture: {error}");
        }
    }
    Ok(surface)
}

/// What [`prepare_picture`] gives: the window, the open picture and
/// where it goes in the window.
type Prepared = (PictureWindow, Picture, Mapping);

/// Opens the picture at `path` and makes a (hidden, unpainted) window
/// for its part on a monitor at `monitor` (desktop pixels) and `area`
/// (parent client pixels), placed by `view`. `None` if none of it
/// reaches this monitor.
fn prepare_picture(
    (parent, instance): (HWND, HINSTANCE),
    path: &Path,
    view: View,
    (monitor, area): (Rect, Rect),
) -> Result<Option<Prepared>, String> {
    let picture = Picture::open(path)?;
    let Some(mapping) = backdrop::map(&view, picture.size(), monitor) else {
        return Ok(None);
    };
    let corner = Point {
        x: mapping.dest.left,
        y: mapping.dest.top,
    };
    // The window covers just the picture, so it draws at (0, 0).
    let local = Mapping {
        dest: mapping.dest.relative_to(corner),
        ..mapping
    };
    let monitor_corner = Point {
        x: area.left,
        y: area.top,
    };
    let rect = mapping.dest.moved_by(monitor_corner);
    let window = PictureWindow::create(parent, instance, rect)?;
    Ok(Some((window, picture, local)))
}

/// Window procedure for surfaces.
unsafe extern "system" fn surface_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            if app::paint_surface(hwnd) {
                return LRESULT(0);
            }
        }
        // WM_PAINT covers the whole window; skipping the erase avoids a
        // flash of the class background.
        WM_ERASEBKGND => return LRESULT(1),
        // Moved to a monitor with different scaling: redo the panel.
        WM_DPICHANGED_AFTERPARENT => {
            // SAFETY: plain handle; failure only skips one repaint.
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            return LRESULT(0);
        }
        // Let clicks fall through to the desktop.
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT.try_into().unwrap_or(-1)),
        _ => {}
    }
    // SAFETY: forwards the message unchanged, as Win32 requires.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
