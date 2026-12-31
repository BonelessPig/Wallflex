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
mod deco;
mod discord;
mod gel;
mod guides;
mod loading;
mod meter;
mod motion;
mod pane;
mod projector;
mod props;
mod rustic;
mod screens;
mod settings;
mod turning;
mod tvs;
mod visualizer;
mod weather;
mod youtube;

pub use book::Look as BookLook;
pub use camera::CameraLook;
pub use clock::{Look as ClockLook, Time};
pub use discord::{Action, Demo};
pub use gel::Gel;
pub use motion::{Ease, Glide};
pub use pane::{Content, Glass};
pub use props::{Books, Kept as KeptProps, Prop};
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

use crate::canvas::{Area, Canvas, Paint, mix};
use crate::color::Rgb;
use crate::sensors::{
    BYTES_PER_GB, Gpu, Network, PERCENT_MAX, Snapshot, u64_to_f64,
};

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
        let last = u8::try_from(self.pairs.len()).unwrap_or(u8::MAX);
        let looks = 0..=last;
        let tracks: Vec<_> = looks
            .map(|look| self.tvs.at(self.tv_for(look)).track())
            .collect();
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

    /// What the TV that player `look` works is doing.
    fn running(&self, look: u8) -> visualizer::Running {
        self.tvs.at(self.tv_for(look)).running()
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
        let tv = self.tv_for(look);
        self.tvs.at_mut(tv).hold(held);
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
    pub fn draw(
        &self,
        widget: Widget,
        canvas: &mut Canvas<'_>,
        scale: f64,
        background: Rgb,
    ) -> Drawing {
        let mut pen = Pen {
            canvas,
            scale,
            background,
            origin: (0.0, 0.0),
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

    /// The CPU thread columns, at the top left.
    fn draw_cpu(&self, pen: &mut Pen<'_, '_>) {
        let cpu = &self.snapshot.cpu;
        pen.text(
            (0.0, HEAD_BASELINE),
            HEAD_SIZE,
            1.0,
            Align::Left,
            "CPU THREADS",
        );
        let threads = cpu.per_core.len();
        if threads == 0 {
            pen.text(
                (COLUMN_W, HEAD_BASELINE),
                HEAD_SIZE,
                QUIET,
                Align::Right,
                "NO DATA",
            );
            return;
        }
        let layout = core_layout(&cpu.cores, threads);
        let cores = layout.len();
        let clock = cpu
            .clock_ghz
            .map_or_else(String::new, |ghz| format!("{ghz:.2} GHZ · "));
        let meta = format!("{clock}{cores}C / {threads}T");
        pen.text(
            (COLUMN_W, HEAD_BASELINE),
            HEAD_SIZE,
            QUIET,
            Align::Right,
            &meta,
        );

        let levels = self.shown();
        let core_n = count_to_f64(cores);
        let core_w = (COLUMN_W - CPU_CORE_GAP * (core_n - 1.0)) / core_n;
        let col_h = cpu_column_height();

        for (core, group) in (1_u32..).zip(&layout) {
            let core_x = (f64::from(core) - 1.0) * (core_w + CPU_CORE_GAP);
            let per_core_n = count_to_f64(group.len());
            let col_w =
                (core_w - CPU_PAIR_GAP * (per_core_n - 1.0)) / per_core_n;
            for (thread, &index) in (0_u32..).zip(group) {
                let load = levels.cores.get(index).copied().unwrap_or(0.0);
                let x = core_x + f64::from(thread) * (col_w + CPU_PAIR_GAP);
                let column = Area {
                    x0: x,
                    y0: BODY_TOP,
                    x1: x + col_w,
                    y1: BODY_TOP + col_h,
                };
                pen.stroke(column, TRACK);
                let fill_h =
                    (col_h - 2.0 * CPU_FILL_INSET) * load / PERCENT_MAX;
                let bottom = column.y1 - CPU_FILL_INSET;
                let fill = Area {
                    x0: column.x0 + CPU_FILL_INSET,
                    y0: bottom - fill_h,
                    x1: column.x1 - CPU_FILL_INSET,
                    y1: bottom,
                };
                pen.fill(
                    fill,
                    Paint {
                        color: INK,
                        alpha: 1.0,
                    },
                );
            }
            let label_y = BODY_TOP + col_h + CPU_LABEL_GAP + CPU_LABEL_SIZE;
            let centre = core_x + core_w / 2.0;
            pen.text(
                (centre, label_y),
                CPU_LABEL_SIZE,
                QUIET,
                Align::Center,
                &format!("C{core}"),
            );
        }
    }

    /// The network graph and its heading.
    fn draw_net(&self, pen: &mut Pen<'_, '_>) {
        let left = 0.0;
        pen.text(
            (left, HEAD_BASELINE),
            HEAD_SIZE,
            1.0,
            Align::Left,
            "NETWORK",
        );
        let latest = self.snapshot.network;
        let slots = [
            ("DN", visualizer::shade(0.0), latest.map(|n| n.down_kbps)),
            ("UP", NET_UP_COLOR, latest.map(|n| n.up_kbps)),
        ];
        let first_slot = left + COLUMN_W - NET_SLOT_W * 2.0;
        for (slot, (name, color, kbps)) in (0_u32..).zip(slots) {
            let x = first_slot + f64::from(slot) * NET_SLOT_W;
            let key_y = HEAD_BASELINE - HEAD_SIZE * 0.35;
            pen.fill(
                Area {
                    x0: x,
                    y0: key_y - WEIGHT / 2.0,
                    x1: x + KEY_W,
                    y1: key_y + WEIGHT / 2.0,
                },
                Paint { color, alpha: 1.0 },
            );
            let value = kbps.map_or_else(|| MISSING.to_owned(), format_rate);
            pen.text(
                (x + KEY_W + KEY_GAP, HEAD_BASELINE),
                NET_META_SIZE,
                QUIET,
                Align::Left,
                &format!("{name} {value}"),
            );
        }
        self.draw_net_graph(pen);
    }

    /// The network graph's plot: download (shaded green to red by speed)
    /// and upload (blue), as rounded lines over filled areas.
    fn draw_net_graph(&self, pen: &mut Pen<'_, '_>) {
        let left = 0.0;
        let top = BODY_TOP + NET_TOP;
        let base = top + NET_H;
        let right = left + COLUMN_W;
        pen.dashed((left, right), top + NET_H / 2.0, GRID);
        pen.fill(
            Area {
                x0: left,
                y0: base - WEIGHT / 2.0,
                x1: right,
                y1: base + WEIGHT / 2.0,
            },
            Paint {
                color: INK,
                alpha: TRACK,
            },
        );

        let peak = self.net_peak_shown();
        // Newest sample at the right edge; the line grows in from there.
        // While sliding, everything sits up to a step to the right and the
        // line is cut at the graph's edges.
        let span = count_to_f64(self.net_span().saturating_sub(1));
        let step = COLUMN_W / span;
        let slide = (1.0 - self.net_phase.clamp(0.0, 1.0)) * step;
        let newest = count_to_f64(self.net.len().saturating_sub(1));
        let point = |i: u32, kbps: f64| {
            let x = right - (newest - f64::from(i)) * step + slide;
            let height = (kbps / peak).clamp(0.0, 1.0);
            (x, top + NET_H * (1.0 - height))
        };
        let steps = curve_steps(step);
        let line = |pick: fn(&Network) -> f64| -> Vec<(f64, f64)> {
            let points: Vec<(f64, f64)> = (0_u32..)
                .zip(&self.net)
                .map(|(i, n)| point(i, pick(n)))
                .collect();
            clip_x(&round_line(&points, steps), left, right)
        };
        let down = line(|n| n.down_kbps);
        let up = line(|n| n.up_kbps);
        // Download is shaded by speed: green when idle, red at the
        // adapter's (or plan's) maximum; relative to the graph's height
        // when neither is known.
        let max = self.net_max_kbps();
        let color_at = |y: f64| {
            let height = ((base - y) / NET_H).clamp(0.0, 1.0);
            let share = max.map_or(height, |max| height * peak / max);
            visualizer::shade(share)
        };
        pen.area_under_shaded(&down, base, NET_DOWN_FILL, color_at);
        pen.area_under(
            &up,
            base,
            Paint {
                color: NET_UP_COLOR,
                alpha: NET_UP_FILL,
            },
        );
        pen.line_shaded(&down, color_at);
        pen.line(
            &up,
            Paint {
                color: NET_UP_COLOR,
                alpha: 1.0,
            },
        );

        pen.text(
            (right, top + NET_TEXT - 1.0),
            NET_TEXT,
            QUIET,
            Align::Right,
            &format_rate(peak),
        );
        let labels_y = BODY_TOP + NET_GRAPH_H - 3.0;
        let since = format!("-{}S", self.net_seconds());
        pen.text((left, labels_y), NET_TEXT, QUIET, Align::Left, &since);
        pen.text((right, labels_y), NET_TEXT, QUIET, Align::Right, "NOW");
    }

    /// One ring chart per GPU, two per row; charts a clipped repaint
    /// doesn't reach are skipped.
    fn draw_gpus(&self, pen: &mut Pen<'_, '_>) {
        let levels = self.shown();
        for (spot, index) in self.shown_gpus().into_iter().enumerate() {
            if !pen.reaches(gpu_chart_area(gpu_grid_spot(spot))) {
                continue;
            }
            if let Some(gpu) = self.snapshot.gpus.get(index) {
                let rings = gpu_rings(&levels.rings, index);
                draw_ring_chart(pen, gpu_grid_spot(spot), gpu, rings);
            }
        }
    }

    /// RAM use and SSD temperatures, on one line.
    fn draw_info(&self, pen: &mut Pen<'_, '_>) {
        let memory = self
            .snapshot
            .memory
            .filter(|m| self.parts.ram && m.total_bytes > 0);
        if let Some(memory) = memory {
            let used = u64_to_f64(memory.used_bytes);
            let total = u64_to_f64(memory.total_bytes);
            let text = format!(
                "RAM {:.0}%  {:.1}/{:.1} GB",
                used / total * PERCENT_MAX,
                used / BYTES_PER_GB,
                total / BYTES_PER_GB
            );
            let at = (0.0, HEAD_BASELINE);
            pen.text(at, HEAD_SIZE, QUIET, Align::Left, &text);
            draw_ram_bar(pen, self.shown().ram, memory.modules);
        }
        let disks: Vec<String> = self
            .snapshot
            .disks
            .iter()
            .map(|disk| format!("SSD{} {} °C", disk.disk, disk.temp_c))
            .collect();
        if self.parts.ssd {
            let text = disks.join("     ");
            // In the right column beside the RAM, or on the left alone.
            let x = if self.parts.ram {
                COLUMN_W + COLUMN_GAP
            } else {
                0.0
            };
            pen.text((x, HEAD_BASELINE), HEAD_SIZE, QUIET, Align::Left, &text);
        }
    }
}

/// Draws one GPU's rings, names and legend with its top-left at
/// `origin`.
/// One GPU's chart: rings filled to `rings` (its five fractions, in
/// ring order; missing ones draw empty), its name and the legend.
fn draw_ring_chart(
    pen: &mut Pen<'_, '_>,
    (left, top): (f64, f64),
    gpu: &Gpu,
    rings: &[f64],
) {
    let to_units = RING_SIZE / RING_VIEW;
    let centre = (left + RING_SIZE / 2.0, top + RING_SIZE / 2.0);
    for ((index, ring), fraction) in (0_u32..)
        .zip(Ring::ALL)
        .zip(rings.iter().copied().chain(std::iter::repeat(0.0)))
    {
        let radius = (RING_OUTER_R - f64::from(index) * RING_GAP) * to_units;
        pen.arc(
            centre,
            radius,
            fraction,
            Paint {
                color: ring.color(),
                alpha: 1.0,
            },
        );
    }

    let (series, model) = split_gpu_name(&gpu.name);
    pen.text(
        (left, top + MODEL_BASELINE),
        MODEL_SIZE,
        1.0,
        Align::Left,
        &model,
    );
    pen.text(
        (left, top + SERIES_BASELINE),
        SERIES_SIZE,
        QUIET,
        Align::Left,
        &series,
    );

    let legend_x = left + RING_SIZE + LEGEND_GAP;
    let rows = count_to_f64(Ring::ALL.len());
    let legend_top = centre.1 - rows * LEGEND_ROW_H / 2.0;
    for (index, ring) in (0_u32..).zip(Ring::ALL) {
        let row_top = legend_top + f64::from(index) * LEGEND_ROW_H;
        let middle = row_top + LEGEND_ROW_H / 2.0;
        pen.fill(
            Area {
                x0: legend_x,
                y0: middle - WEIGHT / 2.0,
                x1: legend_x + KEY_W,
                y1: middle + WEIGHT / 2.0,
            },
            Paint {
                color: ring.color(),
                alpha: 1.0,
            },
        );
        let baseline = middle + HEAD_SIZE * 0.35;
        let label_x = legend_x + KEY_W + LEGEND_COL_GAP;
        pen.text(
            (label_x, baseline),
            HEAD_SIZE,
            QUIET,
            Align::Left,
            ring.label(),
        );
        let value_x = label_x + LEGEND_LABEL_W + LEGEND_COL_GAP;
        let (_, text) = ring_reading(gpu, ring);
        pen.text((value_x, baseline), HEAD_SIZE, 1.0, Align::Left, &text);
    }
}

/// One ring's fill (0.0 to 1.0, `None` if unknown) and legend text.
fn ring_reading(gpu: &Gpu, ring: Ring) -> (Option<f64>, String) {
    let percent = |v: Option<f64>| v.map(|v| (v / PERCENT_MAX).clamp(0.0, 1.0));
    let whole = |v: Option<f64>, unit: &str| {
        v.map_or_else(|| MISSING.to_owned(), |v| format!("{v:.0} {unit}"))
    };
    match ring {
        Ring::Load => (percent(gpu.usage), whole(gpu.usage, "%")),
        Ring::Vram => {
            let used = gpu.vram_used_bytes.map(u64_to_f64);
            let total =
                gpu.vram_total_bytes.map(u64_to_f64).filter(|t| *t > 0.0);
            let fraction =
                used.zip(total).map(|(u, t)| (u / t).clamp(0.0, 1.0));
            let text = match (used, total) {
                (Some(u), Some(t)) => {
                    format!(
                        "{:.1}/{:.1} GB",
                        u / BYTES_PER_GB,
                        t / BYTES_PER_GB
                    )
                }
                _ => MISSING.to_owned(),
            };
            (fraction, text)
        }
        Ring::Temp => {
            let max = gpu.temp_max_c.unwrap_or(TEMP_MAX_FALLBACK);
            let fraction = gpu
                .temp_c
                .map(|t| ((t - TEMP_MIN) / (max - TEMP_MIN)).clamp(0.0, 1.0));
            (fraction, whole(gpu.temp_c, "°C"))
        }
        Ring::Power => {
            (percent(gpu.power_percent), whole(gpu.power_percent, "%"))
        }
        Ring::Fan => {
            let rpm = gpu.fan_rpm.map(f64::from);
            let max = gpu.fan_max_rpm.map_or(FAN_MAX_FALLBACK, f64::from);
            let fraction = rpm.map(|r| (r / max).clamp(0.0, 1.0));
            (fraction, whole(rpm, "rpm"))
        }
    }
}

/// `NVIDIA GeForce GTX 1070 Ti` → (`GTX`, `1070 Ti`). Names without a
/// known series come back as ("", the name minus its vendor).
pub fn split_gpu_name(name: &str) -> (String, String) {
    const VENDORS: [&str; 5] = [
        "NVIDIA GeForce ",
        "NVIDIA ",
        "AMD Radeon ",
        "AMD ",
        "Intel(R) ",
    ];
    const SERIES: [&str; 5] = ["RTX", "GTX", "GT", "RX", "Arc"];
    let short = VENDORS
        .iter()
        .find_map(|vendor| strip_prefix_ignore_case(name, vendor))
        .unwrap_or(name);
    if let Some((first, rest)) = short.split_once(' ')
        && SERIES.iter().any(|s| s.eq_ignore_ascii_case(first))
        && !rest.trim().is_empty()
    {
        return (first.to_ascii_uppercase(), rest.trim().to_owned());
    }
    (String::new(), short.to_owned())
}

/// `text` without `prefix`, compared ignoring ASCII case.
fn strip_prefix_ignore_case<'a>(
    text: &'a str,
    prefix: &str,
) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| text.get(prefix.len()..))
        .flatten()
}

/// A network rate as the wallpaper shows it: "<1 MBPS" under 1 Mbps,
/// one decimal under 100 Mbps, whole numbers above.
pub fn format_rate(kbps: f64) -> String {
    let mbps = kbps / KBPS_PER_MBPS;
    if mbps < 1.0 {
        "<1 MBPS".to_owned()
    } else if mbps < WHOLE_MBPS_FROM {
        format!("{mbps:.1} MBPS")
    } else {
        format!("{mbps:.0} MBPS")
    }
}

/// Width of the panel: two widget columns and the gap.
pub const PANEL_W: f64 = COLUMN_W * 2.0 + COLUMN_GAP;

/// How to group `threads` columns into cores: Windows' layout when it
/// fits the readings, else pairs (or singles for an odd count).
fn core_layout(cores: &[Vec<usize>], threads: usize) -> Vec<Vec<usize>> {
    let fits = !cores.is_empty()
        && cores.iter().flatten().all(|&index| index < threads);
    if fits {
        return cores.to_vec();
    }
    let per_core = if threads.is_multiple_of(THREADS_PER_CORE) {
        THREADS_PER_CORE
    } else {
        1
    };
    (0..threads)
        .collect::<Vec<_>>()
        .chunks(per_core)
        .map(<[usize]>::to_vec)
        .collect()
}

/// Points the rounded graph line adds per reading when readings are
/// `step` units apart: enough for a smooth curve, at most
/// [`NET_CURVE_MAX_STEPS`].
fn curve_steps(step: f64) -> u32 {
    let mut steps = 1;
    while steps < NET_CURVE_MAX_STEPS
        && step / f64::from(steps) > NET_CURVE_STEP
    {
        steps = steps.saturating_add(1);
    }
    steps
}

/// A rounded line through `points` (sorted left to right), with `steps`
/// points per segment. The curve is monotone between neighbouring
/// points (Fritsch-Carlson tangents), so it never overshoots a peak or
/// dips below the baseline.
fn round_line(points: &[(f64, f64)], steps: u32) -> Vec<(f64, f64)> {
    let slopes: Vec<f64> = points
        .windows(2)
        .map(|pair| match pair {
            [a, b] if b.0 - a.0 > f64::EPSILON => (b.1 - a.1) / (b.0 - a.0),
            _ => 0.0,
        })
        .collect();
    let (Some(&first), Some(&last)) = (slopes.first(), slopes.last()) else {
        return points.to_vec();
    };
    // A tangent per point: the harmonic mean of the slopes either side,
    // or flat at a peak or valley.
    let tangents: Vec<f64> = std::iter::once(first)
        .chain(slopes.windows(2).map(|pair| match pair {
            [a, b] if a * b > 0.0 => 2.0 * a * b / (a + b),
            _ => 0.0,
        }))
        .chain(std::iter::once(last))
        .collect();
    let per_segment = usize::try_from(steps).unwrap_or(1);
    let mut curve =
        Vec::with_capacity(points.len().saturating_mul(per_segment));
    curve.extend(points.first());
    for (pair, tangent) in points.windows(2).zip(tangents.windows(2)) {
        if let ([a, b], [ta, tb]) = (pair, tangent) {
            let h = b.0 - a.0;
            for i in 1..=steps {
                let t = f64::from(i) / f64::from(steps);
                let (t2, t3) = (t * t, t * t * t);
                let y = (2.0 * t3 - 3.0 * t2 + 1.0) * a.1
                    + (t3 - 2.0 * t2 + t) * h * ta
                    + (3.0 * t2 - 2.0 * t3) * b.1
                    + (t3 - t2) * h * tb;
                curve.push((a.0 + h * t, y));
            }
        }
    }
    curve
}

/// The part of `points` (sorted left to right) between `x0` and `x1`,
/// with points added where the line crosses each edge.
fn clip_x(points: &[(f64, f64)], x0: f64, x1: f64) -> Vec<(f64, f64)> {
    let at = |a: (f64, f64), b: (f64, f64), x: f64| {
        let span = b.0 - a.0;
        let t = if span.abs() > f64::EPSILON {
            (x - a.0) / span
        } else {
            0.0
        };
        (x, a.1 + (b.1 - a.1) * t)
    };
    let mut out = Vec::with_capacity(points.len());
    for pair in points.windows(2) {
        let [a, b] = pair else {
            continue;
        };
        if b.0 < x0 || a.0 > x1 {
            continue;
        }
        if out.is_empty() {
            out.push(if a.0 < x0 { at(*a, *b, x0) } else { *a });
        }
        out.push(if b.0 > x1 { at(*a, *b, x1) } else { *b });
    }
    if points.len() == 1 {
        out.extend(points.iter().filter(|p| p.0 >= x0 && p.0 <= x1));
    }
    out
}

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

/// The RAM bar under the RAM text, a column wide: a dim track filled to
/// `fraction` (0 to 1), split into a section per stick in the
/// wallpaper's colours (one section when the count is unknown).
fn draw_ram_bar(pen: &mut Pen<'_, '_>, fraction: f64, modules: usize) {
    let sections = modules.max(1);
    let count = count_to_f64(sections);
    let section_w = (COLUMN_W - RAM_BAR_GAP * (count - 1.0)) / count;
    let filled = fraction.clamp(0.0, 1.0) * COLUMN_W;
    let colors = STICK_COLORS.iter().cycle();
    for (index, color) in (0_u32..).zip(colors).take(sections) {
        let x0 = f64::from(index) * (section_w + RAM_BAR_GAP);
        let area = Area {
            x0,
            y0: RAM_BAR_TOP,
            x1: x0 + section_w,
            y1: RAM_BAR_TOP + RAM_BAR_H,
        };
        pen.fill(
            area,
            Paint {
                color: INK,
                alpha: TRACK,
            },
        );
        let fill_to = filled.min(area.x1);
        if fill_to > x0 {
            let fill = Area {
                x1: fill_to,
                ..area
            };
            pen.fill(
                fill,
                Paint {
                    color: *color,
                    alpha: 1.0,
                },
            );
        }
    }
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

/// Draws in design units onto a canvas at a scale, collecting labels.
struct Pen<'a, 'b> {
    /// Where shapes go.
    canvas: &'a mut Canvas<'b>,
    /// Pixels per unit.
    scale: f64,
    /// The background, for mixing text opacity.
    background: Rgb,
    /// Where (0, 0) is, in units: lets each widget draw in its own
    /// coordinates inside the panel.
    origin: (f64, f64),
    /// Text collected for GDI.
    labels: Vec<Label>,
    /// Clickable areas collected.
    hits: Vec<Hit>,
}

impl Pen<'_, '_> {
    /// Whether anything drawn in `area` (units, from the origin), give
    /// or take `BLOCK_MARGIN`, would show inside the canvas's clip.
    fn reaches(&self, area: Area) -> bool {
        let grown = Area {
            x0: area.x0 - BLOCK_MARGIN,
            y0: area.y0 - BLOCK_MARGIN,
            x1: area.x1 + BLOCK_MARGIN,
            y1: area.y1 + BLOCK_MARGIN,
        };
        self.canvas.touches(self.px(grown))
    }

    /// An area from units to pixels.
    fn px(&self, area: Area) -> Area {
        let (ox, oy) = self.origin;
        Area {
            x0: (area.x0 + ox) * self.scale,
            y0: (area.y0 + oy) * self.scale,
            x1: (area.x1 + ox) * self.scale,
            y1: (area.y1 + oy) * self.scale,
        }
    }

    /// A point from units to pixels.
    fn point(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (ox, oy) = self.origin;
        ((x + ox) * self.scale, (y + oy) * self.scale)
    }

    /// Points from units to pixels.
    fn points(&self, points: &[(f64, f64)]) -> Vec<(f64, f64)> {
        points.iter().map(|&p| self.point(p)).collect()
    }

    /// The line weight in whole pixels, never thinner than one, so
    /// straight lines are solid rather than smoothed.
    fn weight(&self) -> f64 {
        (WEIGHT * self.scale).round().max(1.0)
    }

    /// Fills an area, snapped to whole pixels (see [`snap_area`]).
    fn fill(&mut self, area: Area, paint: Paint) {
        let area = snap_area(self.px(area));
        self.canvas.fill_rect(area, paint);
    }

    /// Fills an area with a colour that changes down it: `color_at`
    /// gets each row's height in units. Snapped to whole pixels.
    fn fill_shaded(&mut self, area: Area, color_at: impl Fn(f64) -> Rgb) {
        let px = snap_area(self.px(area));
        let (scale, oy) = (self.scale, self.origin.1);
        self.canvas.fill_rect_rows(px, |y| Paint {
            color: color_at(y / scale - oy),
            alpha: 1.0,
        });
    }

    /// Fills `area`, with round corners, with a colour that changes down
    /// it: `color_at` gets how far down each row is, from 0 to 1.
    fn shaded_box(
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
    fn soft_box(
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
    fn arc_width(
        &mut self,
        centre: (f64, f64),
        (radius, width): (f64, f64),
        fraction: f64,
        paint: Paint,
    ) {
        let centre = self.point(centre);
        let (radius, width) = (radius * self.scale, width * self.scale);
        self.canvas.arc(centre, radius, width, fraction, paint);
    }

    /// Outlines an area in ink at `alpha`, snapped to whole pixels.
    fn stroke(&mut self, area: Area, alpha: f64) {
        let (area, weight) = (snap_area(self.px(area)), self.weight());
        self.canvas
            .stroke_rect(area, weight, Paint { color: INK, alpha });
    }

    /// A dashed horizontal ink line at `alpha`, its dashes, gaps and
    /// edges on whole pixels.
    fn dashed(&mut self, (x0, x1): (f64, f64), y: f64, alpha: f64) {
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
    fn line(&mut self, points: &[(f64, f64)], paint: Paint) {
        let (points, weight) = (self.points(points), self.weight());
        self.canvas.graph_line(&points, weight, paint);
    }

    /// A graph's line whose colour depends on height: `color_at` gets
    /// each row's height in units.
    fn line_shaded(
        &mut self,
        points: &[(f64, f64)],
        color_at: impl Fn(f64) -> Rgb,
    ) {
        let (points, weight) = (self.points(points), self.weight());
        let (scale, oy) = (self.scale, self.origin.1);
        self.canvas.graph_line_rows(&points, weight, |y| Paint {
            color: color_at(y / scale - oy),
            alpha: 1.0,
        });
    }

    /// The area under a line, in one paint.
    fn area_under(&mut self, points: &[(f64, f64)], base: f64, paint: Paint) {
        let points = self.points(points);
        let (_, base) = self.point((0.0, base));
        self.canvas.fill_under_rows(&points, base, |_| paint);
    }

    /// The area under a line, shaded by height like
    /// [`Pen::line_shaded`], at `alpha`.
    fn area_under_shaded(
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
    fn arc(
        &mut self,
        (cx, cy): (f64, f64),
        radius: f64,
        fraction: f64,
        paint: Paint,
    ) {
        let weight = self.weight();
        let centre = self.point((cx, cy));
        self.canvas
            .arc(centre, radius * self.scale, weight, fraction, paint);
    }

    /// Makes an area (in units) clickable.
    fn hit(&mut self, area: Area, action: Action) {
        let area = self.px(area);
        self.hits.push(Hit { area, action });
    }

    /// A filled circle.
    fn circle(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        color: Rgb,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let radius = radius * self.scale;
        // A ring as wide as the radius, centred halfway out, is a disc.
        self.canvas.arc(
            centre,
            radius / 2.0,
            radius,
            1.0,
            Paint { color, alpha },
        );
    }

    /// An image clipped to a circle.
    fn image_circle(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        image: &crate::image::Image,
    ) {
        let centre = self.point(centre);
        self.canvas.image_circle(centre, radius * self.scale, image);
    }

    /// An image clipped to a rounded square.
    fn image_rounded(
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
    fn image_turned(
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
    fn glow(
        &mut self,
        centre: (f64, f64),
        (across, down): (f64, f64),
        paint: Paint,
    ) {
        let centre = self.point(centre);
        let s = self.scale;
        self.canvas.glow(centre, (across * s, down * s), paint);
    }

    /// An image stretched over an area.
    fn image_area(&mut self, area: Area, image: &crate::image::Image) {
        let area = snap_area(self.px(area));
        self.canvas.image_area(area, image);
    }

    /// A computer monitor round a panel `height` tall.
    fn monitor(&mut self, monitor: &crate::crt::Monitor, height: f64) {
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
    fn image_part(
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
    fn pressed_key(
        &mut self,
        key: &crate::deck::Key,
        (image, wide): (&crate::image::Image, f64),
        depth: f64,
    ) {
        self.pressed_part((key.area, key.corner), (image, wide), depth);
    }

    /// As [`Self::pressed_key`], for a button at an area with corners
    /// this round.
    fn pressed_part(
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
    fn image_rows(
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
    fn polygon(&mut self, corners: &[(f64, f64)], paint: Paint) {
        let corners = self.points(corners);
        self.canvas.polygon(&corners, paint);
    }

    /// A play triangle in ink at `alpha`, each side `inner` from
    /// `centre`.
    fn play_mark(&mut self, centre: (f64, f64), inner: f64, alpha: f64) {
        let centre = self.point(centre);
        let paint = Paint { color: INK, alpha };
        self.canvas.play_mark(centre, inner * self.scale, paint);
    }

    /// A filled rounded square.
    fn rounded(
        &mut self,
        centre: (f64, f64),
        half: f64,
        corner: f64,
        color: Rgb,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let s = self.scale;
        self.canvas.fill_rounded(
            centre,
            half * s,
            corner * s,
            Paint { color, alpha },
        );
    }

    /// A circle outline `width` units wide.
    fn ring(
        &mut self,
        centre: (f64, f64),
        radius: f64,
        width: f64,
        color: Rgb,
        alpha: f64,
    ) {
        let centre = self.point(centre);
        let width = (width * self.scale).max(1.0);
        self.canvas.arc(
            centre,
            radius * self.scale,
            width,
            1.0,
            Paint { color, alpha },
        );
    }

    /// A line `width` units wide.
    fn line_width(&mut self, points: &[(f64, f64)], width: f64, paint: Paint) {
        let points = self.points(points);
        let width = (width * self.scale).max(1.0);
        self.canvas.polyline(&points, width, paint);
    }

    /// Text in `color` at `alpha`.
    fn text_in(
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
    fn text_face(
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
    fn text_clipped(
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
    fn text(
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

#[cfg(test)]
mod tests {
    use super::{
        Content, Dashboard, Glass, Parts, Ring, Widget, format_rate,
        ring_reading, split_gpu_name,
    };
    use crate::canvas::Canvas;
    use crate::color::Rgb;
    use crate::sensors::{Cpu, DiskTemp, Gpu, Memory, Network, Snapshot};

    /// A busy reading, varied by `step`, with something in every part
    /// of the panel.
    fn busy(step: u32) -> Snapshot {
        let gpu = |name: &str, use_: f64| Gpu {
            name: name.into(),
            usage: Some(use_),
            temp_c: Some(61.0),
            temp_max_c: Some(90.0),
            fan_rpm: Some(1400),
            fan_max_rpm: Some(3000),
            power_percent: Some(48.0),
            vram_used_bytes: Some(3_000_000_000),
            vram_total_bytes: Some(8_000_000_000),
        };
        let shift = f64::from(step) * 13.0;
        Snapshot {
            cpu: Cpu {
                total: Some(37.0),
                per_core: (0_u32..16)
                    .map(|c| (f64::from(c) * 17.0 + shift) % 100.0)
                    .collect(),
                cores: Vec::new(),
                clock_ghz: Some(4.25),
            },
            memory: Some(Memory {
                used_bytes: 12_000_000_000,
                total_bytes: 32_000_000_000,
                modules: 2,
            }),
            network: Some(Network {
                down_kbps: 2_000.0 + shift * 900.0,
                up_kbps: 300.0 + shift * 40.0,
                link_kbps: Some(1_000_000.0),
            }),
            gpus: vec![
                gpu("NVIDIA GeForce GTX 1070 Ti", 30.0 + shift),
                gpu("NVIDIA GeForce RTX 2080", 70.0),
            ],
            disks: vec![DiskTemp {
                disk: 0,
                name: None,
                temp_c: 41,
            }],
        }
    }

    /// Draws `widget` as a repaint does (background, then the widget),
    /// clipped to `clip` if given. Returns the pixels and the text.
    fn paint(
        dashboard: &Dashboard,
        widget: Widget,
        clip: Option<(std::ops::Range<usize>, std::ops::Range<usize>)>,
    ) -> (Vec<u32>, Vec<super::Label>) {
        let mut pixels = vec![0_u32; CANVAS.0.saturating_mul(CANVAS.1)];
        let drawing = {
            let mut canvas =
                Canvas::new(CANVAS.0, CANVAS.1, &mut pixels).unwrap();
            if let Some((x, y)) = clip {
                canvas.set_clip(x, y);
            }
            canvas.fill(Rgb::BLACK);
            dashboard.draw(widget, &mut canvas, SCALE, Rgb::BLACK)
        };
        (pixels, drawing.labels)
    }

    /// Room for the panel at `SCALE` (433 x 249 units).
    const CANVAS: (usize, usize) = (860, 500);
    /// About a 4K monitor at size 0.9.
    const SCALE: f64 = 1.94;

    /// Pixel columns and rows that `area` (units) covers at `SCALE`.
    fn pixels_of(
        area: super::Area,
    ) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let px = |v: f64| -> usize {
            format!("{:.0}", (v * SCALE).max(0.0)).parse().unwrap()
        };
        (px(area.x0)..px(area.x1), px(area.y0)..px(area.y1))
    }

    /// Times a glide frame of the panel as a repaint draws it: each
    /// moving part (CPU columns, network graph, each GPU's rings, the RAM
    /// bar) drawn on its own, clipped. Run with
    /// `cargo test --release bench_glide -- --ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark, not a check"]
    fn bench_glide_frames() {
        use super::{
            cpu_columns_area, gpu_grid_spot, net_plot_area, ram_bar_area,
            ring_area, shift, shift_x,
        };
        let mut dashboard = Dashboard::default();
        for step in 0..6 {
            dashboard.update(busy(step));
        }
        dashboard.settle();
        let layout = dashboard.panel_layout();
        let mut parts = Vec::new();
        parts.extend(layout.cpu.map(|x| shift_x(cpu_columns_area(), x)));
        parts.extend(layout.network.map(|x| shift_x(net_plot_area(), x)));
        for spot in 0..layout.gpus.len() {
            let rings = ring_area(gpu_grid_spot(spot));
            parts.push(shift(rings, layout.gpus_top));
        }
        parts.extend(layout.info_top.map(|top| shift(ram_bar_area(), top)));
        let clips: Vec<_> = parts.into_iter().map(pixels_of).collect();
        let frames = 2_000_u32;
        let mut pixels = vec![0_u32; CANVAS.0.saturating_mul(CANVAS.1)];
        let start = std::time::Instant::now();
        for _ in 0..frames {
            for (x, y) in &clips {
                let mut canvas =
                    Canvas::new(CANVAS.0, CANVAS.1, &mut pixels).unwrap();
                canvas.set_clip(x.clone(), y.clone());
                canvas.fill(Rgb::BLACK);
                let drawing = dashboard.draw(
                    Widget::Panel(0),
                    &mut canvas,
                    SCALE,
                    Rgb::BLACK,
                );
                std::hint::black_box(drawing);
            }
        }
        let per_frame = start.elapsed() / frames;
        for (x, y) in &clips {
            let one = std::time::Instant::now();
            for _ in 0..frames {
                let mut canvas =
                    Canvas::new(CANVAS.0, CANVAS.1, &mut pixels).unwrap();
                canvas.set_clip(x.clone(), y.clone());
                canvas.fill(Rgb::BLACK);
                let drawing = dashboard.draw(
                    Widget::Panel(0),
                    &mut canvas,
                    SCALE,
                    Rgb::BLACK,
                );
                std::hint::black_box(drawing);
            }
            println!(
                "  part {x:?} x {y:?}: {} us",
                (one.elapsed() / frames).as_micros()
            );
        }
        let columns = shift(shift_x(cpu_columns_area(), 20.0), 20.0);
        for (widget, area) in [
            (Widget::Cpu, cpu_columns_area()),
            (Widget::Pane(Content::Cpu, Glass::Hologram), columns),
        ] {
            let clip = pixels_of(area);
            let one = std::time::Instant::now();
            for _ in 0..frames {
                let clip = Some(clip.clone());
                std::hint::black_box(paint(&dashboard, widget, clip));
            }
            let each = (one.elapsed() / frames).as_micros();
            println!("  {widget:?} alone, a new buffer included: {each} us");
        }
        println!(
            "panel glide frame ({} parts): {} us",
            clips.len(),
            per_frame.as_micros()
        );
    }

    #[test]
    fn snaps_areas_to_whole_pixels() {
        use super::{Area, snap_area};
        let area = |x0, y0, x1, y1| Area { x0, y0, x1, y1 };
        assert_eq!(
            snap_area(area(1.3, 2.6, 7.5, 9.49)),
            area(1.0, 3.0, 8.0, 9.0)
        );
        // Neighbours sharing an edge still meet.
        let (left, right) =
            (area(0.0, 0.0, 4.4, 1.0), area(4.4, 0.0, 9.0, 1.0));
        assert_eq!(snap_area(left).x1, snap_area(right).x0);
        // A thin line keeps a pixel; a sliver less than half doesn't.
        assert_eq!(snap_area(area(3.6, 0.0, 4.2, 1.0)).x1, 5.0);
        assert_eq!(snap_area(area(3.6, 0.0, 3.9, 1.0)).x1, 4.0);
        let empty = snap_area(area(3.6, 0.0, 3.9, 1.0));
        assert!(empty.x1 <= empty.x0);
    }

    #[test]
    fn panel_rectangles_are_solid() {
        // At a fractional scale, the CPU block's columns and bars are
        // drawn without partly covered pixels: every pixel is the
        // background, solid ink or the track's one blend of the two.
        let mut dashboard = Dashboard::default();
        dashboard.update(busy(1));
        dashboard.settle();
        let (pixels, _) = paint(&dashboard, Widget::Cpu, None);
        let colours: std::collections::BTreeSet<u32> = pixels
            .chunks(CANVAS.0)
            .take(170)
            .skip(46)
            .flat_map(|row| row.iter().take(370).copied())
            .collect();
        assert!(
            colours.len() <= 3,
            "{} colours: {colours:x?}",
            colours.len()
        );
    }

    #[test]
    fn a_monitor_goes_round_the_panel() {
        let mut dashboard = Dashboard::default();
        dashboard.update(busy(1));
        let (plain, areas) = (
            dashboard.size(Widget::Panel(0)),
            dashboard.quick_areas(Widget::Panel(0)),
        );
        let choice = crate::skin::Choice::named("crt");
        let spec = crate::crt::load(&choice).unwrap().spec;
        let (x, y) = spec.spot();
        let images = Vec::new();
        dashboard.set_monitor(Some(crate::crt::Monitor { spec, images }));
        let round = dashboard.size(Widget::Panel(0));
        assert!(round.0 > plain.0 + x && round.1 > plain.1 + y);
        let moved = dashboard.quick_areas(Widget::Panel(0));
        assert_eq!(moved.len(), areas.len());
        for (from, to) in areas.iter().zip(&moved) {
            assert!((to.x0 - from.x0 - x).abs() < 0.001);
            assert!((to.y1 - from.y1 - y).abs() < 0.001);
        }
    }

    #[test]
    fn the_monitors_button_turns_the_panel_off() {
        use super::Action;
        use std::time::Duration;

        let mut dashboard = Dashboard::default();
        dashboard.update(busy(1));
        let places = ["A", "B"].map(str::to_owned);
        dashboard.screens.set_places(places.to_vec());
        let choice = crate::skin::Choice::named("crt");
        let spec = crate::crt::load(&choice).unwrap().spec;
        let images = Vec::new();
        dashboard.set_monitor(Some(crate::crt::Monitor { spec, images }));
        let draw = |dashboard: &Dashboard, at| {
            let (w, h) = dashboard.size(Widget::Panel(at));
            assert!(w <= 700.0 && h <= 700.0);
            let mut pixels = vec![0; 700 * 700];
            let mut canvas = Canvas::new(700, 700, &mut pixels).unwrap();
            canvas.fill(Rgb::BLACK);
            let widget = Widget::Panel(at);
            let drawn = dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
            (drawn.labels.len(), drawn.hits[0].action.clone(), pixels)
        };
        let on = draw(&dashboard, 1);
        assert!(on.0 > 0);
        assert_eq!(on.1, Action::PanelPower(1));
        dashboard.screens.switch(1);
        assert_eq!(dashboard.panel_power_areas(Widget::Panel(1)).len(), 3);
        assert_eq!(dashboard.panel_power_areas(Widget::Panel(0)).len(), 0);
        assert!(!dashboard.advance_power(Duration::MAX));
        let off = draw(&dashboard, 1);
        assert_eq!((off.0, off.1), (0, Action::PanelPower(1)));
        assert!(
            off.2.iter().all(|pixel| pixel.trailing_zeros() >= 24),
            "dark"
        );
        assert_eq!(dashboard.quick_areas(Widget::Panel(1)).len(), 0);
        assert_eq!(draw(&dashboard, 0).0, on.0, "the other stays on");
        // A look without a button is always on.
        dashboard.set_monitor(None);
        assert!(dashboard.shows_data(Widget::Panel(1)));
    }

    #[test]
    fn the_weather_shows_on_the_panel_and_the_tv() {
        let mut dashboard = Dashboard {
            weather: crate::weather::Weather::sample(),
            ..Dashboard::default()
        };
        dashboard.update(busy(1));
        let choice = crate::skin::Choice::named("crt");
        let spec = crate::crt::load(&choice).unwrap().spec;
        let images = Vec::new();
        let monitor = crate::crt::Monitor { spec, images };
        dashboard.set_monitor(Some(monitor));
        dashboard.screens.set_places(vec!["A".to_owned()]);
        let says = |dashboard: &Dashboard, widget: Widget| {
            let mut pixels = vec![0; 900 * 900];
            let mut canvas = Canvas::new(900, 900, &mut pixels).unwrap();
            let drawing = dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
            drawing.labels.iter().any(|l| l.text == "SPRINGFIELD")
        };
        let (panel, tv) = (Widget::Panel(0), Widget::Youtube(400, 0));
        assert!(!dashboard.shows_weather(panel) && !says(&dashboard, panel));
        dashboard.screens.turn_page(0);
        assert!(dashboard.shows_weather(panel) && says(&dashboard, panel));
        assert!(!dashboard.shows_data(panel), "readings change nothing");
        assert!(!dashboard.shows_weather(tv) && !says(&dashboard, tv));
        let weather = crate::source::Source::Weather;
        dashboard.tvs.at_mut(0).set_source(Some(weather));
        assert!(dashboard.shows_weather(tv) && says(&dashboard, tv));
    }

    #[test]
    fn a_pane_shifts_what_is_on_it() {
        let mut dashboard = Dashboard::default();
        dashboard.update(busy(0));
        dashboard.update(busy(1));
        for content in [Content::Cpu, Content::Network, Content::Gpu(0)] {
            let bare = content.widget();
            let pane = Widget::Pane(content, Glass::Hologram);
            assert_eq!(pane.bare(), bare);
            let round = super::pane::PAD * 2.0;
            let (width, height) = dashboard.size(bare);
            assert_eq!(dashboard.size(pane), (width + round, height + round));
            let areas = |widget| {
                let mut areas = dashboard.quick_areas(widget);
                areas.extend(dashboard.moving_areas(widget));
                areas
            };
            let (from, to) = (areas(bare), areas(pane));
            assert_eq!(from.len(), to.len());
            for (from, to) in from.iter().zip(&to) {
                assert!((to.x0 - from.x0 - round / 2.0).abs() < 0.001);
                assert!((to.y1 - from.y1 - round / 2.0).abs() < 0.001);
            }
        }
        let none = Widget::Pane(Content::Gpu(9), Glass::Hologram);
        assert_eq!(dashboard.size(none), (0.0, 0.0));
    }

    #[test]
    fn clipped_repaints_match_the_full_panel() {
        let mut dashboard = Dashboard::default();
        for step in 0..6 {
            dashboard.update(busy(step));
        }
        dashboard.settle();
        clipped_repaints_match(&dashboard, Widget::Panel(0));
        for glass in Glass::ALL {
            let pane = Widget::Pane(Content::Gpu(0), glass);
            clipped_repaints_match(&dashboard, pane);
        }
    }

    /// Checks that repainting any part of `widget` draws what drawing all
    /// of it does.
    fn clipped_repaints_match(dashboard: &Dashboard, widget: Widget) {
        let (full, labels) = paint(dashboard, widget, None);
        // Small windows all over the panel, as glide frames repaint.
        let (w, h) = (61, 29);
        for top in (0..CANVAS.1).step_by(23) {
            for left in (0..CANVAS.0).step_by(47) {
                let (right, bottom) =
                    (left.saturating_add(w), top.saturating_add(h));
                let clip =
                    (left..right.min(CANVAS.0), top..bottom.min(CANVAS.1));
                let (part, part_labels) =
                    paint(dashboard, widget, Some(clip.clone()));
                for y in clip.1.clone() {
                    for x in clip.0.clone() {
                        let at = y.saturating_mul(CANVAS.0).saturating_add(x);
                        assert_eq!(
                            part[at], full[at],
                            "pixel ({x}, {y}) differs when clipped to {clip:?}"
                        );
                    }
                }
                // Text anchored in or next to the window must be there.
                for label in &labels {
                    let near_x = label.x + label.size
                        >= f64::from(u32::try_from(left).unwrap())
                        && label.x - label.size
                            <= f64::from(u32::try_from(right).unwrap());
                    let near_y = label.y + label.size
                        >= f64::from(u32::try_from(top).unwrap())
                        && label.y - label.size
                            <= f64::from(u32::try_from(bottom).unwrap());
                    if near_x && near_y {
                        assert!(
                            part_labels.contains(label),
                            "'{}' missing when clipped to {clip:?}",
                            label.text
                        );
                    }
                }
            }
        }
    }

    fn split(name: &str) -> (String, String) {
        split_gpu_name(name)
    }

    #[test]
    fn splits_gpu_names() {
        assert_eq!(
            split("NVIDIA GeForce GTX 1070 Ti"),
            ("GTX".into(), "1070 Ti".into())
        );
        assert_eq!(
            split("NVIDIA GeForce RTX 2080"),
            ("RTX".into(), "2080".into())
        );
        assert_eq!(
            split("AMD Radeon RX 7900 XTX"),
            ("RX".into(), "7900 XTX".into())
        );
        assert_eq!(split("Intel(R) Arc A770"), ("ARC".into(), "A770".into()));
        assert_eq!(
            split("Intel(R) UHD Graphics"),
            (String::new(), "UHD Graphics".into())
        );
        assert_eq!(split("RTX"), (String::new(), "RTX".into()));
    }

    #[test]
    fn formats_rates() {
        assert_eq!(format_rate(400.0), "<1 MBPS");
        assert_eq!(format_rate(5_830.1), "5.8 MBPS");
        assert_eq!(format_rate(250_000.0), "250 MBPS");
    }

    #[test]
    fn ring_readings() {
        let gpu = Gpu {
            usage: Some(58.5),
            temp_c: Some(51.5),
            temp_max_c: Some(83.0),
            fan_rpm: Some(1650),
            fan_max_rpm: None,
            power_percent: Some(150.0),
            vram_used_bytes: Some(1 << 30),
            vram_total_bytes: Some(8 << 30),
            ..Gpu::default()
        };
        assert_eq!(
            ring_reading(&gpu, Ring::Load),
            (Some(0.585), "58 %".into())
        );
        assert_eq!(ring_reading(&gpu, Ring::Temp), (Some(0.5), "52 °C".into()));
        assert_eq!(
            ring_reading(&gpu, Ring::Fan),
            (Some(0.55), "1650 rpm".into())
        );
        assert_eq!(
            ring_reading(&gpu, Ring::Power),
            (Some(1.0), "150 %".into())
        );
        assert_eq!(
            ring_reading(&gpu, Ring::Vram),
            (Some(0.125), "1.0/8.0 GB".into())
        );
        let unknown = Gpu::default();
        assert_eq!(ring_reading(&unknown, Ring::Load), (None, "--".into()));
    }

    /// Feeds `count` network readings, the `i`th downloading `i` kbit/s.
    fn feed_network(dashboard: &mut Dashboard, count: u32) {
        for i in 0..count {
            dashboard.update(Snapshot {
                network: Some(Network {
                    down_kbps: f64::from(i),
                    up_kbps: 0.0,
                    link_kbps: None,
                }),
                ..Snapshot::default()
            });
        }
    }

    #[test]
    fn keeps_the_graphs_span_of_network_history() {
        let mut dashboard = Dashboard::default();
        // 30 s at four readings a second.
        assert_eq!(dashboard.net_span(), 120);
        feed_network(&mut dashboard, 160);
        // The span, plus one sample to slide in from the left edge.
        assert_eq!(dashboard.net.len(), 121);
        assert_eq!(dashboard.net.front().map(|n| n.down_kbps), Some(39.0));

        dashboard.set_net_seconds(60);
        feed_network(&mut dashboard, 300);
        assert_eq!(dashboard.net.len(), 241);
        dashboard.set_net_seconds(10);
        assert_eq!(dashboard.net.len(), 41);
        assert_eq!(dashboard.net.back().map(|n| n.down_kbps), Some(299.0));
    }

    #[test]
    fn rounded_line_keeps_its_points_without_overshooting() {
        let points = [(0.0, 10.0), (1.0, 10.0), (2.0, 0.0), (3.0, 5.0)];
        let curve = super::round_line(&points, 4);
        assert_eq!(curve.len(), 13);
        // Every fourth point is one of the originals.
        for (i, point) in points.iter().enumerate() {
            let (x, y) = curve[i * 4];
            assert!((x - point.0).abs() < 1e-9 && (y - point.1).abs() < 1e-9);
        }
        // Monotone: nothing above the peak or below the valley, and the
        // flat start stays flat.
        assert!(curve.iter().all(|&(_, y)| (0.0..=10.0).contains(&y)));
        assert!(curve[..5].iter().all(|&(_, y)| (y - 10.0).abs() < 1e-9));
        // In between it curves rather than running straight.
        let (_, quarter) = curve[5];
        assert!((quarter - 7.5).abs() > 0.5);
        assert_eq!(super::round_line(&points[..1], 4), points[..1]);
    }

    #[test]
    fn rounded_line_adds_points_by_spacing() {
        assert_eq!(super::curve_steps(0.2), 1);
        assert_eq!(super::curve_steps(1.6), 4);
        assert_eq!(super::curve_steps(100.0), 8);
    }

    #[test]
    fn cuts_lines_at_the_edges() {
        let points = [(-2.0, 0.0), (2.0, 4.0), (6.0, 0.0), (12.0, 6.0)];
        let cut = super::clip_x(&points, 0.0, 10.0);
        assert_eq!(cut, vec![(0.0, 2.0), (2.0, 4.0), (6.0, 0.0), (10.0, 4.0)]);
        assert_eq!(super::clip_x(&points, 20.0, 30.0), Vec::new());
    }

    #[test]
    fn sizes_each_widget() {
        let mut dashboard = Dashboard::default();
        dashboard.update(Snapshot {
            gpus: vec![Gpu::default(); 3],
            ..Snapshot::default()
        });
        assert_eq!(dashboard.size(Widget::Cpu), (195.0, 98.0));
        assert_eq!(dashboard.size(Widget::Network), (195.0, 109.0));
        assert_eq!(dashboard.size(Widget::Gpu(2)), (195.0, 90.0));
        assert_eq!(dashboard.size(Widget::Gpu(3)), (0.0, 0.0), "no 4th GPU");
        // Three GPUs: two columns, two rows.
        assert_eq!(dashboard.size(Widget::Gpus), (432.5, 90.0 * 2.0 + 16.0));
        let (panel_w, _) = dashboard.size(Widget::Panel(0));
        assert!((panel_w - 432.5).abs() < f64::EPSILON);
    }

    #[test]
    fn grows_a_row_per_two_gpus() {
        let mut dashboard = Dashboard::default();
        let (_, empty) = dashboard.size(Widget::Panel(0));
        dashboard.update(Snapshot {
            gpus: vec![Gpu::default(), Gpu::default()],
            ..Snapshot::default()
        });
        let (_, two) = dashboard.size(Widget::Panel(0));
        dashboard.update(Snapshot {
            gpus: vec![Gpu::default(); 3],
            ..Snapshot::default()
        });
        let (_, three) = dashboard.size(Widget::Panel(0));
        assert!(two > empty);
        assert!(three > two);
    }

    #[test]
    fn draws_without_panicking_and_labels_everything() {
        let mut dashboard = Dashboard::default();
        dashboard.update(Snapshot {
            cpu: Cpu {
                total: Some(10.0),
                per_core: vec![10.0; 12],
                clock_ghz: Some(4.3),
                cores: Vec::new(),
            },
            gpus: vec![Gpu {
                name: "NVIDIA GeForce RTX 2080".into(),
                ..Gpu::default()
            }],
            ..Snapshot::default()
        });
        // 1440p scale; the widgets are about 623 x 380 pixels there.
        let scale = 1.44;
        let (w, h) = dashboard.size(Widget::Panel(0));
        assert!(w * scale < 700.0 && h * scale < 450.0);
        let mut buffer = vec![0_u32; 700 * 450];
        let labels = {
            let mut canvas = Canvas::new(700, 450, &mut buffer).unwrap();
            dashboard.draw(Widget::Panel(0), &mut canvas, scale, Rgb::BLACK)
        };
        let texts: Vec<&str> =
            labels.labels.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.contains(&"CPU THREADS"));
        assert!(texts.contains(&"4.30 GHZ · 6C / 12T"));
        assert!(texts.contains(&"C6"));
        assert!(texts.contains(&"2080"));
        assert!(texts.contains(&"RTX"));
        assert!(texts.contains(&"NOW"));
        assert!(buffer.iter().any(|&p| p != 0), "something drawn");
    }

    #[test]
    fn hidden_parts_leave_no_gap() {
        let mut dashboard = Dashboard::default();
        let gpu = |name: &str| Gpu {
            name: name.into(),
            ..Gpu::default()
        };
        dashboard.update(Snapshot {
            gpus: vec![gpu("GTX 1070 Ti"), gpu("RTX 2080")],
            ..Snapshot::default()
        });
        let (_, full) = dashboard.size(Widget::Panel(0));
        dashboard.set_parts(Parts {
            cpu: false,
            network: false,
            gpus: Some(vec![1]),
            ..Parts::default()
        });
        let (_, trimmed) = dashboard.size(Widget::Panel(0));
        assert!(trimmed < full / 2.0, "{trimmed} vs {full}");
        let mut buffer = vec![0_u32; 700 * 450];
        let drawing = {
            let mut canvas = Canvas::new(700, 450, &mut buffer).unwrap();
            dashboard.draw(Widget::Panel(0), &mut canvas, 1.44, Rgb::BLACK)
        };
        let texts: Vec<&str> =
            drawing.labels.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.contains(&"2080"));
        assert!(!texts.contains(&"1070 Ti"));
        assert!(!texts.contains(&"CPU THREADS"));
        assert!(!texts.contains(&"NETWORK"));
    }
}
