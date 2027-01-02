//! The widgets: CPU thread columns, the network graph and the GPU rings,
//! redrawn natively from the user's wallpaper designs (`cpu-cores.js`,
//! `net-graph.js`, `gpu-rings.js` and their CSS).
//!
//! Sizes are in design units: 1 unit = 0.1% of the monitor's height (the
//! wallpaper's 0.1vh), which is also the line weight. Shapes go to a
//! [`Canvas`]; text comes back as [`Label`]s for GDI to draw on top.

mod book;
mod camera;
mod clock;
mod colors;
mod deco;
mod discord;
mod gel;
mod guides;
mod loading;
mod meter;
mod motion;
mod own;
mod pane;
mod pen;
mod projector;
mod props;
mod readings;
mod rustic;
mod screens;
mod settings;
#[cfg(test)]
mod tests;
mod turning;
mod tvs;
mod visualizer;
mod weather;
mod youtube;

pub use book::Look as BookLook;
pub use camera::CameraLook;
pub use clock::{Look as ClockLook, Time};
pub use colors::{Colors, WOODS, Wood, materials};
pub use discord::{Action, Demo};
pub use gel::Gel;
pub use motion::{Ease, Glide};
pub use own::{
    Files as StyleFiles, Own, all as own_styles, broken as broken_styles,
    load as load_styles, named as own_style, not_a_style,
    stamps as style_stamps,
};
pub use pane::{Content, Glass};
use pen::Pen;
pub use props::{Books, Kept as KeptProps, Prop, Shown};
use readings::{draw_ring_chart, ring_reading};
pub use screens::Kept as KeptScreens;
pub use weather::Look as WeatherLook;
/// Something that can be held with the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// One of the TV's dials.
    Dial(Knob),
    /// The record on the player with this number.
    Record(u8),
}

pub use youtube::guide::{
    Guide, PAPER as GUIDE_PAPER, SKIN as GUIDE_SKIN, Spot as GuideSpot,
    VIDEO as VIDEO_UNITS, color_hand,
};
use youtube::power::{Power, draw_tube};
pub use youtube::remote::{
    Key as RemoteKey, PLACE as REMOTE_PLACE, Pressed, Remote,
    SIZE as REMOTE_SIZE, SKIN as REMOTE_SKIN, SLIDE as REMOTE_SLIDE,
};
pub use youtube::{
    DEFAULT_WIDTH as YOUTUBE_DEFAULT_WIDTH, Knob, Press, Turn,
    WIDTH_RANGE as YOUTUBE_WIDTH_RANGE,
};

use std::collections::VecDeque;
use std::time::Duration;

use crate::canvas::{Area, Canvas, Paint};
use crate::color::Rgb;
use crate::media::{AppCommand, Target, Works};
use crate::player::Track;
use crate::sensors::{Network, PERCENT_MAX, Snapshot, u64_to_f64};

/// Design units per monitor height.
pub const UNITS_PER_HEIGHT: f64 = 1_000.0;

/// The ink colour (the wallpaper's `currentColor`).
const INK: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};
/// Opacity of secondary text (labels, meta).
const QUIET: f64 = 0.55;
/// Opacity of the CPU column outlines and the graph's baseline.
const TRACK: f64 = 0.25;
/// Opacity of the graph's dashed halfway line.
const GRID: f64 = 0.12;
/// The line weight, in units.
const WEIGHT: f64 = 1.0;

/// Width of one widget column (19.5vh).
const COLUMN_W: f64 = 195.0;
/// Gap between widget columns (4.25vh).
const COLUMN_GAP: f64 = 42.5;
/// Gap between widget rows (1.6vh).
const ROW_GAP: f64 = 16.0;
/// Heading text size (1.05vh).
const HEAD_SIZE: f64 = 10.5;
/// Where a widget's body starts, below its heading (heading + 1vh).
const BODY_TOP: f64 = 23.0;
/// Baseline of heading text.
const HEAD_BASELINE: f64 = 9.0;
/// Text that's missing.
const MISSING: &str = "--";

/// CPU: height of the columns area (7.5vh).
const CPU_COLS_H: f64 = 75.0;
/// CPU: gap between cores (0.7vh).
const CPU_CORE_GAP: f64 = 7.0;
/// CPU: gap between a core's two threads (0.25vh).
const CPU_PAIR_GAP: f64 = 2.5;
/// CPU: gap between columns and their label (0.6vh).
const CPU_LABEL_GAP: f64 = 6.0;
/// CPU: core label size (0.9vh).
const CPU_LABEL_SIZE: f64 = 9.0;
/// CPU: inset of the fill inside its outline (0.2vh).
const CPU_FILL_INSET: f64 = 2.0;
/// Windows numbers a core's two threads next to each other.
const THREADS_PER_CORE: usize = 2;

/// How quickly the graph's scale follows a new peak (time constant).
const NET_PEAK_EASE: Duration = Duration::from_millis(400);
/// Network readings a second at most (the graph's resolution).
const NET_READINGS_PER_SECOND: usize = 4;
/// Network: seconds of history shown unless the config says otherwise.
pub const NET_DEFAULT_SECONDS: u32 = 30;
/// Network: opacity of the fill under the download line.
const NET_DOWN_FILL: f64 = 0.3;
/// Network: opacity of the fill under the upload line.
const NET_UP_FILL: f64 = 0.25;
/// Network: the rounded line has a point at least this often (units),
/// about a pixel at 4K, so its curves look smooth.
const NET_CURVE_STEP: f64 = 0.5;
/// Network: most points the rounded line adds between two readings.
const NET_CURVE_MAX_STEPS: u32 = 8;
/// Network: plot top, inside the graph.
const NET_TOP: f64 = 2.0;
/// Network: plot height.
const NET_H: f64 = 70.0;
/// Network: graph height including its labels.
const NET_GRAPH_H: f64 = 86.0;
/// Network: graph text size.
const NET_TEXT: f64 = 8.0;
/// Network: dash and gap of the halfway line.
const NET_DASH: (f64, f64) = (2.0, 3.0);
/// Network: the scale never drops below 1 Mbps, so idle traffic is flat.
const NET_MIN_PEAK_KBPS: f64 = 1_000.0;
/// Network: kbit/s per Mbit/s.
const KBPS_PER_MBPS: f64 = 1_000.0;
/// Network: drop the decimal at 100 Mbps and up.
const WHOLE_MBPS_FROM: f64 = 100.0;
/// Network: upload colour.
const NET_UP_COLOR: Rgb = Rgb {
    r: 0xA8,
    g: 0xE6,
    b: 0xFF,
};
/// Network: width of one heading slot. Narrower than the wallpaper's
/// 7.3vh because Bahnschrift is wider than its font.
const NET_SLOT_W: f64 = 70.0;
/// Network: heading readout size, a little under the heading so both
/// readouts fit beside "NETWORK".
const NET_META_SIZE: f64 = 9.5;
/// Network: colour key width (0.9vh) and gap after it.
const KEY_W: f64 = 9.0;
/// Gap after a colour key.
const KEY_GAP: f64 = 3.0;

/// Rings: chart size (7.8vh).
const RING_SIZE: f64 = 78.0;
/// Rings: the wallpaper's SVG viewBox size, for converting its numbers.
const RING_VIEW: f64 = 168.0;
/// Rings: outer radius in viewBox units.
const RING_OUTER_R: f64 = 78.0;
/// Rings: gap between rings in viewBox units.
const RING_GAP: f64 = 11.0;
/// Rings: space above the charts for the GPU names (1.2vh).
const RING_NAME_ROOM: f64 = 12.0;
/// Rings: gap between ring and legend (0.8vh).
const LEGEND_GAP: f64 = 8.0;
/// Rings: legend row height.
const LEGEND_ROW_H: f64 = 17.0;
/// Rings: legend label column width (3.6vh) and column gap (0.45vh).
const LEGEND_LABEL_W: f64 = 36.0;
/// Gap between legend columns.
const LEGEND_COL_GAP: f64 = 4.5;
/// Rings: model name size and baseline, converted from the viewBox.
const MODEL_SIZE: f64 = 24.0 * RING_SIZE / RING_VIEW;
/// Baseline of the model name, relative to the ring's top.
const MODEL_BASELINE: f64 = -8.0 * RING_SIZE / RING_VIEW;
/// Series name size, converted from the viewBox.
const SERIES_SIZE: f64 = 15.0 * RING_SIZE / RING_VIEW;
/// Baseline of the series name, relative to the ring's top.
const SERIES_BASELINE: f64 = 11.0 * RING_SIZE / RING_VIEW;
/// Rings: charts per row (two fit in the block's width).
const RINGS_PER_ROW: usize = 2;
/// Rings: empty temperature ring, °C (a GPU never runs cooler).
const TEMP_MIN: f64 = 20.0;
/// Rings: full temperature ring if the driver reports no limit, °C.
const TEMP_MAX_FALLBACK: f64 = 100.0;
/// Rings: full fan ring if the driver reports no limit, RPM.
const FAN_MAX_FALLBACK: f64 = 3_000.0;

/// The rings, outer to inner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ring {
    /// GPU use.
    Load,
    /// VRAM in use.
    Vram,
    /// Temperature.
    Temp,
    /// Power vs the card's limit.
    Power,
    /// Fan speed.
    Fan,
}

impl Ring {
    /// Outer to inner.
    const ALL: [Self; 5] =
        [Self::Load, Self::Vram, Self::Temp, Self::Power, Self::Fan];

    /// Legend label.
    fn label(self) -> &'static str {
        match self {
            Self::Load => "LOAD",
            Self::Vram => "VRAM",
            Self::Temp => "TEMP",
            Self::Power => "POWER",
            Self::Fan => "FAN",
        }
    }

    /// Ring colour.
    fn color(self) -> Rgb {
        let (r, g, b) = match self {
            Self::Load => (0xA8, 0xE6, 0xFF),
            Self::Vram => (0xCD, 0xBD, 0xFF),
            Self::Temp => (0xFF, 0xD3, 0xA1),
            Self::Power => (0xFF, 0xB0, 0xB8),
            Self::Fan => (0xB4, 0xF0, 0xCC),
        };
        Rgb { r, g, b }
    }
}

/// How text lines up with its x position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// x is the left edge.
    Left,
    /// x is the right edge.
    Right,
    /// x is the centre.
    Center,
}

/// A piece of text for GDI to draw, in pixels relative to the widgets.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// Horizontal position (see `align`).
    pub x: f64,
    /// Baseline.
    pub y: f64,
    /// Font size (em height), in pixels.
    pub size: f64,
    /// Colour, already mixed with the background for its opacity. On a
    /// see-through widget (drawn on black) that makes it premultiplied.
    pub color: Rgb,
    /// Opacity, 0.0 to 1.0.
    pub alpha: f64,
    /// The typeface.
    pub face: Face,
    /// Alignment.
    pub align: Align,
    /// The text.
    pub text: String,
    /// Only draw inside this area (pixels), if set: for text that
    /// scrolls through a box.
    pub clip: Option<Area>,
}

/// What a label is set in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    /// Bahnschrift, as most widgets are.
    #[default]
    Plain,
    /// Georgia, for the newspaper.
    Serif,
    /// Georgia in bold.
    SerifBold,
}

/// A widget that can be placed on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Widget {
    /// Everything below in one block: CPU and network side by side,
    /// the GPU rings under them, then RAM and SSD temperatures. The number
    /// tells the ones on the desktop apart, from 0.
    Panel(u8),
    /// CPU thread columns.
    Cpu,
    /// Network graph.
    Network,
    /// Every GPU's ring chart, two per row.
    Gpus,
    /// One GPU's ring chart (0 = the first GPU, in PCI slot order).
    Gpu(usize),
    /// RAM use with a bar, and SSD temperatures.
    Info,
    /// Discord: your call, notifications and more.
    Discord,
    /// One of the plain ones above on a pane of glass or plastic.
    Pane(Content, Glass),
    /// Music visualizer: bars for what's playing. 0 is plain bars. In the
    /// settings, 1 is the first of the record and tape players in use, and
    /// so on; on the desktop each player has its own number.
    Visualizer(u8),
    /// A book that opens the guides reader.
    Guides(BookLook),
    /// A gear or a book that opens the settings app.
    Settings(BookLook),
    /// A security camera that turns the PC's camera on and off.
    Camera(CameraLook),
    /// A clock.
    Clock(ClockLook),
    /// The weather.
    Weather(WeatherLook),
    /// Something for the desk or shelf. The number tells the ones on the
    /// desktop apart, from 0.
    Prop(Prop, u8),
    /// A `YouTube` video this many units wide, and any TV round it. The
    /// second number tells the TVs on the desktop apart, from 0.
    Youtube(u16, u8),
}

impl Widget {
    /// The widget itself, without any pane it's on.
    pub fn bare(self) -> Self {
        match self {
            Self::Pane(content, _) => content.widget(),
            bare => bare,
        }
    }
}

/// How big a monitor's lamp's glow is, as a share of the lamp.
const LAMP_GLOW: f64 = 2.6;
/// How strong the glow is, at its widest and closer in.
const LAMP_GLOW_ALPHA: f64 = 0.14;
/// The lamp's colours: lit, and its bright middle.
const LAMP_COLORS: (Rgb, Rgb) = (
    Rgb {
        r: 0x5C,
        g: 0xD6,
        b: 0x3A,
    },
    Rgb {
        r: 0xD9,
        g: 0xFF,
        b: 0xC9,
    },
);
/// The size of that middle, as a share of the lamp.
const LAMP_MIDDLE: f64 = 0.45;
/// How much darker a monitor's button is while it's pressed, and lighter
/// under the pointer.
const KEY_SHADES: (f64, f64) = (0.3, 0.2);
/// The button's edge, which stays as it is, in units.
const KEY_EDGE: f64 = 1.2;

/// All of a widget of this size.
fn whole((width, height): (f64, f64)) -> Area {
    Area {
        x0: 0.0,
        y0: 0.0,
        x1: width,
        y1: height,
    }
}

/// Where the panel's picture is on a monitor round one `height` tall.
fn panel_screen(spec: &crate::crt::Spec, height: f64) -> Area {
    let (x0, y0) = spec.spot();
    Area {
        x0,
        y0,
        x1: x0 + PANEL_W,
        y1: y0 + height,
    }
}

/// Draws what `power` changes on a monitor's case, round a panel `height`
/// tall: its lamp, and its button, which the mouse may be over (`pointed`).
fn draw_power(
    pen: &mut Pen<'_, '_>,
    spec: &crate::crt::Spec,
    height: f64,
    power: Power,
    pointed: bool,
) {
    if let Some(lamp) = spec.lamp(height).filter(|_| !power.is_off()) {
        let (lit, bright) = LAMP_COLORS;
        let (at, radius) = (lamp.centre, lamp.radius);
        let halfway = f64::midpoint(1.0, LAMP_GLOW);
        pen.circle(at, radius * LAMP_GLOW, lit, LAMP_GLOW_ALPHA);
        pen.circle(at, radius * halfway, lit, LAMP_GLOW_ALPHA);
        pen.circle(at, radius, lit, 1.0);
        pen.circle(at, radius * LAMP_MIDDLE, bright, 1.0);
    }
    let shade = if power.is_pressed() {
        Some((Rgb::BLACK, KEY_SHADES.0))
    } else {
        pointed.then_some((INK, KEY_SHADES.1))
    };
    if let Some(key) = spec.power(height)
        && let Some((color, alpha)) = shade
    {
        shade_key(pen, key, (color, alpha));
    }
}

/// Lightens or darkens a monitor's `key`, inside its edge.
fn shade_key(pen: &mut Pen<'_, '_>, key: Area, (color, alpha): (Rgb, f64)) {
    let face = Area {
        x0: key.x0 + KEY_EDGE,
        y0: key.y0 + KEY_EDGE,
        x1: key.x1 - KEY_EDGE,
        y1: key.y1 - KEY_EDGE,
    };
    pen.fill(face, Paint { color, alpha });
}

/// The graph's scale counts as settled within this share of the peak.
const NET_PEAK_SETTLED: f64 = 0.002;
/// Room around a moving part, so its smoothed edges repaint too.
const MOVING_MARGIN: f64 = 1.0;
/// Room around a panel block (the CPU, network, a GPU chart, the info
/// row) when deciding whether a repaint reaches it: smoothed edges and
/// text that pokes out a little. Blocks are `ROW_GAP` or `COLUMN_GAP`
/// apart, so this never pulls in a neighbour.
const BLOCK_MARGIN: f64 = 4.0;
/// Top of the RAM bar, under the RAM text.
const RAM_BAR_TOP: f64 = HEAD_SIZE * 1.4;
/// Thickness of the RAM bar.
const RAM_BAR_H: f64 = 3.0;
/// Gap between the RAM bar's sections, one per stick (0.3vh).
const RAM_BAR_GAP: f64 = 3.0;
/// Height of the RAM/SSD row, bar included.
const INFO_H: f64 = RAM_BAR_TOP + RAM_BAR_H;
/// The RAM bar's section colours, one per stick, as the wallpaper's.
const STICK_COLORS: [Rgb; 4] = [
    Rgb {
        r: 0xA8,
        g: 0xE6,
        b: 0xFF,
    },
    Rgb {
        r: 0xCD,
        g: 0xBD,
        b: 0xFF,
    },
    Rgb {
        r: 0xFF,
        g: 0xD3,
        b: 0xA1,
    },
    Rgb {
        r: 0xB4,
        g: 0xF0,
        b: 0xCC,
    },
];
/// Height of one GPU ring chart, names included.
const GPU_CHART_H: f64 = RING_NAME_ROOM + RING_SIZE;

/// A clickable area of a drawn widget, in pixels from its top-left.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The area.
    pub area: Area,
    /// What a click there does.
    pub action: Action,
}

/// What drawing a widget produced besides its pixels.
#[derive(Default)]
pub struct Drawing {
    /// Text for GDI to draw on top.
    pub labels: Vec<Label>,
    /// Clickable areas, later ones on top.
    pub hits: Vec<Hit>,
}

/// What the widgets show: the latest reading plus the network history.
#[derive(Default)]
pub struct Dashboard {
    /// The latest reading.
    snapshot: Snapshot,
    /// The last [`Dashboard::net_span`] network readings, oldest first.
    net: VecDeque<Network>,
    /// The Discord widget's state.
    discord: discord::DiscordUi,
    /// The CPU columns' glide to the latest reading.
    motion: motion::Motion,
    /// The GPU rings' and RAM bar's glide (their readings come less
    /// often, so their glides can be longer).
    slow_motion: motion::Motion,
    /// The music visualizer's bars.
    visualizer: visualizer::Visualizer,
    /// Network readings per sample kept: 2 when readings come twice a
    /// second, so the graph still spans its full time.
    net_copies: usize,
    /// How long the graph takes to slide one reading along; `None` when
    /// it steps.
    net_scroll: Option<Duration>,
    /// How far the newest reading has slid in, 0 to 1 (1 = in place).
    net_phase: f64,
    /// The graph's scale as drawn, easing toward the real peak.
    net_peak: f64,
    /// Internet download speed from the config (kbit/s), if set.
    net_limit_kbps: Option<f64>,
    /// Seconds of history the graph shows; 0 means
    /// [`NET_DEFAULT_SECONDS`].
    net_seconds: u32,
    /// Which parts show.
    parts: Parts,
    /// Glide frames so far.
    frame: u32,
    /// The graph moves every this many frames.
    net_every: u32,
    /// The rings and RAM bar move every this many frames.
    slow_every: u32,
    /// Time the graph has waited for its frame.
    net_wait: Duration,
    /// Time the rings and RAM bar have waited for theirs.
    slow_wait: Duration,
    /// Which groups moved on the last frame: CPU columns, graph, rings
    /// and RAM bar. Only they need repainting.
    stepped: (bool, bool, bool),
    /// The guides or settings widget the pointer is over, as what a click
    /// on it would do.
    pointed: Option<Action>,
    /// The time the clocks show.
    time: Time,
    /// The time the clocks showed before.
    time_before: Time,
    /// The things on the desk and shelf.
    pub props: props::Props,
    /// The weather, for its widget, the TVs and the panel.
    pub weather: crate::weather::Weather,
    /// The monitor the panel is shown on, if any.
    monitor: Option<crate::crt::Monitor>,
    /// Whether the monitor round each panel is on.
    pub screens: screens::Screens,
    /// The `YouTube` widget's state.
    pub tvs: tvs::Tvs,
    /// The TV on the monitor of each record and tape player, by the
    /// player's number less one.
    pairs: Vec<Option<usize>>,
    /// The music app the players can work, if one has something on.
    app: Option<Track>,
    /// Whether a record that works it is held.
    app_held: bool,
    /// What the players are set to work.
    works: Works,
    /// What each player worked last, plain bars first.
    targets: Vec<Target>,
}

/// Which parts the panel shows (the config's `[panel]`). By default
/// everything detected on this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one independent switch per part, as the config has them"
)]
pub struct Parts {
    /// CPU thread columns.
    pub cpu: bool,
    /// Network graph.
    pub network: bool,
    /// RAM line and bar.
    pub ram: bool,
    /// SSD temperatures.
    pub ssd: bool,
    /// Which GPUs (0 = the first); `None` shows every one detected.
    pub gpus: Option<Vec<usize>>,
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            cpu: true,
            network: true,
            ram: true,
            ssd: true,
            gpus: None,
        }
    }
}

/// Where the panel's parts go, from [`Parts`] and the hardware found.
struct PanelLayout {
    /// The CPU block's left edge, if shown.
    cpu: Option<f64>,
    /// The network block's left edge, if shown.
    network: Option<f64>,
    /// Top of the GPU charts.
    gpus_top: f64,
    /// The GPUs shown, by index into the reading.
    gpus: Vec<usize>,
    /// Top of the RAM/SSD row, if shown.
    info_top: Option<f64>,
    /// The panel's height.
    height: f64,
}

/// How the bars, rings and graph move, from the performance level.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// The CPU columns' glide.
    pub glide: Glide,
    /// The GPU rings' and RAM bar's glide.
    pub slow_glide: Glide,
    /// How long the graph takes to slide one reading along; `None`
    /// steps.
    pub net_scroll: Option<Duration>,
    /// Quick readings a second (for the graph's span).
    pub readings_per_second: usize,
    /// The graph moves every this many glide frames.
    pub net_every: u32,
    /// The rings and RAM bar move every this many glide frames.
    pub slow_every: u32,
}

impl Dashboard {
    /// Takes in a new reading.
    pub fn update(&mut self, snapshot: Snapshot) {
        let before = self.shown();
        if let Some(network) = snapshot.network {
            self.net_phase = if self.net_scroll.is_some() { 0.0 } else { 1.0 };
            for _ in 0..self.net_copies.max(1) {
                self.net.push_back(network);
            }
            self.trim_net();
        }
        self.snapshot = snapshot;
        let target = self.target();
        // Each group restarts only when its own values changed, so a
        // quick (CPU-only) reading doesn't cut the rings' glide short.
        let ram_moved = (before.ram - target.ram).abs() > f64::EPSILON;
        if before.rings != target.rings || ram_moved {
            self.slow_motion.restart(before.clone());
        }
        if before.cores == target.cores {
            self.motion.settle();
        } else {
            self.motion.restart(before);
        }
    }

    /// Moves the bars and rings on by `elapsed`. Returns whether they're
    /// still moving (repaint the [`Dashboard::moving_areas`] until not).
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        self.frame = self.frame.wrapping_add(1);
        // Each group moves (and repaints) on its own frames: the CPU
        // columns every frame, the slower graph and rings less often,
        // catching up on the time in between.
        self.stepped.0 = self.motion.is_moving();
        let _ = self.motion.advance(elapsed);
        self.net_wait = self.net_wait.saturating_add(elapsed);
        self.stepped.1 = false;
        if self.frame.is_multiple_of(self.net_every.max(1)) {
            self.stepped.1 = self.net_moving();
            let waited = std::mem::take(&mut self.net_wait);
            self.advance_net(waited);
        }
        self.slow_wait = self.slow_wait.saturating_add(elapsed);
        self.stepped.2 = false;
        if self.frame.is_multiple_of(self.slow_every.max(1)) {
            self.stepped.2 = self.slow_motion.is_moving();
            let waited = std::mem::take(&mut self.slow_wait);
            let _ = self.slow_motion.advance(waited);
        }
        self.is_moving()
    }

    /// Slides the network graph and eases its scale on by `elapsed`.
    fn advance_net(&mut self, elapsed: Duration) {
        if let Some(scroll) = self.net_scroll.filter(|s| !s.is_zero()) {
            let step = elapsed.as_secs_f64() / scroll.as_secs_f64();
            self.net_phase = (self.net_phase + step).min(1.0);
            // Ease the scale toward the peak, the same at any frame rate.
            let ease = 1.0
                - (-elapsed.as_secs_f64() / NET_PEAK_EASE.as_secs_f64()).exp();
            self.net_peak += (self.net_peak_target() - self.net_peak) * ease;
        }
    }

    /// Whether the bars and rings are gliding to a new reading.
    pub fn is_moving(&self) -> bool {
        self.motion.is_moving()
            || self.slow_motion.is_moving()
            || self.net_moving()
    }

    /// Whether the network graph is still sliding or rescaling.
    fn net_moving(&self) -> bool {
        self.net_scroll.is_some()
            && (self.net_phase < 1.0
                || (self.net_peak - self.net_peak_target()).abs()
                    > self.net_peak_target() * NET_PEAK_SETTLED)
    }

    /// The highest reading in the graph: the scale it's heading for.
    fn net_peak_target(&self) -> f64 {
        self.net
            .iter()
            .flat_map(|n| [n.down_kbps, n.up_kbps])
            .fold(NET_MIN_PEAK_KBPS, f64::max)
    }

    /// The scale to draw the graph at.
    fn net_peak_shown(&self) -> f64 {
        if self.net_scroll.is_some() && self.net_peak > 0.0 {
            self.net_peak
        } else {
            self.net_peak_target()
        }
    }

    /// Sets how the bars, rings and graph move ([`Pace`]).
    pub fn set_pace(&mut self, pace: Pace) {
        self.motion.set_glide(pace.glide);
        self.slow_motion.set_glide(pace.slow_glide);
        self.net_scroll = pace.net_scroll;
        self.net_phase = 1.0;
        self.net_peak = self.net_peak_target();
        self.net_every = pace.net_every.max(1);
        self.slow_every = pace.slow_every.max(1);
        let per_second =
            pace.readings_per_second.clamp(1, NET_READINGS_PER_SECOND);
        self.net_copies =
            NET_READINGS_PER_SECOND.checked_div(per_second).unwrap_or(1);
    }

    /// Sets which parts show.
    pub fn set_parts(&mut self, parts: Parts) {
        self.parts = parts;
    }

    /// The GPUs to show, by index into the reading.
    fn shown_gpus(&self) -> Vec<usize> {
        let count = self.snapshot.gpus.len();
        match &self.parts.gpus {
            None => (0..count).collect(),
            Some(wanted) => {
                wanted.iter().copied().filter(|i| *i < count).collect()
            }
        }
    }

    /// Where the panel's parts go. The top row holds the CPU and network
    /// blocks that are shown, left to right; then the GPU charts; then
    /// the RAM/SSD row. Hidden parts leave no gap.
    fn panel_layout(&self) -> PanelLayout {
        let parts = &self.parts;
        let mut x = 0.0;
        let cpu = parts.cpu.then(|| {
            let left = x;
            x += COLUMN_W + COLUMN_GAP;
            left
        });
        let network = parts.network.then_some(x);
        let mut y = 0.0;
        if cpu.is_some() || network.is_some() {
            let row = (BODY_TOP + CPU_COLS_H).max(BODY_TOP + NET_GRAPH_H);
            y = row + ROW_GAP;
        }
        let gpus = self.shown_gpus();
        let gpus_top = y;
        let (_, gpus_h) = gpus_size(gpus.len());
        if gpus_h > 0.0 {
            y = gpus_top + gpus_h + ROW_GAP;
        }
        let info_top = (parts.ram || parts.ssd).then_some(y);
        let height = match info_top {
            Some(top) => top + INFO_H,
            None => (y - ROW_GAP).max(0.0),
        };
        PanelLayout {
            cpu,
            network,
            gpus_top,
            gpus,
            info_top,
            height,
        }
    }

    /// Sets how many seconds of history the network graph shows.
    pub fn set_net_seconds(&mut self, seconds: u32) {
        self.net_seconds = seconds;
        self.trim_net();
        self.net_peak = self.net_peak_target();
    }

    /// The graph's time span in seconds.
    fn net_seconds(&self) -> u32 {
        if self.net_seconds == 0 {
            NET_DEFAULT_SECONDS
        } else {
            self.net_seconds
        }
    }

    /// Samples the graph spans: four a second.
    fn net_span(&self) -> usize {
        usize::try_from(self.net_seconds())
            .unwrap_or(usize::MAX)
            .saturating_mul(NET_READINGS_PER_SECOND)
    }

    /// Drops readings older than the graph shows, keeping one extra
    /// sample to slide in from the left edge.
    fn trim_net(&mut self) {
        let keep = self.net_span().saturating_add(1);
        while self.net.len() > keep {
            let _oldest = self.net.pop_front();
        }
    }

    /// Sets the internet plan's download speed (kbit/s) for the graph's
    /// colours; `None` uses the network adapter's speed alone.
    pub fn set_net_limit(&mut self, kbps: Option<f64>) {
        self.net_limit_kbps = kbps;
    }

    /// The download speed the graph's colours reach red at: the
    /// adapter's speed or the internet plan's, whichever is lower.
    fn net_max_kbps(&self) -> Option<f64> {
        let link = self.snapshot.network.and_then(|n| n.link_kbps);
        match (link, self.net_limit_kbps) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
        .filter(|max| *max > 0.0)
    }

    /// The whole PC's CPU use in the latest reading (%).
    pub fn cpu_total(&self) -> Option<f64> {
        self.snapshot.cpu.total
    }

    /// The whole PC's RAM in use (%), if known.
    pub fn ram_percent(&self) -> Option<f64> {
        self.snapshot.memory.filter(|m| m.total_bytes > 0).map(|m| {
            u64_to_f64(m.used_bytes) * PERCENT_MAX / u64_to_f64(m.total_bytes)
        })
    }

    /// Drops downloaded pictures (to free memory); they're fetched again
    /// when needed.
    pub fn clear_images(&mut self) {
        self.discord.clear_images();
    }

    /// Jumps straight to the latest reading (for `--preview`).
    pub fn settle(&mut self) {
        self.motion.settle();
        self.slow_motion.settle();
        self.net_phase = 1.0;
        self.net_peak = self.net_peak_target();
    }

    /// One visualizer frame from the latest audio (mono, newest last, at
    /// `rate` Hz), `elapsed` after the last (for a scrolling title).
    pub fn feed_audio(
        &mut self,
        samples: &[f32],
        rate: u32,
        elapsed: Duration,
    ) {
        self.visualizer.feed(samples, rate, elapsed);
        self.note_targets();
        let last = u8::try_from(self.pairs.len()).unwrap_or(u8::MAX);
        let tracks: Vec<_> = (0..=last).map(|l| self.track_for(l)).collect();
        let track = |look| tracks.get(usize::from(look)).copied();
        self.visualizer
            .advance(elapsed, |look| track(look).unwrap_or_default());
    }

    /// Takes the record and tape players in use, in the order of
    /// [`Widget::Visualizer`]'s numbers; `None` shows plain bars.
    pub fn set_players(&mut self, players: Vec<Option<crate::deck::Deck>>) {
        self.visualizer.set_decks(players);
    }

    /// Takes which of those each player on the desktop is, from 1, and the
    /// number of the TV it works, if there's one on its monitor.
    pub fn set_player_widgets(&mut self, players: &[(u8, Option<usize>)]) {
        self.pairs = players.iter().map(|(_, tv)| *tv).collect();
        let copies = players.iter().map(|(player, _)| *player);
        self.visualizer.set_copies(copies.collect());
    }

    /// The number of the TV that player `look` works: the one on its
    /// monitor (or that one's leader, if it mirrors), else the one in use.
    pub fn tv_for(&self, look: u8) -> usize {
        let at = usize::from(look).checked_sub(1);
        let pair = at.and_then(|at| self.pairs.get(at).copied().flatten());
        pair.map_or_else(|| self.tvs.current(), |tv| self.tvs.acts_on(tv))
    }

    /// Whether player `look` works its TV or the music app now.
    pub fn target_for(&self, look: u8) -> Target {
        let tv = (self.tvs.count() > 0)
            .then(|| self.tvs.at(self.tv_for(look)).running().plays);
        let app = self.app.map(|app| app.playing);
        let last = self.targets.get(usize::from(look)).copied();
        self.works.target(tv, app, last.unwrap_or_default())
    }

    /// Remembers what each player works, for when nothing plays.
    pub fn note_targets(&mut self) {
        let last = u8::try_from(self.pairs.len()).unwrap_or(u8::MAX);
        self.targets = (0..=last).map(|l| self.target_for(l)).collect();
    }

    /// Sets what the players work.
    pub fn set_works(&mut self, works: Works) {
        self.works = works;
    }

    /// Whether the music app plays.
    pub fn app_plays(&self) -> bool {
        self.app.is_some_and(|app| app.playing)
    }

    /// The music app plays, pauses or moves along, or there's none. While
    /// its record is held it only waits, so that doesn't count.
    pub fn set_app(&mut self, app: Option<Track>) {
        if !self.app_held {
            self.app = app;
            self.note_targets();
        }
    }

    /// The music app was told to do `command`: shows it at once. It says
    /// itself what it did a moment later.
    pub fn expect_app(&mut self, command: AppCommand) {
        if let Some(app) = self.app.as_mut() {
            match command {
                AppCommand::Play => app.playing = true,
                AppCommand::Pause => app.playing = false,
                _ => {}
            }
        }
    }

    /// How far along what player `look` works is.
    fn track_for(&self, look: u8) -> Track {
        match self.target_for(look) {
            Target::Tv => self.tvs.at(self.tv_for(look)).track(),
            Target::App => self.app.unwrap_or_default(),
        }
    }

    /// What the TV or app that player `look` works is doing.
    fn running(&self, look: u8) -> visualizer::Running {
        match self.target_for(look) {
            Target::Tv => self.tvs.at(self.tv_for(look)).running(),
            Target::App => visualizer::Running {
                plays: self.app_plays(),
                winding: 0,
            },
        }
    }

    /// Puts the panel on a computer monitor, or not (`None`).
    pub fn set_monitor(&mut self, monitor: Option<crate::crt::Monitor>) {
        self.monitor = monitor;
    }

    /// The power of the monitor round panel number `at`; without a button
    /// it's always on.
    fn panel_power(&self, at: u8) -> Power {
        let switch = self.monitor.as_ref().is_some_and(|m| m.spec.has_power());
        if switch {
            self.screens.at(at)
        } else {
            Power::default()
        }
    }

    /// Whether readings show on `widget`: not on a panel whose monitor is
    /// off, or on its way on or off.
    pub fn shows_data(&self, widget: Widget) -> bool {
        match widget {
            Widget::Panel(at) => {
                self.panel_power(at).is_ready() && !self.page_is_weather(at)
            }
            _ => true,
        }
    }

    /// Whether the monitor round panel number `at` shows the weather; one
    /// without a button for it can't.
    fn page_is_weather(&self, at: u8) -> bool {
        let button = self.monitor.as_ref().is_some_and(|m| m.spec.has_page());
        button && self.screens.shows_weather(at)
    }

    /// Whether the weather shows on `widget`, so it's needed.
    pub fn shows_weather(&self, widget: Widget) -> bool {
        match widget {
            Widget::Weather(_) => true,
            Widget::Youtube(_, tv) => self.tvs.at(tv.into()).shows_weather(),
            Widget::Panel(at) => {
                self.page_is_weather(at) && !self.panel_power(at).is_off()
            }
            _ => false,
        }
    }

    /// The buttons of `widget`'s monitor, which change with the pointer.
    pub fn panel_key_areas(&self, widget: Widget) -> Vec<Area> {
        let height = self.panel_layout().height;
        let monitor = self.monitor.as_ref().filter(|_| height > 0.0);
        let Some(spec) = monitor.map(|monitor| &monitor.spec) else {
            return Vec::new();
        };
        let keys = matches!(widget, Widget::Panel(_))
            .then(|| [spec.power(height), spec.page(height)]);
        keys.into_iter().flatten().flatten().collect()
    }

    /// What changes while `widget`'s monitor turns on or off.
    pub fn panel_power_areas(&self, widget: Widget) -> Vec<Area> {
        let Widget::Panel(at) = widget else {
            return Vec::new();
        };
        let height = self.panel_layout().height;
        let monitor = self.monitor.as_ref().filter(|_| height > 0.0);
        let Some(spec) = monitor.map(|monitor| &monitor.spec) else {
            return Vec::new();
        };
        if !self.panel_power(at).is_moving() {
            return Vec::new();
        }
        let lamp = spec.lamp(height).map(|lamp| {
            let ((x, y), r) = (lamp.centre, lamp.radius * LAMP_GLOW);
            Area {
                x0: x - r,
                y0: y - r,
                x1: x + r,
                y1: y + r,
            }
        });
        let screen = panel_screen(spec, height);
        [Some(screen), spec.power(height), lamp]
            .into_iter()
            .flatten()
            .collect()
    }

    /// Moves the TVs and monitors that are turning on or off along by
    /// `elapsed`. Returns whether there's more.
    pub fn advance_power(&mut self, elapsed: Duration) -> bool {
        let tvs = self.tvs.advance_power(elapsed);
        let screens = self.screens.advance(elapsed);
        tvs || screens
    }

    /// `areas` of the panel where they are in its widget, which may have
    /// a monitor round it.
    fn on_monitor(&self, areas: Vec<Area>) -> Vec<Area> {
        let Some(monitor) = &self.monitor else {
            return areas;
        };
        let (x, y) = monitor.spec.spot();
        let moved = |area| shift(shift_x(area, x), y);
        areas.into_iter().map(moved).collect()
    }

    /// What's playing changed.
    pub fn set_now_playing(&mut self, change: crate::media::MediaChange) {
        self.visualizer.set_now_playing(change);
    }

    /// Whether the visualizer's bars have come to rest.
    pub fn visualizer_resting(&self) -> bool {
        self.visualizer.is_resting()
    }

    /// Drops the visualizer's bars at once.
    pub fn rest_visualizer(&mut self) {
        self.visualizer.rest();
    }

    /// The parts of `widget` the visualizer's frames change, in its
    /// units: a visualizer's bars and a scrolling title, and a TV's
    /// bars; nothing elsewhere.
    pub fn visualizer_areas(&self, widget: Widget) -> Vec<Area> {
        match widget {
            Widget::Visualizer(look) => self.visualizer.moving_areas(look),
            Widget::Youtube(width, set) => self
                .tvs
                .at(set.into())
                .bars_area(width)
                .into_iter()
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Presses a button of the player with this number.
    pub fn press_button(&mut self, look: u8, button: crate::deck::Button) {
        self.visualizer.press(look, button);
    }

    /// The mouse went down on a button of the player with this number:
    /// shows it held, if that player's buttons spring back.
    pub fn hold_key(&mut self, look: u8, button: crate::deck::Button) {
        self.visualizer.hold_key(look, button);
    }

    /// The mouse was let go, wherever it was.
    pub fn let_key_go(&mut self) {
        self.visualizer.let_key_go();
    }

    /// Whether the player with this number has buttons that spring back.
    pub fn keys_spring(&self, look: u8) -> bool {
        self.visualizer.springs(look)
    }

    /// The part of `widget` that moves by itself all the time, in its
    /// units: a lit lava lamp's bottle.
    pub fn flowing_area(&self, widget: Widget) -> Option<Area> {
        match widget {
            Widget::Prop(prop, at) => self.props.flowing_area(prop, at),
            _ => None,
        }
    }

    /// Whether the player with this number has its tape or record in, or
    /// on its way in.
    pub fn is_loaded(&self, look: u8) -> bool {
        self.visualizer.is_loaded(look)
    }

    /// Takes that out, or puts it back.
    pub fn eject(&mut self, look: u8) {
        self.visualizer.eject(look);
    }

    /// Whether clicking the record itself takes it off: there's no arm
    /// to click.
    pub fn record_ejects(&self, look: u8) -> bool {
        self.visualizer.record_ejects(look)
    }

    /// Takes hold of the record on the player with this number. Returns
    /// whether there's one.
    pub fn hold_record(&mut self, look: u8) -> bool {
        let held = self.visualizer.hold(look);
        match self.target_for(look) {
            Target::Tv => {
                let tv = self.tv_for(look);
                self.tvs.at_mut(tv).hold(held);
            }
            Target::App => self.app_held = held,
        }
        held
    }

    /// The mouse holding a record is at `offset` from its middle, in
    /// pixels. Returns how many seconds it has been turned on since it
    /// was held; negative is back.
    pub fn turn_record(&mut self, offset: (f64, f64)) -> Option<f64> {
        self.visualizer.turn_held(offset)
    }

    /// Lets go of the record. Returns how many seconds it was turned on.
    pub fn release_record(&mut self) -> Option<f64> {
        self.tvs.let_go();
        self.app_held = false;
        self.visualizer.release()
    }

    /// Whether a player has a record that can be scratched, for which the
    /// last moments of the sound are kept.
    pub fn has_records(&self) -> bool {
        self.visualizer.has_records()
    }

    /// Whether the TV's dials, a new channel's logo, or a player's button,
    /// tape or record is moving.
    pub fn is_tuning(&self) -> bool {
        self.tvs.is_tuning()
            || self.props.is_moving()
            || self.visualizer.is_handled(|look| self.running(look))
    }

    /// Moves them along by `elapsed`; without `glides` the dials jump.
    pub fn advance_tuning(&mut self, elapsed: Duration, glides: bool) {
        self.tvs.advance_tuning(elapsed, glides);
        self.props.advance(elapsed, glides);
        let count = u8::try_from(self.pairs.len()).unwrap_or(u8::MAX);
        let running: Vec<_> = (0..=count).map(|n| self.running(n)).collect();
        let idle = visualizer::Running::default();
        self.visualizer.advance_handled(elapsed, |look| {
            running.get(usize::from(look)).copied().unwrap_or(idle)
        });
    }

    /// The parts of `widget` that move meanwhile, in its units.
    pub fn tuning_areas(&self, widget: Widget) -> Vec<Area> {
        match widget {
            Widget::Prop(prop, at) if self.props.is_moving_at(at) => {
                vec![whole(prop.size())]
            }
            Widget::Youtube(width, tv) => {
                self.tvs.at(tv.into()).tuning_areas(width)
            }
            Widget::Visualizer(look) => {
                self.visualizer.handled_areas(look, self.running(look))
            }
            _ => Vec::new(),
        }
    }

    /// What of the things on the shelf changes with the pointer: the books,
    /// one of which comes out and shows its note's first line.
    pub fn prop_hover_areas(widget: Widget) -> Vec<Area> {
        match widget {
            Widget::Prop(prop @ Prop::Books(_), _) => vec![whole(prop.size())],
            _ => Vec::new(),
        }
    }

    /// Sample visualizer bars, for `--preview`.
    pub fn show_visualizer_demo(&mut self) {
        self.visualizer.show_demo();
    }

    /// The bars' and rings' values in the latest reading.
    fn target(&self) -> motion::Levels {
        let rings = self
            .snapshot
            .gpus
            .iter()
            .flat_map(|gpu| {
                Ring::ALL
                    .iter()
                    .map(|&ring| ring_reading(gpu, ring).0.unwrap_or(0.0))
            })
            .collect();
        let ram = self
            .snapshot
            .memory
            .filter(|m| m.total_bytes > 0)
            .map_or(0.0, |m| {
                u64_to_f64(m.used_bytes) / u64_to_f64(m.total_bytes)
            });
        motion::Levels {
            cores: self.snapshot.cpu.per_core.clone(),
            rings,
            ram,
        }
    }

    /// The bars' and rings' values to draw now.
    fn shown(&self) -> motion::Levels {
        let target = self.target();
        let slow = self.slow_motion.shown(&target);
        motion::Levels {
            cores: self.motion.shown(&target).cores,
            ..slow
        }
    }

    /// The parts of `widget` a quick reading (CPU and network only)
    /// changes, in its own units.
    pub fn quick_areas(&self, widget: Widget) -> Vec<Area> {
        let (cpu, net) = (cpu_block_area(), net_block_area());
        if !self.shows_data(widget) {
            return Vec::new();
        }
        match widget {
            Widget::Panel(_) => {
                let layout = self.panel_layout();
                let mut areas = Vec::new();
                areas.extend(layout.cpu.map(|x| shift_x(cpu, x)));
                areas.extend(layout.network.map(|x| shift_x(net, x)));
                self.on_monitor(areas)
            }
            Widget::Pane(content, _) => {
                on_pane(self.quick_areas(content.widget()))
            }
            Widget::Cpu => vec![cpu],
            Widget::Network => vec![net],
            Widget::Gpus
            | Widget::Gpu(_)
            | Widget::Info
            | Widget::Discord
            | Widget::Visualizer(_)
            | Widget::Guides(_)
            | Widget::Settings(_)
            | Widget::Camera(_)
            | Widget::Clock(_)
            | Widget::Weather(_)
            | Widget::Prop(..)
            | Widget::Youtube(..) => Vec::new(),
        }
    }

    /// Where `widget` has parts that glide, in its own units: the CPU
    /// columns, the GPU rings and the RAM bar. Repainting just these is
    /// enough while [`Dashboard::is_moving`].
    pub fn moving_areas(&self, widget: Widget) -> Vec<Area> {
        let gpus = self.snapshot.gpus.len();
        let (fast, net, slow) = self.stepped;
        let mut areas = Vec::new();
        match widget {
            Widget::Panel(_) if !self.shows_data(widget) => {}
            Widget::Panel(_) => {
                let layout = self.panel_layout();
                if fast {
                    areas.extend(
                        layout.cpu.map(|x| shift_x(cpu_columns_area(), x)),
                    );
                }
                if net {
                    areas.extend(
                        layout.network.map(|x| shift_x(net_plot_area(), x)),
                    );
                }
                if slow {
                    let top = layout.gpus_top;
                    areas.extend((0..layout.gpus.len()).map(|spot| {
                        shift(ring_area(gpu_grid_spot(spot)), top)
                    }));
                    if self.parts.ram {
                        areas.extend(
                            layout
                                .info_top
                                .map(|top| shift(ram_bar_area(), top)),
                        );
                    }
                }
                areas = self.on_monitor(areas);
            }
            Widget::Pane(content, _) => {
                areas = on_pane(self.moving_areas(content.widget()));
            }
            Widget::Cpu if fast => areas.push(cpu_columns_area()),
            Widget::Network if net => areas.push(net_plot_area()),
            Widget::Gpus if slow => {
                let shown = self.shown_gpus().len();
                areas.extend((0..shown).map(|i| ring_area(gpu_grid_spot(i))));
            }
            Widget::Gpu(index) if slow && index < gpus => {
                areas.push(ring_area((0.0, RING_NAME_ROOM)));
            }
            Widget::Info if slow && self.parts.ram => {
                areas.push(ram_bar_area());
            }
            _ => {}
        }
        areas
    }

    /// A widget's size in design units. (0, 0) when it has nothing to
    /// show, such as a GPU that isn't there.
    pub fn size(&self, widget: Widget) -> (f64, f64) {
        match widget {
            Widget::Panel(_) => {
                let layout = self.panel_layout();
                match &self.monitor {
                    _ if layout.height <= 0.0 => (0.0, 0.0),
                    Some(monitor) => monitor.spec.fitted(layout.height),
                    None => (PANEL_W, layout.height),
                }
            }
            Widget::Pane(content, _) => pane::size(self.size(content.widget())),
            Widget::Cpu => (COLUMN_W, BODY_TOP + CPU_COLS_H),
            Widget::Network => (COLUMN_W, BODY_TOP + NET_GRAPH_H),
            Widget::Gpus => gpus_size(self.shown_gpus().len()),
            Widget::Gpu(index) => {
                if index < self.snapshot.gpus.len() {
                    (COLUMN_W, GPU_CHART_H)
                } else {
                    (0.0, 0.0)
                }
            }
            Widget::Info => (PANEL_W, INFO_H),
            Widget::Visualizer(look) => self.visualizer.size(look),
            Widget::Discord => self.discord.size(),
            Widget::Guides(look) | Widget::Settings(look) => book::size(look),
            Widget::Clock(look) => clock::size(look),
            Widget::Weather(look) => weather::size(look),
            Widget::Prop(prop, _) => prop.size(),
            Widget::Camera(look) => camera::size(look),
            Widget::Youtube(width, tv) => self.tvs.at(tv.into()).size(width),
        }
    }

    /// Draws `widget` into `canvas` (already sized to it and cleared to
    /// `background`) at `scale` pixels per unit. Returns the text to draw
    /// on top and the clickable areas.
    #[cfg(test)]
    pub fn draw(
        &self,
        widget: Widget,
        canvas: &mut Canvas<'_>,
        scale: f64,
        background: Rgb,
    ) -> Drawing {
        let as_it_comes = (widget, Colors::default());
        self.draw_in(as_it_comes, canvas, scale, background)
    }

    /// Draws `widget`, with these `colors` instead of its look's own, into
    /// `canvas` (already sized to it and cleared to `background`) at
    /// `scale` pixels per unit. Returns the text to draw on top and the
    /// clickable areas.
    pub fn draw_in(
        &self,
        (widget, colors): (Widget, Colors),
        canvas: &mut Canvas<'_>,
        scale: f64,
        background: Rgb,
    ) -> Drawing {
        let mut pen = Pen {
            canvas,
            scale,
            background,
            origin: (0.0, 0.0),
            colors,
            dye: colors.shapes_dye(widget),
            labels: Vec::new(),
            hits: Vec::new(),
        };
        if let Widget::Pane(content, glass) = widget {
            pane::draw(&mut pen, self.size(widget), glass, content.tint());
            pen.origin = (pane::PAD, pane::PAD);
        }
        match widget.bare() {
            // Nothing's on two panes.
            Widget::Pane(..) => {}
            Widget::Panel(at) => self.draw_panel(&mut pen, at),
            Widget::Cpu => self.draw_cpu(&mut pen),
            Widget::Network => self.draw_net(&mut pen),
            Widget::Gpus => self.draw_gpus(&mut pen),
            Widget::Gpu(index) => {
                if let Some(gpu) = self.snapshot.gpus.get(index) {
                    let levels = self.shown();
                    let rings = gpu_rings(&levels.rings, index);
                    draw_ring_chart(
                        &mut pen,
                        (0.0, RING_NAME_ROOM),
                        gpu,
                        rings,
                    );
                }
            }
            Widget::Info => self.draw_info(&mut pen),
            Widget::Visualizer(look) => self.visualizer.draw(&mut pen, look),
            Widget::Discord => self.discord.draw(&mut pen),
            Widget::Guides(look) => {
                let hovered = self.pointed == Some(Action::OpenGuides);
                guides::draw(&mut pen, look, hovered);
            }
            Widget::Camera(look) => {
                let hovered = self.pointed == Some(Action::Camera);
                camera::draw(&mut pen, look, self.tvs.camera_is_on(), hovered);
            }
            Widget::Settings(look) => {
                let hovered = self.pointed == Some(Action::OpenSettings);
                settings::draw(&mut pen, look, hovered);
            }
            Widget::Clock(look) => clock::draw(&mut pen, look, self.time),
            Widget::Weather(look) => {
                let twelve = self.time.twelve;
                weather::draw(&mut pen, look, &self.weather, twelve);
            }
            Widget::Prop(prop, at) => {
                let pointed = match self.pointed {
                    Some(Action::Prop(_, on, part)) if on == at => Some(part),
                    _ => None,
                };
                self.props.draw(&mut pen, prop, at, pointed);
            }
            Widget::Youtube(width, set) => {
                self.tvs.at(set.into()).draw(
                    &mut pen,
                    width,
                    self.visualizer.levels(),
                    (&self.weather, self.time.twelve),
                );
            }
        }
        Drawing {
            labels: pen.labels,
            hits: pen.hits,
        }
    }

    /// Sets the clocks. Returns whether they need repainting.
    pub fn set_time(&mut self, time: Time) -> bool {
        self.time_before = std::mem::replace(&mut self.time, time);
        self.time_before != time
    }

    /// The part of `widget`, in its units, that the latest
    /// [`Dashboard::set_time`] changed.
    pub fn clock_areas(&self, widget: Widget) -> Vec<Area> {
        let changed = match widget {
            Widget::Clock(look) => {
                clock::changed(look, self.time_before, self.time)
            }
            _ => None,
        };
        changed.into_iter().collect()
    }

    /// Notes the control under the pointer, for the Discord, guides
    /// and settings widgets' highlights (the `YouTube` widget has its own). Returns
    /// whether they need repainting.
    pub fn set_hover(&mut self, hover: Option<Action>) -> bool {
        let opens = |a: &Action| {
            matches!(
                a,
                Action::OpenGuides
                    | Action::OpenSettings
                    | Action::Camera
                    | Action::PanelPower(_)
                    | Action::PanelPage(_)
                    | Action::Prop(Prop::Books(_), ..)
            )
        };
        let pointed = hover.clone().filter(opens);
        let opener_changed = pointed != self.pointed;
        self.pointed = pointed;
        let discord_changed = self.discord.set_hover(hover);
        opener_changed || discord_changed
    }

    /// Handles a click on a widget. Returns a command for the Discord
    /// session, if the click needs one.
    pub fn click(
        &mut self,
        action: &Action,
    ) -> Option<crate::discord::session::Command> {
        self.discord.click(action)
    }

    /// Whether Discord is set up; the Discord widget hides otherwise.
    pub fn set_discord_configured(&mut self, configured: bool, bot: bool) {
        self.discord.set_configured(configured, bot);
    }

    /// Takes in a new view from the Discord bot.
    pub fn update_bot(&mut self, view: Option<crate::discord::bot::BotView>) {
        self.discord.update_bot(view);
    }

    /// Pictures the Discord and `YouTube` widgets need but don't have
    /// yet. Each URL is returned once.
    pub fn wanted_images(&mut self) -> Vec<String> {
        let mut wanted = self.discord.wanted_images();
        wanted.extend(self.tvs.wanted_images());
        wanted
    }

    /// A command for the Discord session when the SERVER page needs a
    /// different server's channels.
    pub fn discord_request(
        &mut self,
    ) -> Option<crate::discord::session::Command> {
        self.discord.server_request()
    }

    /// Hands over a downloaded picture. Returns whether it's the
    /// `YouTube` widget's.
    pub fn add_image(
        &mut self,
        url: String,
        image: crate::image::Image,
    ) -> bool {
        match self.tvs.add_image(url, image) {
            Some((url, image)) => {
                self.discord.add_image(url, image);
                false
            }
            None => true,
        }
    }

    /// Fills the Discord widget with sample data, for `--preview`.
    pub fn show_discord_demo(&mut self, demo: Demo) {
        self.discord.show_demo(demo);
    }

    /// Takes in a new view from the Discord session.
    pub fn update_discord(&mut self, view: crate::discord::model::DiscordView) {
        self.discord.update(view);
    }

    /// The panel: CPU and network side by side, GPUs under them, then
    /// the RAM/SSD line, all on a monitor's screen if there is one.
    ///
    /// Blocks a clipped repaint doesn't reach are skipped: a glide frame
    /// repaints the panel's moving parts one at a time, and drawing the
    /// whole panel (the graph's curves, every GPU's text) for each was
    /// most of what animation cost.
    fn draw_panel(&self, pen: &mut Pen<'_, '_>, at: u8) {
        let layout = self.panel_layout();
        let (left, top) = match &self.monitor {
            Some(monitor) if layout.height > 0.0 => {
                pen.monitor(monitor, layout.height);
                let power = self.panel_power(at);
                let pointed = self.pointed == Some(Action::PanelPower(at));
                draw_power(pen, &monitor.spec, layout.height, power, pointed);
                if let Some(key) = monitor.spec.power(layout.height) {
                    pen.hit(key, Action::PanelPower(at));
                }
                if let Some(key) = monitor.spec.page(layout.height) {
                    let page = Action::PanelPage(at);
                    if self.pointed.as_ref() == Some(&page) {
                        shade_key(pen, key, (INK, KEY_SHADES.1));
                    }
                    if power.is_ready() {
                        pen.hit(key, page);
                    }
                }
                if !power.is_ready() {
                    let screen = panel_screen(&monitor.spec, layout.height);
                    draw_tube(pen, screen, None, power.gone());
                    return;
                }
                if self.page_is_weather(at) {
                    let screen = panel_screen(&monitor.spec, layout.height);
                    let weather = (&self.weather, self.time.twelve);
                    let style = &weather::board::PAGE;
                    weather::board::draw(pen, screen, weather, style);
                    return;
                }
                monitor.spec.spot()
            }
            _ => (0.0, 0.0),
        };
        if let Some(x) = layout.cpu {
            pen.origin = (left + x, top);
            if pen.reaches(cpu_block_area()) {
                self.draw_cpu(pen);
            }
        }
        if let Some(x) = layout.network {
            pen.origin = (left + x, top);
            if pen.reaches(net_block_area()) {
                self.draw_net(pen);
            }
        }
        pen.origin = (left, top + layout.gpus_top);
        self.draw_gpus(pen);
        if let Some(info_top) = layout.info_top {
            pen.origin = (left, top + info_top);
            if pen.reaches(info_block_area()) {
                self.draw_info(pen);
            }
        }
        pen.origin = (0.0, 0.0);
    }
}

/// Width of the panel: two widget columns and the gap.
pub const PANEL_W: f64 = COLUMN_W * 2.0 + COLUMN_GAP;

/// The network graph's plot (the line and its scale label), in the
/// network widget's units.
fn net_plot_area() -> Area {
    Area {
        x0: -MOVING_MARGIN,
        y0: BODY_TOP,
        x1: COLUMN_W + MOVING_MARGIN,
        y1: BODY_TOP + NET_TOP + NET_H + MOVING_MARGIN,
    }
}

/// Where GPU `index`'s chart goes (top-left of its rings) when the
/// charts are laid out two per row.
fn gpu_grid_spot(index: usize) -> (f64, f64) {
    let row = count_to_f64(index / RINGS_PER_ROW);
    let column = count_to_f64(index % RINGS_PER_ROW);
    (
        column * (COLUMN_W + COLUMN_GAP),
        row * (GPU_CHART_H + ROW_GAP) + RING_NAME_ROOM,
    )
}

/// GPU `index`'s five ring fractions out of everyone's.
fn gpu_rings(all: &[f64], index: usize) -> &[f64] {
    let count = Ring::ALL.len();
    let start = index.saturating_mul(count);
    all.get(start..start.saturating_add(count))
        .unwrap_or_default()
}

/// The rings' square for a chart whose rings start at `(left, top)`,
/// with a unit to spare for smoothing.
fn ring_area((left, top): (f64, f64)) -> Area {
    Area {
        x0: left - MOVING_MARGIN,
        y0: top - MOVING_MARGIN,
        x1: left + RING_SIZE + MOVING_MARGIN,
        y1: top + RING_SIZE + MOVING_MARGIN,
    }
}

/// The CPU widget's columns.
fn cpu_columns_area() -> Area {
    Area {
        x0: -MOVING_MARGIN,
        y0: BODY_TOP - MOVING_MARGIN,
        x1: COLUMN_W + MOVING_MARGIN,
        y1: BODY_TOP + cpu_column_height() + MOVING_MARGIN,
    }
}

/// The whole CPU widget (heading, columns, labels).
fn cpu_block_area() -> Area {
    Area {
        x0: -MOVING_MARGIN,
        y0: -MOVING_MARGIN,
        x1: COLUMN_W + MOVING_MARGIN,
        y1: BODY_TOP + CPU_COLS_H + MOVING_MARGIN,
    }
}

/// The whole network widget (heading, graph, labels).
fn net_block_area() -> Area {
    Area {
        x0: -MOVING_MARGIN,
        y0: -MOVING_MARGIN,
        x1: COLUMN_W + MOVING_MARGIN,
        y1: BODY_TOP + NET_GRAPH_H + MOVING_MARGIN,
    }
}

/// A whole GPU chart whose rings start at `(left, top)`: its name
/// above, the rings and the legend beside them (which reaches a little
/// above and below the rings; `BLOCK_MARGIN` covers that).
fn gpu_chart_area((left, top): (f64, f64)) -> Area {
    Area {
        x0: left,
        y0: top - RING_NAME_ROOM,
        x1: left + COLUMN_W,
        y1: top + RING_SIZE,
    }
}

/// The whole info row (RAM text and bar, SSD temperatures).
fn info_block_area() -> Area {
    Area {
        x0: 0.0,
        y0: 0.0,
        x1: PANEL_W,
        y1: INFO_H,
    }
}

/// `area` (pixels) with its edges moved to the nearest pixel edges, so
/// it fills whole pixels and needs no smoothing. Areas that touch still
/// touch, since a shared edge rounds the same way for both. One at
/// least half a pixel across keeps at least a pixel, so thin lines and
/// low bars don't vanish.
fn snap_area(area: Area) -> Area {
    let snap = |start: f64, end: f64| {
        let (a, b) = (start.round(), end.round());
        if b <= a && end - start >= 0.5 {
            (a, a + 1.0)
        } else {
            (a, b)
        }
    };
    let (x0, x1) = snap(area.x0, area.x1);
    let (y0, y1) = snap(area.y0, area.y1);
    Area { x0, y0, x1, y1 }
}

/// The RAM bar, in the info row.
fn ram_bar_area() -> Area {
    Area {
        x0: -MOVING_MARGIN,
        y0: RAM_BAR_TOP - MOVING_MARGIN,
        x1: COLUMN_W + MOVING_MARGIN,
        y1: RAM_BAR_TOP + RAM_BAR_H + MOVING_MARGIN,
    }
}

/// `area` moved right by `dx`.
fn shift_x(area: Area, dx: f64) -> Area {
    Area {
        x0: area.x0 + dx,
        x1: area.x1 + dx,
        ..area
    }
}

/// `area` moved down by `dy`.
fn shift(area: Area, dy: f64) -> Area {
    Area {
        y0: area.y0 + dy,
        y1: area.y1 + dy,
        ..area
    }
}

/// Height of a CPU column (the area above the core labels).
fn cpu_column_height() -> f64 {
    CPU_COLS_H - CPU_LABEL_GAP - CPU_LABEL_SIZE * 1.2
}

/// Size of `count` GPU charts laid out two per row.
fn gpus_size(count: usize) -> (f64, f64) {
    if count == 0 {
        return (0.0, 0.0);
    }
    let columns = count_to_f64(count.min(RINGS_PER_ROW));
    let rows = count_to_f64(count.div_ceil(RINGS_PER_ROW));
    (
        columns * COLUMN_W + (columns - 1.0) * COLUMN_GAP,
        rows * GPU_CHART_H + (rows - 1.0) * ROW_GAP,
    )
}

/// A small count as `f64`.
fn count_to_f64(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

/// `areas` of a widget where they are on its pane.
fn on_pane(areas: Vec<Area>) -> Vec<Area> {
    let moved = |area| shift(shift_x(area, pane::PAD), pane::PAD);
    areas.into_iter().map(moved).collect()
}
