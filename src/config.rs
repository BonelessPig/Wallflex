//! Settings from `config.toml`: the background (a colour, transparent
//! or a picture) and which widgets go where on each monitor. The file
//! format is documented in `config.default.toml`, which is also written
//! for new users.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::backdrop::{Backdrop, Background, Fit, Wallpaper};
use crate::color::Rgb;
use crate::deck::{Controls, Stop, Wind};
use crate::geometry::Rect;
use crate::media::Works;
use crate::pace::Mode;
use crate::skin;
use crate::source::{Channel, Lineup, Source};
use crate::tv;
use crate::weather::{self, Units};
use crate::widgets::{
    BookLook, CameraLook, ClockLook, Colors, Content, Glass, Parts, Prop,
    WeatherLook, Widget, YOUTUBE_DEFAULT_WIDTH, YOUTUBE_WIDTH_RANGE,
};

/// The commented default config, written on first run.
pub const DEFAULT_CONFIG: &str = include_str!("../config.default.toml");

/// Seconds of history the network graph shows by default.
const DEFAULT_NET_SECONDS: u32 = crate::widgets::NET_DEFAULT_SECONDS;
/// Seconds of history the network graph can show.
const NET_SECONDS_RANGE: std::ops::RangeInclusive<u32> = 10..=300;

/// Longest channel name, in characters.
const CHANNEL_NAME_MAX: usize = 40;
/// Default gap from the anchored edges, in design units.
const DEFAULT_OFFSET: f64 = 64.0;
/// Smallest and largest `size` accepted.
const SIZE_RANGE: (f64, f64) = (0.25, 4.0);
/// Smallest and largest `image_zoom` accepted.
const ZOOM_RANGE: (f64, f64) = (0.1, 10.0);

/// Validated settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Background colour, or transparent; a layout can change it.
    pub background: Background,
    /// Picture shown on every monitor whose layout doesn't change it.
    pub image: Option<PathBuf>,
    /// How pictures are fitted, unless a layout says otherwise.
    pub image_fit: Fit,
    /// Layouts in file order; a monitor uses the first that matches.
    pub layouts: Vec<Layout>,
    /// Discord, if set up.
    pub discord: Option<DiscordSettings>,
    /// How smoothly to animate.
    pub performance: Mode,
    /// Your internet plan's download speed (Mbit/s), if set: the network
    /// graph's colours reach red there (or at the adapter's speed, if
    /// that's lower).
    pub net_max_mbps: Option<f64>,
    /// How many seconds of history the network graph shows.
    pub net_seconds: u32,
    /// Which parts the panel shows.
    pub parts: Parts,
    /// What the `YouTube` widget can show: the link it starts with, and
    /// the channels.
    pub lineup: Lineup,
    /// The TV round the `YouTube` widget's video, if any.
    pub tv: Option<skin::Choice>,
    /// The skin of the hand that holds the channel guide, unless it's as
    /// drawn.
    pub hand: Option<Rgb>,
    /// The record and tape players the visualizers are, in the order of
    /// [`Widget::Visualizer`]'s numbers, from 1.
    pub players: Vec<skin::Choice>,
    /// What their buttons do.
    pub controls: Controls,
    /// The computer monitor the panel is shown on, if any.
    pub monitor: Option<skin::Choice>,
    /// Where the weather is for, and its units.
    pub weather: weather::Settings,
    /// Whether to ask GitHub once a day if there's a newer Wallflex.
    pub check_for_updates: bool,
}

/// The `[discord]` section: your Discord application's details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscordSettings {
    /// Application (client) id.
    pub client_id: String,
    /// Client secret.
    pub client_secret: String,
    /// Redirect URI registered for the application.
    pub redirect_uri: String,
    /// Bot token, for who's online and friends.
    pub bot_token: Option<String>,
    /// Friends' user ids, for the FRIENDS page.
    pub friends: Vec<String>,
}

/// What goes on the monitors a [`MonitorMatch`] selects.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Which monitors this layout is for.
    pub monitor: MonitorMatch,
    /// Scale factor for everything in it.
    pub size: f64,
    /// The widgets, drawn in order.
    pub widgets: Vec<Placement>,
    /// Its own background, if it changes the top-level one.
    pub background: Option<Background>,
    /// Its own picture, or none, if it changes the top-level one.
    pub image: ImageChoice,
    /// How its picture is fitted, if it changes the top-level setting.
    pub image_fit: Option<Fit>,
    /// How much bigger its picture is drawn, if set (else automatic).
    pub image_zoom: Option<f64>,
    /// How far its picture is moved (right, down), in pixels.
    pub image_offset: (f64, f64),
}

/// A layout's `image`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ImageChoice {
    /// Left out: the top-level picture, if any.
    #[default]
    Inherit,
    /// `image = ""`: no picture on these monitors.
    Off,
    /// This picture.
    Path(PathBuf),
}

/// One widget and where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The widget.
    pub widget: Widget,
    /// The colours it has instead of its look's own.
    pub colors: Colors,
    /// The corner or edge it sits against.
    pub anchor: Anchor,
    /// How far in from that corner or edge, in design units.
    pub offset: (f64, f64),
    /// How big it's drawn, on top of the layout's size (which alone
    /// scales `offset`, so resizing a widget keeps it where it's put).
    pub size: f64,
}

/// The TVs and players on the desktop, as [`Self::number`] finds them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Numbered {
    /// Where each TV is: its monitor's name, and a number if that has
    /// more. What it's set to is kept by this.
    pub tvs: Vec<String>,
    /// Where each panel is, likewise.
    pub panels: Vec<String>,
    /// Where each thing on the desk or shelf is: its monitor's name, its
    /// kind, and a number if there are more. Its state is kept by this.
    pub props: Vec<String>,
    /// Which of [`Settings::players`] each record or tape player is, from
    /// 1, and the number of the first TV on its monitor.
    pub players: Vec<(u8, Option<usize>)>,
}

impl Numbered {
    /// Gives each TV, panel and player in `layout`, for the monitor called
    /// `monitor`, a number of its own, so that each works by itself.
    pub fn number(&mut self, layout: &mut Layout, monitor: &str) {
        let place = |before: usize| match before {
            0 => monitor.to_owned(),
            more => format!("{monitor} {}", more.saturating_add(1)),
        };
        let first_panel = self.panels.len();
        for placement in &mut layout.widgets {
            if let Widget::Panel(at) = &mut placement.widget {
                let before = self.panels.len().saturating_sub(first_panel);
                *at = u8::try_from(self.panels.len()).unwrap_or(u8::MAX);
                self.panels.push(place(before));
            }
        }
        let mut kinds: Vec<&str> = Vec::new();
        for placement in &mut layout.widgets {
            if let Widget::Prop(prop, at) = &mut placement.widget {
                let kind = prop.kind();
                let before = kinds.iter().filter(|k| **k == kind).count();
                kinds.push(kind);
                *at = u8::try_from(self.props.len()).unwrap_or(u8::MAX);
                self.props.push(match before {
                    0 => format!("{monitor} {kind}"),
                    more => {
                        format!("{monitor} {kind} {}", more.saturating_add(1))
                    }
                });
            }
        }
        let first = self.tvs.len();
        for placement in &mut layout.widgets {
            if let Widget::Youtube(_, set) = &mut placement.widget {
                let before = self.tvs.len().saturating_sub(first);
                *set = u8::try_from(self.tvs.len()).unwrap_or(u8::MAX);
                self.tvs.push(place(before));
            }
        }
        let tv = (self.tvs.len() > first).then_some(first);
        for placement in &mut layout.widgets {
            if let Widget::Visualizer(player @ 1..) = &mut placement.widget {
                self.players.push((*player, tv));
                *player = u8::try_from(self.players.len()).unwrap_or(u8::MAX);
            }
        }
    }
}

/// Which monitors a layout applies to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonitorMatch {
    /// Every monitor.
    Any,
    /// The primary monitor.
    Primary,
    /// Monitors with this resolution.
    Resolution(i32, i32),
    /// The monitor with this Windows name (`DISPLAY2`), any case.
    Name(String),
}

/// A monitor, as far as layout matching cares.
#[derive(Clone, Copy, Debug)]
pub struct MonitorInfo<'a> {
    /// Windows name, e.g. `\\.\DISPLAY1`.
    pub name: &'a str,
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
    /// Whether it's the primary monitor.
    pub primary: bool,
}

/// The corner, edge or centre a widget is placed against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Top-left corner.
    TopLeft,
    /// Middle of the top edge.
    Top,
    /// Top-right corner.
    TopRight,
    /// Middle of the left edge.
    Left,
    /// Centre.
    Center,
    /// Middle of the right edge.
    Right,
    /// Bottom-left corner.
    BottomLeft,
    /// Middle of the bottom edge.
    Bottom,
    /// Bottom-right corner.
    BottomRight,
}

/// Where along one axis a widget sits.
#[derive(Clone, Copy)]
enum Side {
    /// Against the start (left or top).
    Start,
    /// Centred.
    Middle,
    /// Against the end (right or bottom).
    End,
}

impl Anchor {
    /// Horizontal and vertical sides.
    fn sides(self) -> (Side, Side) {
        match self {
            Self::TopLeft => (Side::Start, Side::Start),
            Self::Top => (Side::Middle, Side::Start),
            Self::TopRight => (Side::End, Side::Start),
            Self::Left => (Side::Start, Side::Middle),
            Self::Center => (Side::Middle, Side::Middle),
            Self::Right => (Side::End, Side::Middle),
            Self::BottomLeft => (Side::Start, Side::End),
            Self::Bottom => (Side::Middle, Side::End),
            Self::BottomRight => (Side::End, Side::End),
        }
    }

    /// The offset used when x or y is left out: a gap from an edge, but
    /// none along a centred axis.
    fn default_offset(self) -> (f64, f64) {
        let gap = |side| match side {
            Side::Middle => 0.0,
            Side::Start | Side::End => DEFAULT_OFFSET,
        };
        let (horizontal, vertical) = self.sides();
        (gap(horizontal), gap(vertical))
    }

    /// Places a `size` (pixels) widget against this anchor of `area`,
    /// moved in by `offset` (pixels), then kept inside `bounds` so it
    /// never ends up off the monitor.
    pub fn place(
        self,
        area: Rect,
        size: (i32, i32),
        offset: (i32, i32),
        bounds: Rect,
    ) -> Rect {
        let (horizontal, vertical) = self.sides();
        let left = along(horizontal, (area.left, area.right), size.0, offset.0);
        let top = along(vertical, (area.top, area.bottom), size.1, offset.1);
        let left = keep_inside(left, size.0, (bounds.left, bounds.right));
        let top = keep_inside(top, size.1, (bounds.top, bounds.bottom));
        Rect {
            left,
            top,
            right: left.saturating_add(size.0),
            bottom: top.saturating_add(size.1),
        }
    }
}

/// The start position along one axis of `span` for a widget `length`
/// long, `offset` in from the chosen side.
fn along(
    side: Side,
    (start, end): (i32, i32),
    length: i32,
    offset: i32,
) -> i32 {
    match side {
        Side::Start => start.saturating_add(offset),
        Side::Middle => {
            let free = end.saturating_sub(start).saturating_sub(length);
            start.saturating_add(free / 2).saturating_add(offset)
        }
        Side::End => end.saturating_sub(offset).saturating_sub(length),
    }
}

/// Moves `position` so `length` fits inside `start..end`; if it can't
/// fit, it starts at `start`.
fn keep_inside(position: i32, length: i32, (start, end): (i32, i32)) -> i32 {
    let last = end.saturating_sub(length);
    position.min(last).max(start)
}

impl MonitorMatch {
    /// Whether `monitor` is one of the monitors this selects.
    fn matches(&self, monitor: &MonitorInfo<'_>) -> bool {
        match self {
            Self::Any => true,
            Self::Primary => monitor.primary,
            Self::Resolution(w, h) => {
                monitor.width == *w && monitor.height == *h
            }
            Self::Name(name) => {
                let short = monitor.name.trim_start_matches(r"\\.\");
                short.eq_ignore_ascii_case(name)
            }
        }
    }
}

impl Settings {
    /// The layout for `monitor`: the first one that matches.
    pub fn layout_for(&self, monitor: &MonitorInfo<'_>) -> Option<&Layout> {
        self.layouts.iter().find(|l| l.monitor.matches(monitor))
    }

    /// What goes behind the widgets on a monitor using `layout` (`None`
    /// for a monitor no layout matches): the layout's own background
    /// and picture where it gives them, else the top-level ones.
    pub fn backdrop_for(&self, layout: Option<&Layout>) -> Backdrop {
        let background =
            layout.and_then(|l| l.background).unwrap_or(self.background);
        let path = match layout.map(|l| &l.image) {
            None | Some(ImageChoice::Inherit) => self.image.clone(),
            Some(ImageChoice::Off) => None,
            Some(ImageChoice::Path(path)) => Some(path.clone()),
        };
        let fit = layout.and_then(|l| l.image_fit).unwrap_or(self.image_fit);
        Backdrop {
            background,
            image: path.map(|path| Wallpaper {
                path,
                fit,
                zoom: layout.and_then(|l| l.image_zoom),
                offset: layout.map_or((0.0, 0.0), |l| l.image_offset),
            }),
        }
    }

    /// The settings with relative picture paths made relative to `dir`
    /// (the config file's folder), and TVs looked for there.
    #[must_use]
    pub fn with_base_dir(mut self, dir: &Path) -> Self {
        let resolve = |path: &mut PathBuf| {
            if path.is_relative() {
                *path = dir.join(&*path);
            }
        };
        if let Some(path) = &mut self.image {
            resolve(path);
        }
        if let Some(tv) = &mut self.tv {
            tv.set_base_dir(dir);
        }
        for player in &mut self.players {
            player.set_base_dir(dir);
        }
        if let Some(monitor) = &mut self.monitor {
            monitor.set_base_dir(dir);
        }
        for layout in &mut self.layouts {
            if let ImageChoice::Path(path) = &mut layout.image {
                resolve(path);
            }
        }
        self
    }
}

impl Default for Settings {
    /// The built-in defaults, the same as `config.default.toml`.
    fn default() -> Self {
        Self {
            background: Background::Color(Rgb::BLACK),
            image: None,
            image_fit: Fit::Fill,
            layouts: vec![Layout {
                monitor: MonitorMatch::Any,
                size: 1.0,
                widgets: vec![Placement {
                    widget: Widget::Panel(0),
                    colors: Colors::default(),
                    anchor: Anchor::BottomRight,
                    offset: (DEFAULT_OFFSET, DEFAULT_OFFSET),
                    size: 1.0,
                }],
                background: None,
                image: ImageChoice::Inherit,
                image_fit: None,
                image_zoom: None,
                image_offset: (0.0, 0.0),
            }],
            discord: None,
            performance: Mode::Smooth,
            net_max_mbps: None,
            net_seconds: DEFAULT_NET_SECONDS,
            parts: Parts::default(),
            lineup: Lineup::default(),
            tv: Some(tv::default_choice()),
            hand: None,
            players: Vec::new(),
            controls: Controls::default(),
            monitor: None,
            weather: weather::Settings::default(),
            check_for_updates: true,
        }
    }
}

/// Why a config file was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// The file as written, before validation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    /// `"#RRGGBB"` or `"transparent"`.
    background: Option<String>,
    /// Picture file.
    image: Option<String>,
    /// `"fill"`, `"fit"`, `"stretch"` or `"center"`.
    image_fit: Option<String>,
    /// `[[layout]]` tables.
    #[serde(default)]
    layout: Vec<RawLayout>,
    /// `[discord]` table.
    discord: Option<RawDiscord>,
    /// `"smooth"` or `"light"`.
    performance: Option<String>,
    /// Whether to look for a newer version; yes if left out.
    check_for_updates: Option<bool>,
    /// `[network]` table.
    network: Option<RawNetwork>,
    /// `[panel]` table.
    panel: Option<RawPanel>,
    /// `[[channel]]` tables.
    #[serde(default)]
    channel: Vec<RawChannel>,
    /// `[youtube]` table.
    youtube: Option<RawYoutube>,
    /// `[visualizer]` table.
    visualizer: Option<RawVisualizer>,
    /// `[weather]` table.
    weather: Option<RawWeather>,
}

/// `[weather]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeather {
    /// The chosen place's name; without one, it's where the PC is.
    place: Option<String>,
    /// Its latitude.
    latitude: Option<f64>,
    /// Its longitude.
    longitude: Option<f64>,
    /// `"fahrenheit"` or `"celsius"`.
    units: Option<String>,
}

/// `[visualizer]` as written.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVisualizer {
    /// The record or tape player visualizers look like unless they have
    /// a `style` of their own, or `"none"`.
    style: Option<String>,
    /// What rewind and fast forward do: `"skip"`, `"fast"` or
    /// `"video"`.
    wind: Option<String>,
    /// What stop does: `"pause"` or `"close"`.
    stop: Option<String>,
    /// What the buttons work: `"playing"`, `"tv"` or `"app"`.
    works: Option<String>,
}

/// A `[[channel]]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChannel {
    /// What to call it (its link's own name if left out).
    name: Option<String>,
    /// What's on it.
    link: String,
}

/// `[youtube]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawYoutube {
    /// The link to start with (`""` for none).
    link: Option<String>,
    /// The TV round the video, or `"none"`.
    tv: Option<String>,
    /// The skin colour of the hand with the channel guide.
    hand: Option<String>,
    /// The colour of the TV's plastic.
    plastic: Option<String>,
    /// The TV's wood: a name or a colour.
    wood: Option<String>,
}

/// `[panel]` as written: which parts show (all if left out).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPanel {
    /// The computer monitor it's shown on, or `"none"`.
    style: Option<String>,
    /// The colour of that monitor's plastic.
    plastic: Option<String>,
    /// That monitor's wood: a name or a colour.
    wood: Option<String>,
    /// CPU columns.
    cpu: Option<bool>,
    /// Network graph.
    network: Option<bool>,
    /// RAM line.
    ram: Option<bool>,
    /// SSD temperatures.
    ssd: Option<bool>,
    /// GPU numbers to show, 1 = the first.
    gpus: Option<Vec<i64>>,
}

/// `[network]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNetwork {
    /// Internet download speed, Mbit/s.
    max_mbps: Option<f64>,
    /// Seconds of history the graph shows.
    seconds: Option<i64>,
}

/// `[discord]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDiscord {
    /// Application id.
    client_id: String,
    /// Client secret.
    client_secret: String,
    /// Redirect URI.
    redirect_uri: Option<String>,
    /// Bot token.
    bot_token: Option<String>,
    /// Friends' user ids.
    #[serde(default)]
    friends: Vec<String>,
}

/// One `[[layout]]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLayout {
    /// Which monitors.
    monitor: Option<String>,
    /// Scale factor.
    size: Option<f64>,
    /// `"#RRGGBB"` or `"transparent"`.
    background: Option<String>,
    /// Picture file, or `""` for none.
    image: Option<String>,
    /// How the picture is fitted.
    image_fit: Option<String>,
    /// How much bigger the picture is drawn.
    image_zoom: Option<f64>,
    /// How far the picture is moved, `[x, y]` in pixels.
    image_offset: Option<Vec<f64>>,
    /// `[[layout.widget]]` tables.
    #[serde(default)]
    widget: Vec<RawWidget>,
}

/// One `[[layout.widget]]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWidget {
    /// Widget name.
    kind: String,
    /// Anchor name.
    anchor: Option<String>,
    /// Horizontal offset.
    x: Option<f64>,
    /// Vertical offset.
    y: Option<f64>,
    /// How big, 1 being as designed.
    size: Option<f64>,
    /// GPU number for `kind = "gpu"`, from 1.
    gpu: Option<u32>,
    /// Width in design units for `kind = "youtube"`.
    width: Option<u16>,
    /// The record or tape player `kind = "visualizer"` looks like, or how
    /// `kind = "guides"` does.
    style: Option<String>,
    /// The colour of its plastic.
    plastic: Option<String>,
    /// Its wood: a name or a colour.
    wood: Option<String>,
    /// The colour of what's in it.
    liquid: Option<String>,
    /// The colour of its light.
    light: Option<String>,
}

/// The visualizers' looks, collected while reading their widgets.
struct Looks {
    /// The one for widgets that don't say.
    usual: Option<skin::Choice>,
    /// The players in use so far.
    players: Vec<skin::Choice>,
}

impl Looks {
    /// The number [`Widget::Visualizer`] has for `style` in these `colors`.
    fn number(
        &mut self,
        style: Option<&str>,
        colors: Colors,
    ) -> Result<u8, String> {
        let look = match style {
            None => self.usual.clone(),
            Some(_) => parse_look(style).map_err(|e| format!("style: {e}"))?,
        };
        let Some(look) = look else {
            return Ok(0);
        };
        let look = look.colored(colors);
        let known = self.players.iter().position(|player| *player == look);
        let index = known.unwrap_or(self.players.len());
        if known.is_none() {
            self.players.push(look);
        }
        index
            .checked_add(1)
            .and_then(|number| u8::try_from(number).ok())
            .ok_or_else(|| "too many different looks".to_owned())
    }
}

/// Parses and validates a config file's text.
///
/// # Errors
///
/// A [`ConfigError`] saying what's wrong and where.
pub fn parse(text: &str) -> Result<Settings, ConfigError> {
    let raw: RawConfig =
        toml::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
    let background = raw
        .background
        .as_deref()
        .map(parse_background)
        .transpose()
        .map_err(ConfigError)?
        .unwrap_or(Background::Color(Rgb::BLACK));
    let image = match raw.image.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(path) => Some(PathBuf::from(path)),
    };
    let image_fit = raw
        .image_fit
        .as_deref()
        .map(parse_fit)
        .transpose()
        .map_err(ConfigError)?
        .unwrap_or_default();
    let visualizer = raw.visualizer.unwrap_or_default();
    let style = visualizer.style;
    let controls = Controls {
        wind: parse_wind(visualizer.wind.as_deref()).map_err(ConfigError)?,
        stop: parse_stop(visualizer.stop.as_deref()).map_err(ConfigError)?,
        works: parse_works(visualizer.works.as_deref()).map_err(ConfigError)?,
    };
    let mut looks = Looks {
        usual: parse_look(style.as_deref())
            .map_err(|e| ConfigError(format!("visualizer: style: {e}")))?,
        players: Vec::new(),
    };
    let layouts = parse_layouts(raw.layout, &mut looks)?;
    let discord = raw
        .discord
        .map(parse_discord)
        .transpose()
        .map_err(|e| ConfigError(format!("discord: {e}")))?;
    let performance = match raw.performance.as_deref() {
        None | Some("smooth") => Mode::Smooth,
        Some("light") => Mode::Light,
        Some(other) => {
            return Err(ConfigError(format!(
                "performance: '{other}' isn't \"smooth\" or \"light\""
            )));
        }
    };
    let monitor = parse_panel_look(raw.panel.as_ref())
        .map_err(|e| ConfigError(format!("panel: {e}")))?;
    let parts = raw
        .panel
        .map(parse_panel)
        .transpose()
        .map_err(|e| ConfigError(format!("panel: {e}")))?
        .unwrap_or_default();
    let net_seconds =
        parse_net_seconds(raw.network.as_ref().and_then(|n| n.seconds))?;
    let net_max_mbps = match raw.network.and_then(|n| n.max_mbps) {
        Some(mbps) if mbps.is_finite() && mbps > 0.0 => Some(mbps),
        Some(mbps) => {
            return Err(ConfigError(format!(
                "network: max_mbps = {mbps} must be more than 0"
            )));
        }
        None => None,
    };
    let (link, tv) = parse_youtube(raw.youtube.as_ref())
        .map_err(|e| ConfigError(format!("youtube: {e}")))?;
    let hand = parse_hand(raw.youtube.as_ref())
        .map_err(|e| ConfigError(format!("youtube: {e}")))?;
    let weather = parse_weather(raw.weather.as_ref())
        .map_err(|e| ConfigError(format!("weather: {e}")))?;
    let channels = (1_u32..)
        .zip(raw.channel)
        .map(|(number, channel)| {
            parse_channel(&channel)
                .map_err(|e| ConfigError(format!("channel {number}: {e}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Settings {
        background,
        image,
        image_fit,
        layouts,
        discord,
        performance,
        net_max_mbps,
        net_seconds,
        parts,
        lineup: Lineup { link, channels },
        tv,
        hand,
        players: looks.players,
        controls,
        monitor,
        weather,
        check_for_updates: raw.check_for_updates.unwrap_or(true),
    })
}

/// Validates the layouts, collecting the visualizers' `looks`.
fn parse_layouts(
    raw: Vec<RawLayout>,
    looks: &mut Looks,
) -> Result<Vec<Layout>, ConfigError> {
    (1_u32..)
        .zip(raw)
        .map(|(number, layout)| {
            parse_layout(layout, looks)
                .map_err(|e| ConfigError(format!("layout {number}: {e}")))
        })
        .collect()
}

/// Validates the name of a widget's look: `None` for none.
fn parse_look(name: Option<&str>) -> Result<Option<skin::Choice>, String> {
    let name = name.map_or(skin::NONE, str::trim);
    if name == skin::NONE {
        return Ok(None);
    }
    let choice = skin::Choice::new(name).ok_or_else(|| {
        format!(
            "'{name}' isn't a name (letters, digits, - and _; \"{}\" for \
             none)",
            skin::NONE
        )
    })?;
    Ok(Some(choice))
}

/// `look` in the `plastic` and `wood` its section gives, if any.
fn colored(
    look: Option<skin::Choice>,
    section: Option<[&Option<String>; 2]>,
) -> Result<Option<skin::Choice>, String> {
    let [plastic, wood] =
        section.map_or([None; 2], |texts| texts.map(Option::as_deref));
    let colors = Colors::read([plastic, wood, None, None])?;
    Ok(look.map(|look| look.colored(colors)))
}

/// Parses `[visualizer] wind`, if given.
fn parse_wind(wind: Option<&str>) -> Result<Wind, String> {
    match wind {
        None | Some("skip") => Ok(Wind::Skip),
        Some("fast") => Ok(Wind::Fast),
        Some("video") => Ok(Wind::Video),
        Some(other) => Err(format!(
            "visualizer: wind: '{other}' isn't \"skip\", \"fast\" or \"video\""
        )),
    }
}

/// Parses `[visualizer] stop`, if given.
fn parse_stop(stop: Option<&str>) -> Result<Stop, String> {
    match stop {
        None | Some("pause") => Ok(Stop::Pause),
        Some("close") => Ok(Stop::Close),
        Some(other) => Err(format!(
            "visualizer: stop: '{other}' isn't \"pause\" or \"close\""
        )),
    }
}

/// Parses `[visualizer] works`, if given.
fn parse_works(works: Option<&str>) -> Result<Works, String> {
    match works {
        None | Some("playing") => Ok(Works::Playing),
        Some("tv") => Ok(Works::Tv),
        Some("app") => Ok(Works::App),
        Some(other) => Err(format!(
            "visualizer: works: '{other}' isn't \"playing\", \"tv\" or \"app\""
        )),
    }
}

/// Checks `[network] seconds`, if given.
fn parse_net_seconds(seconds: Option<i64>) -> Result<u32, ConfigError> {
    let Some(seconds) = seconds else {
        return Ok(DEFAULT_NET_SECONDS);
    };
    u32::try_from(seconds)
        .ok()
        .filter(|s| NET_SECONDS_RANGE.contains(s))
        .ok_or_else(|| {
            ConfigError(format!(
                "network: seconds = {seconds} must be from {} to {}",
                NET_SECONDS_RANGE.start(),
                NET_SECONDS_RANGE.end()
            ))
        })
}

/// Validates what `[panel]` says of the monitor the panel's on.
fn parse_panel_look(
    raw: Option<&RawPanel>,
) -> Result<Option<skin::Choice>, String> {
    let style = raw.and_then(|p| p.style.as_deref());
    let look = parse_look(style).map_err(|e| format!("style: {e}"))?;
    colored(look, raw.map(|p| [&p.plastic, &p.wood]))
}

/// Validates `[panel]`.
fn parse_panel(raw: RawPanel) -> Result<Parts, String> {
    let gpus = raw
        .gpus
        .map(|numbers| {
            numbers
                .into_iter()
                .map(|n| {
                    usize::try_from(n)
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .ok_or_else(|| {
                            format!("gpus: {n} isn't a GPU number (1 or more)")
                        })
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;
    Ok(Parts {
        cpu: raw.cpu.unwrap_or(true),
        network: raw.network.unwrap_or(true),
        ram: raw.ram.unwrap_or(true),
        ssd: raw.ssd.unwrap_or(true),
        gpus,
    })
}

/// Reads a link the TV can show.
fn parse_source(text: &str) -> Result<Source, String> {
    Source::parse(text).ok_or_else(|| {
        format!("link: '{text}' isn't a web address (https://...)")
    })
}

/// Validates a `[[channel]]`.
fn parse_channel(raw: &RawChannel) -> Result<Channel, String> {
    let source = parse_source(raw.link.trim())?;
    let name = raw.name.as_deref().unwrap_or_default().trim();
    if name.chars().count() > CHANNEL_NAME_MAX {
        return Err(format!(
            "name: at most {CHANNEL_NAME_MAX} characters, please"
        ));
    }
    let name = if name.is_empty() {
        source.label()
    } else {
        name.to_owned()
    };
    Ok(Channel { name, source })
}

/// Validates `[youtube]`: what to play first, and the TV.
fn parse_youtube(
    raw: Option<&RawYoutube>,
) -> Result<(Option<Source>, Option<skin::Choice>), String> {
    let text = |field: Option<&String>| field.map(|t| t.trim().to_owned());
    let link = match text(raw.and_then(|r| r.link.as_ref())) {
        Some(text) if !text.is_empty() => Some(parse_source(&text)?),
        _ => None,
    };
    let tv = match text(raw.and_then(|r| r.tv.as_ref())) {
        None => Some(tv::default_choice()),
        Some(name) => {
            parse_look(Some(&name)).map_err(|e| format!("tv: {e}"))?
        }
    };
    let tv = colored(tv, raw.map(|r| [&r.plastic, &r.wood]))?;
    Ok((link, tv))
}

/// Reads `[youtube] hand`, if given.
fn parse_hand(raw: Option<&RawYoutube>) -> Result<Option<Rgb>, String> {
    let Some(color) = raw.and_then(|r| r.hand.as_ref()) else {
        return Ok(None);
    };
    Rgb::from_hex(color.trim())
        .map(Some)
        .ok_or_else(|| format!("hand: '{color}' isn't #RRGGBB"))
}

/// Validates the `[weather]` section.
fn parse_weather(
    raw: Option<&RawWeather>,
) -> Result<weather::Settings, String> {
    let Some(raw) = raw else {
        return Ok(weather::Settings::default());
    };
    let units = match raw.units.as_deref() {
        None => None,
        Some("fahrenheit") => Some(Units::Fahrenheit),
        Some("celsius") => Some(Units::Celsius),
        Some(other) => {
            return Err(format!(
                "units: '{other}' isn't \"fahrenheit\" or \"celsius\""
            ));
        }
    };
    let place = match (&raw.place, raw.latitude, raw.longitude) {
        (None, None, None) => weather::Place::Here,
        (Some(name), Some(latitude), Some(longitude)) => {
            let fits = (-90.0..=90.0).contains(&latitude)
                && (-180.0..=180.0).contains(&longitude);
            if !fits {
                return Err("latitude must be -90 to 90, and longitude -180 \
                            to 180"
                    .to_owned());
            }
            let name = weather::check_name(name)?;
            weather::Place::At(name, latitude, longitude)
        }
        _ => {
            return Err("place, latitude and longitude go together (the \
                        settings app finds them)"
                .to_owned());
        }
    };
    Ok(weather::Settings { place, units })
}

/// Default redirect URI, as `DiscordBridge`'s setup guide registers.
const DEFAULT_REDIRECT: &str = "http://localhost";

/// Validates the `[discord]` section.
fn parse_discord(raw: RawDiscord) -> Result<DiscordSettings, String> {
    let is_id =
        |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !is_id(&raw.client_id) {
        return Err("client_id must be the application's number".into());
    }
    if raw.client_secret.trim().is_empty() {
        return Err("client_secret is empty".into());
    }
    if let Some(bad) = raw.friends.iter().find(|f| !is_id(f)) {
        return Err(format!("friends: '{bad}' isn't a user id"));
    }
    Ok(DiscordSettings {
        client_id: raw.client_id,
        client_secret: raw.client_secret,
        redirect_uri: raw
            .redirect_uri
            .unwrap_or_else(|| DEFAULT_REDIRECT.to_owned()),
        bot_token: raw.bot_token.filter(|t| !t.trim().is_empty()),
        friends: raw.friends,
    })
}

/// Checks a layout's or widget's `size`, 1 without one.
fn parse_size(size: Option<f64>) -> Result<f64, String> {
    let size = size.unwrap_or(1.0);
    if !(SIZE_RANGE.0..=SIZE_RANGE.1).contains(&size) {
        return Err(format!(
            "size {size} is outside {} to {}",
            SIZE_RANGE.0, SIZE_RANGE.1
        ));
    }
    Ok(size)
}

/// Validates one layout.
fn parse_layout(raw: RawLayout, looks: &mut Looks) -> Result<Layout, String> {
    let monitor = parse_monitor(raw.monitor.as_deref().unwrap_or("*"))?;
    let size = parse_size(raw.size)?;
    let widgets = (1_u32..)
        .zip(raw.widget)
        .map(|(number, widget)| {
            parse_widget(&widget, looks)
                .map_err(|e| format!("widget {number}: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let background = raw
        .background
        .as_deref()
        .map(parse_background)
        .transpose()?;
    let image = match raw.image.as_deref().map(str::trim) {
        None => ImageChoice::Inherit,
        Some("") => ImageChoice::Off,
        Some(path) => ImageChoice::Path(PathBuf::from(path)),
    };
    let image_fit = raw.image_fit.as_deref().map(parse_fit).transpose()?;
    let image_zoom = raw
        .image_zoom
        .map(|zoom| {
            let (low, high) = ZOOM_RANGE;
            if (low..=high).contains(&zoom) {
                Ok(zoom)
            } else {
                Err(format!("image_zoom {zoom} is outside {low} to {high}"))
            }
        })
        .transpose()?;
    let image_offset = match raw.image_offset.as_deref() {
        None => (0.0, 0.0),
        Some(&[x, y]) if x.is_finite() && y.is_finite() => (x, y),
        Some(_) => {
            return Err("image_offset must be [x, y], two numbers".into());
        }
    };
    Ok(Layout {
        monitor,
        size,
        widgets,
        background,
        image,
        image_fit,
        image_zoom,
        image_offset,
    })
}

/// Parses a `background` value.
fn parse_background(text: &str) -> Result<Background, String> {
    if text.trim().eq_ignore_ascii_case("transparent") {
        return Ok(Background::Transparent);
    }
    Rgb::from_hex(text).map(Background::Color).ok_or_else(|| {
        format!(
            "background: '{text}' isn't a #RRGGBB colour or \"transparent\""
        )
    })
}

/// Parses an `image_fit` value.
fn parse_fit(text: &str) -> Result<Fit, String> {
    Ok(match text {
        "fill" => Fit::Fill,
        "fit" => Fit::Contain,
        "stretch" => Fit::Stretch,
        "center" | "centre" => Fit::Center,
        "span" => Fit::Span,
        other => {
            return Err(format!(
                "image_fit: '{other}' isn't \"fill\", \"fit\", \"stretch\", \
                 \"center\" or \"span\""
            ));
        }
    })
}

/// Validates one widget.
fn parse_widget(
    raw: &RawWidget,
    looks: &mut Looks,
) -> Result<Placement, String> {
    let colors = Colors::read([
        raw.plastic.as_deref(),
        raw.wood.as_deref(),
        raw.liquid.as_deref(),
        raw.light.as_deref(),
    ])?;
    let widget = match (raw.kind.as_str(), raw.gpu) {
        ("panel", None) => Widget::Panel(0),
        ("cpu", None) => Widget::Cpu,
        ("network", None) => Widget::Network,
        ("gpus", None) => Widget::Gpus,
        ("info", None) => Widget::Info,
        ("discord", None) => Widget::Discord,
        ("clock", None) => Widget::Clock(clock_look(raw.style.as_deref())?),
        ("visualizer", None) => {
            Widget::Visualizer(looks.number(raw.style.as_deref(), colors)?)
        }
        ("guides", None) => Widget::Guides(book_look(raw.style.as_deref())?),
        ("settings", None) => {
            Widget::Settings(book_look(raw.style.as_deref())?)
        }
        ("camera", None) => {
            Widget::Camera(CameraLook::named(raw.style.as_deref()).ok_or_else(
                || bad_style(raw.style.as_deref(), &["none", "hologram"]),
            )?)
        }
        ("weather", None) => Widget::Weather(
            WeatherLook::named(raw.style.as_deref()).ok_or_else(|| {
                bad_style(raw.style.as_deref(), &["newspaper", "hologram"])
            })?,
        ),
        ("youtube", None) => {
            let width = raw.width.unwrap_or(YOUTUBE_DEFAULT_WIDTH);
            if !YOUTUBE_WIDTH_RANGE.contains(&width) {
                return Err(format!(
                    "width {width} is outside {} to {}",
                    YOUTUBE_WIDTH_RANGE.start(),
                    YOUTUBE_WIDTH_RANGE.end()
                ));
            }
            // Which it is depends on the monitors: see `Numbered`.
            Widget::Youtube(width, 0)
        }
        ("gpu", Some(number)) if number >= 1 => {
            let index = number.saturating_sub(1);
            Widget::Gpu(usize::try_from(index).map_err(|e| e.to_string())?)
        }
        ("gpu", _) => return Err("kind = \"gpu\" needs gpu = 1 or more".into()),
        (_, Some(_)) => {
            return Err("gpu = ... only goes with kind = \"gpu\"".into());
        }
        (other, None) => match Prop::named(other, raw.style.as_deref()) {
            // Which it is depends on the monitors, as for a TV.
            Some(prop) => Widget::Prop(prop?, 0),
            None => return Err(format!("unknown kind '{other}'")),
        },
    };
    if raw.width.is_some() && !matches!(widget, Widget::Youtube(..)) {
        return Err("width = ... only goes with kind = \"youtube\"".into());
    }
    let widget = match Content::of(widget) {
        Some(content) => paned(content, raw.style.as_deref())?,
        None => widget,
    };
    let elsewhere = match widget {
        Widget::Panel(_) => Some("[panel] style"),
        Widget::Youtube(..) => Some("[youtube] tv"),
        _ => None,
    };
    if let (Some(_), Some(elsewhere)) = (&raw.style, elsewhere) {
        return Err(format!(
            "style = ... doesn't go with kind = \"{}\"; use {elsewhere}",
            raw.kind
        ));
    }
    if !colors.is_default()
        && let Some(elsewhere) = match widget {
            Widget::Panel(_) => Some("[panel]"),
            Widget::Youtube(..) => Some("[youtube]"),
            _ => None,
        }
    {
        return Err(format!(
            "the colours of kind = \"{}\" go in {elsewhere}",
            raw.kind
        ));
    }
    let anchor = parse_anchor(raw.anchor.as_deref().unwrap_or("bottom-right"))?;
    let (default_x, default_y) = anchor.default_offset();
    let x = raw.x.unwrap_or(default_x);
    let y = raw.y.unwrap_or(default_y);
    if !x.is_finite() || !y.is_finite() {
        return Err("x and y must be numbers".into());
    }
    Ok(Placement {
        widget,
        colors,
        anchor,
        offset: (x, y),
        size: parse_size(raw.size)?,
    })
}

/// Says that `style` is none of `own` nor of the looks every widget has.
fn bad_style(style: Option<&str>, own: &[&str]) -> String {
    let gels = crate::widgets::Gel::all().into_iter();
    let mut all = own.to_vec();
    all.extend(gels.map(|gel| gel.names().0));
    crate::widgets::not_a_style(style.unwrap_or_default(), &all)
}

/// The look a guides or settings widget's `style` asks for.
fn book_look(style: Option<&str>) -> Result<BookLook, String> {
    BookLook::named(style)
        .ok_or_else(|| bad_style(style, &["none", "book", "hologram"]))
}

/// The widget showing `content` with this `style`: plain, or on a pane.
fn paned(content: Content, style: Option<&str>) -> Result<Widget, String> {
    match style {
        None | Some(crate::skin::NONE) => Ok(content.widget()),
        Some(style) => {
            let glass = Glass::named(style)
                .ok_or_else(|| bad_style(Some(style), &["none", "hologram"]))?;
            Ok(Widget::Pane(content, glass))
        }
    }
}

/// The look a clock's `style` asks for.
fn clock_look(style: Option<&str>) -> Result<ClockLook, String> {
    ClockLook::named(style).ok_or_else(|| {
        let all = ClockLook::all().into_iter();
        let names: Vec<_> = all.map(|((name, _), _)| name).collect();
        crate::widgets::not_a_style(style.unwrap_or_default(), &names)
    })
}

/// Parses a `monitor` value.
fn parse_monitor(text: &str) -> Result<MonitorMatch, String> {
    let text = text.trim();
    if text == "*" {
        return Ok(MonitorMatch::Any);
    }
    if text.eq_ignore_ascii_case("primary") {
        return Ok(MonitorMatch::Primary);
    }
    if let Some((w, h)) = text.split_once(['x', 'X'])
        && let (Ok(w), Ok(h)) = (w.trim().parse(), h.trim().parse())
    {
        return Ok(MonitorMatch::Resolution(w, h));
    }
    let name = text.trim_start_matches(r"\\.\");
    let is_display = name
        .get(.."DISPLAY".len())
        .is_some_and(|p| p.eq_ignore_ascii_case("DISPLAY"));
    if is_display {
        return Ok(MonitorMatch::Name(name.to_owned()));
    }
    Err(format!(
        "monitor '{text}' isn't \"*\", \"primary\", a resolution like \
         \"3440x1440\" or a name like \"DISPLAY2\""
    ))
}

/// Parses an `anchor` value.
fn parse_anchor(text: &str) -> Result<Anchor, String> {
    Ok(match text {
        "top-left" => Anchor::TopLeft,
        "top" => Anchor::Top,
        "top-right" => Anchor::TopRight,
        "left" => Anchor::Left,
        "center" | "centre" => Anchor::Center,
        "right" => Anchor::Right,
        "bottom-left" => Anchor::BottomLeft,
        "bottom" => Anchor::Bottom,
        "bottom-right" => Anchor::BottomRight,
        other => return Err(format!("unknown anchor '{other}'")),
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{
        Anchor, DEFAULT_CONFIG, ImageChoice, Layout, MonitorInfo, MonitorMatch,
        Placement, Settings, parse,
    };
    use crate::backdrop::{Background, Fit, Wallpaper};
    use crate::color::Rgb;
    use crate::geometry::Rect;
    use crate::widgets::{
        BookLook, CameraLook, ClockLook, Colors, Content, Gel, Glass,
        WeatherLook, Widget,
    };

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 3440,
        bottom: 1440,
    };

    fn monitor(
        name: &str,
        width: i32,
        height: i32,
        primary: bool,
    ) -> MonitorInfo<'_> {
        MonitorInfo {
            name,
            width,
            height,
            primary,
        }
    }

    #[test]
    fn checking_for_updates_can_be_turned_off() {
        assert!(parse("").unwrap().check_for_updates);
        let off = parse("check_for_updates = false").unwrap();
        assert!(!off.check_for_updates);
        assert!(parse("check_for_updates = \"no\"").is_err());
    }

    #[test]
    fn default_file_matches_built_in_defaults() {
        assert_eq!(parse(DEFAULT_CONFIG), Ok(Settings::default()));
    }

    #[test]
    fn empty_file_has_no_layouts() {
        let settings = parse("").unwrap();
        assert_eq!(settings.background, Background::Color(Rgb::BLACK));
        assert_eq!(settings.layouts, vec![]);
    }

    #[test]
    fn reads_a_two_monitor_layout() {
        let text = r##"
            background = "#102030"
            [[layout]]
            monitor = "3440x1440"
            size = 1.5
            [[layout.widget]]
            kind = "gpu"
            gpu = 2
            anchor = "top-left"
            x = 10
            y = 20
            size = 0.5
            [[layout]]
            monitor = "DISPLAY1"
        "##;
        let settings = parse(text).unwrap();
        assert_eq!(
            settings.background,
            Background::Color(Rgb {
                r: 0x10,
                g: 0x20,
                b: 0x30
            })
        );
        assert_eq!(
            settings.layouts[0],
            Layout {
                monitor: MonitorMatch::Resolution(3440, 1440),
                size: 1.5,
                widgets: vec![Placement {
                    widget: Widget::Gpu(1),
                    colors: Colors::default(),
                    anchor: Anchor::TopLeft,
                    offset: (10.0, 20.0),
                    size: 0.5,
                }],
                background: None,
                image: ImageChoice::Inherit,
                image_fit: None,
                image_zoom: None,
                image_offset: (0.0, 0.0),
            }
        );
        assert_eq!(
            settings.layouts[1].monitor,
            MonitorMatch::Name("DISPLAY1".into())
        );
    }

    #[test]
    fn reads_backgrounds_and_pictures() {
        let text = r##"
            background = "Transparent"
            image = 'pictures\sky.jpg'
            image_fit = "fit"
            [[layout]]
            monitor = "DISPLAY2"
            background = "#FFFFFF"
            image = 'C:\walls\city.png'
            image_fit = "centre"
            image_zoom = 1.25
            image_offset = [10, -4.5]
            [[layout]]
            monitor = "primary"
            image = ""
            [[layout]]
            monitor = "*"
        "##;
        let settings =
            parse(text).unwrap().with_base_dir(Path::new(r"C:\config"));
        let sky = PathBuf::from(r"C:\config\pictures\sky.jpg");
        assert_eq!(settings.background, Background::Transparent);
        assert_eq!(settings.image.as_deref(), Some(sky.as_path()));
        assert_eq!(settings.image_fit, Fit::Contain);
        let [second, primary, rest] = settings.layouts.as_slice() else {
            panic!("three layouts");
        };
        let white = Background::Color(Rgb {
            r: 255,
            g: 255,
            b: 255,
        });
        let own = settings.backdrop_for(Some(second));
        assert_eq!(own.background, white);
        assert_eq!(
            own.image,
            Some(Wallpaper {
                path: r"C:\walls\city.png".into(),
                fit: Fit::Center,
                zoom: Some(1.25),
                offset: (10.0, -4.5),
            })
        );
        let off = settings.backdrop_for(Some(primary));
        assert_eq!(off.background, Background::Transparent);
        assert_eq!(off.image, None);
        let inherited = Some(Wallpaper {
            path: sky,
            fit: Fit::Contain,
            zoom: None,
            offset: (0.0, 0.0),
        });
        assert_eq!(settings.backdrop_for(Some(rest)).image, inherited);
        assert_eq!(settings.backdrop_for(None).image, inherited);
    }

    #[test]
    fn reads_colours() {
        let text = r##"
            [youtube]
            tv = "jelly"
            plastic = "#FF3F7C"
            [panel]
            style = "west"
            wood = "ebony"
            [[layout]]
            [[layout.widget]]
            kind = "lamp"
            style = "jelly"
            plastic = "#102030"
            liquid = "#00FF00"
            light = "#FFFF00"
            [[layout.widget]]
            kind = "visualizer"
            style = "turntable"
            wood = "oak"
            [[layout.widget]]
            kind = "visualizer"
            style = "turntable"
        "##;
        let settings = parse(text).unwrap();
        let name = |look: Option<&crate::skin::Choice>| {
            look.map(|look| look.colors().name()).unwrap()
        };
        assert_eq!(name(settings.tv.as_ref()), "_pff3f7c");
        assert_eq!(name(settings.monitor.as_ref()), "_webony");
        let widgets = &settings.layouts[0].widgets;
        assert_eq!(widgets[0].colors.name(), "_p102030_q00ff00_lffff00");
        // One in oak and one as it comes are two players.
        assert_eq!(widgets[1].widget, Widget::Visualizer(1));
        assert_eq!(widgets[2].widget, Widget::Visualizer(2));
        assert_eq!(name(settings.players.first()), "_woak");
        let error = |widget: &str| {
            let text = format!("[[layout]]\n[[layout.widget]]\n{widget}");
            parse(&text).unwrap_err().0
        };
        let wrong = error("kind = \"cpu\"\nplastic = \"pink\"");
        assert!(wrong.contains("widget 1: plastic"), "{wrong}");
        let elsewhere = error("kind = \"panel\"\nwood = \"oak\"");
        assert!(elsewhere.contains("[panel]"), "{elsewhere}");
    }

    #[test]
    fn explains_mistakes() {
        let error = |text: &str| parse(text).unwrap_err().0;
        assert!(error("background = \"red\"").contains("background"));
        assert!(error("image_fit = \"tile\"").contains("image_fit"));
        assert_eq!(parse("image_fit = \"span\"").unwrap().image_fit, Fit::Span);
        let layout = |extra: &str| error(&format!("[[layout]]\n{extra}"));
        assert!(layout("image_zoom = 20").contains("image_zoom"));
        assert!(layout("image_offset = [1]").contains("image_offset"));
        assert!(
            error(
                "[[layout]]
background = \"clear\""
            )
            .contains("layout 1")
        );
        assert!(error("colour = 1").contains("colour"));
        assert!(
            error("[[layout]]\nmonitor = \"left one\"").contains("layout 1")
        );
        assert!(error("[[layout]]\nsize = 9").contains("size"));
        let widget = "[[layout]]\n[[layout.widget]]\nkind = \"cpu\"\n";
        assert!(error(&format!("{widget}size = 0")).contains("size"));
        let bad_kind = "[[layout]]\n[[layout.widget]]\nkind = \"toaster\"";
        assert!(error(bad_kind).contains("widget 1: unknown kind 'toaster'"));
        let no_number = "[[layout]]\n[[layout.widget]]\nkind = \"gpu\"";
        assert!(error(no_number).contains("gpu = 1"));
        let bad_anchor =
            "[[layout]]\n[[layout.widget]]\nkind = \"cpu\"\nanchor = \"up\"";
        assert!(error(bad_anchor).contains("anchor"));
    }

    #[test]
    fn reads_discord_settings() {
        let text = "[discord]
client_id = \"123\"
client_secret = \"s\"
                    friends = [\"9\"]";
        let discord = parse(text).unwrap().discord.unwrap();
        assert_eq!(discord.redirect_uri, "http://localhost");
        assert_eq!(discord.friends, ["9"]);
        assert!(discord.bot_token.is_none());
        let bad = "[discord]
client_id = \"abc\"
client_secret = \"s\"";
        assert!(parse(bad).unwrap_err().0.contains("client_id"));
    }

    #[test]
    fn middle_anchors_default_to_centred() {
        let text = "[[layout]]
[[layout.widget]]
kind = \"cpu\"
                    anchor = \"top\"
[[layout.widget]]
kind = \"cpu\"
                    anchor = \"center\"
x = 5";
        let widgets = &parse(text).unwrap().layouts[0].widgets;
        assert_eq!(widgets[0].offset, (0.0, 64.0));
        assert_eq!(widgets[1].offset, (5.0, 0.0));
    }

    #[test]
    fn reads_panel_parts() {
        let text = "[panel]\ncpu = false\ngpus = [1]\n";
        let parts = parse(text).unwrap().parts;
        assert!(!parts.cpu && parts.network && parts.ram);
        assert_eq!(parts.gpus, Some(vec![0]));
        assert!(parse("[panel]\ngpus = [0]\n").is_err());
        assert!(parse("[panel]\nfan = true\n").is_err());
    }

    #[test]
    fn reads_network_graph_seconds() {
        assert_eq!(parse("").unwrap().net_seconds, 30);
        let text = "[network]\nseconds = 60\n";
        assert_eq!(parse(text).unwrap().net_seconds, 60);
        assert!(parse("[network]\nseconds = 5\n").is_err());
        assert!(parse("[network]\nseconds = -30\n").is_err());
        assert!(parse("[network]\nseconds = 301\n").is_err());
    }

    #[test]
    fn first_matching_layout_wins() {
        let text = r#"
            [[layout]]
            monitor = "primary"
            size = 2
            [[layout]]
            monitor = "*"
        "#;
        let settings = parse(text).unwrap();
        let main = monitor(r"\\.\DISPLAY1", 3840, 2160, true);
        let upper = monitor(r"\\.\DISPLAY5", 3440, 1440, false);
        assert_eq!(settings.layout_for(&main).map(|l| l.size), Some(2.0));
        assert_eq!(settings.layout_for(&upper).map(|l| l.size), Some(1.0));
    }

    #[test]
    fn matches_by_name_and_resolution() {
        let upper = monitor(r"\\.\DISPLAY5", 3440, 1440, false);
        assert!(MonitorMatch::Name("display5".into()).matches(&upper));
        assert!(!MonitorMatch::Name("DISPLAY1".into()).matches(&upper));
        assert!(MonitorMatch::Resolution(3440, 1440).matches(&upper));
        assert!(!MonitorMatch::Primary.matches(&upper));
    }

    #[test]
    fn places_against_each_anchor() {
        let size = (400, 300);
        let offset = (64, 32);
        let place =
            |anchor: Anchor| anchor.place(MONITOR, size, offset, MONITOR);
        let at = |r: Rect| (r.left, r.top);
        assert_eq!(at(place(Anchor::TopLeft)), (64, 32));
        assert_eq!(
            at(place(Anchor::BottomRight)),
            (3440 - 64 - 400, 1440 - 32 - 300)
        );
        assert_eq!(at(place(Anchor::Center)), (1520 + 64, 570 + 32));
        assert_eq!(at(place(Anchor::Top)), (1520 + 64, 32));
        assert_eq!(at(place(Anchor::Left)), (64, 570 + 32));
    }

    #[test]
    fn keeps_widgets_on_the_monitor() {
        // Above the taskbar: the work area is 48 pixels shorter.
        let work = Rect {
            bottom: 1440 - 48,
            ..MONITOR
        };
        let r = Anchor::BottomRight.place(work, (400, 300), (0, 0), MONITOR);
        assert_eq!(r.bottom, 1392);
        // A big offset can't push it off the monitor.
        let r =
            Anchor::TopLeft.place(MONITOR, (400, 300), (5000, -50), MONITOR);
        assert_eq!((r.left, r.top), (3040, 0));
        // Too big to fit: pinned to the top-left.
        let r =
            Anchor::BottomRight.place(MONITOR, (4000, 2000), (0, 0), MONITOR);
        assert_eq!((r.left, r.top), (0, 0));
    }

    #[test]
    fn each_visualizer_has_its_style() {
        use crate::deck::{Controls, Stop, Wind};
        use crate::media::Works;

        let read = |usual: &str, styles: &[&str]| {
            let mut text = usual.to_owned();
            text.push_str("\n[[layout]]\n");
            for style in styles {
                text.push_str("[[layout.widget]]\nkind = \"visualizer\"\n");
                text.push_str(style);
                text.push('\n');
            }
            let settings = parse(&text).unwrap();
            let numbers: Vec<_> = settings.layouts[0]
                .widgets
                .iter()
                .map(|p| match p.widget {
                    Widget::Visualizer(look) => look,
                    _ => u8::MAX,
                })
                .collect();
            let names = settings.players.iter().map(|p| p.name().to_owned());
            (numbers, names.collect::<Vec<_>>())
        };
        let (deck, disc) = ("style = \"cassette\"", "style = \"turntable\"");
        let plain = "style = \"none\"";
        let (numbers, names) = read("", &[deck, "", disc, deck]);
        assert_eq!(numbers, [1, 0, 2, 1]);
        assert_eq!(names, ["cassette", "turntable"]);
        assert_eq!(parse("").unwrap().controls, Controls::default());
        let own = "[visualizer]\nwind = \"fast\"\nstop = \"close\"";
        let own = parse(own).unwrap().controls;
        assert_eq!((own.wind, own.stop), (Wind::Fast, Stop::Close));
        assert!(parse("[visualizer]\nstop = \"x\"").is_err());
        assert!(parse("[visualizer]\nwind = \"x\"").is_err());
        let works = |to: &str| {
            let text = format!("[visualizer]\nworks = \"{to}\"");
            parse(&text).map(|settings| settings.controls.works)
        };
        assert_eq!(works("playing").unwrap(), Works::Playing);
        assert_eq!(works("tv").unwrap(), Works::Tv);
        assert_eq!(works("app").unwrap(), Works::App);
        assert!(works("x").is_err());
        let usual = "[visualizer]\nstyle = \"turntable\"";
        let (numbers, names) = read(usual, &["", plain, deck]);
        assert_eq!(numbers, [1, 0, 2], "the usual one, unless it says");
        assert_eq!(names, ["turntable", "cassette"]);

        assert!(parse("[visualizer]\nstyle = \"a b\"").is_err());
        let widget = |rest: &str| {
            parse(&format!("[[layout]]\n[[layout.widget]]\n{rest}"))
        };
        assert!(widget("kind = \"visualizer\"\nstyle = \"a b\"").is_err());
        assert!(widget("kind = \"cpu\"\nstyle = \"cassette\"").is_err());
    }

    #[test]
    fn openers_can_be_books() {
        let settings = "[[layout]]\n[[layout.widget]]\nkind = \"settings\"\n\
                        style = \"book\"";
        assert_eq!(
            parse(settings).unwrap().layouts[0].widgets[0].widget,
            Widget::Settings(BookLook::Book)
        );
        let kind = |style: &str| {
            let text = "[[layout]]\n[[layout.widget]]\nkind = \"guides\"\n";
            let settings = parse(&(text.to_owned() + style))?;
            Ok::<_, super::ConfigError>(settings.layouts[0].widgets[0].widget)
        };
        let is = |style, look| kind(style) == Ok(Widget::Guides(look));
        assert!(is("", BookLook::Icon));
        assert!(is("style = \"none\"", BookLook::Icon));
        assert!(is("style = \"book\"", BookLook::Book));
        assert!(is("style = \"hologram\"", BookLook::Hologram));
        assert!(is("style = \"jelly\"", BookLook::Gel(Gel::Jelly)));
        assert!(is("style = \"deco\"", BookLook::Gel(Gel::Deco)));
        assert!(is("style = \"west\"", BookLook::Gel(Gel::West)));
        assert!(kind("style = \"cassette\"").is_err());
    }

    #[test]
    fn plain_widgets_can_be_on_a_pane() {
        let kind = |rest: &str| {
            let text = format!("[[layout]]\n[[layout.widget]]\n{rest}");
            parse(&text).map(|s| s.layouts[0].widgets[0].widget)
        };
        let pane = "style = \"hologram\"";
        for (name, content) in [
            ("cpu", Content::Cpu),
            ("network", Content::Network),
            ("gpus", Content::Gpus),
            ("info", Content::Info),
            ("discord", Content::Discord),
        ] {
            let name = format!("kind = \"{name}\"\n");
            let on = kind(&(name.clone() + pane));
            assert_eq!(on, Ok(Widget::Pane(content, Glass::Hologram)));
            for glass in Glass::all() {
                let style = format!("style = \"{}\"", glass.name());
                let on = kind(&(name.clone() + &style));
                assert_eq!(on, Ok(Widget::Pane(content, glass)));
            }
            let off = kind(&(name.clone() + "style = \"none\""));
            assert_eq!(off, Ok(content.widget()));
            assert!(kind(&(name + "style = \"book\"")).is_err());
        }
        let gpu = kind(&format!("kind = \"gpu\"\ngpu = 2\n{pane}"));
        let second = Widget::Pane(Content::Gpu(1), Glass::Hologram);
        assert_eq!(gpu, Ok(second));
        assert!(kind(&format!("kind = \"panel\"\n{pane}")).is_err());
        assert!(kind(&format!("kind = \"youtube\"\n{pane}")).is_err());
    }

    #[test]
    fn clocks_have_styles() {
        let kind = |style: &str| {
            let text = "[[layout]]\n[[layout.widget]]\nkind = \"clock\"\n";
            parse(&(text.to_owned() + style))
                .map(|s| s.layouts[0].widgets[0].widget)
        };
        assert_eq!(kind(""), Ok(Widget::Clock(ClockLook::Walnut)));
        let flip = Ok(Widget::Clock(ClockLook::Flip));
        assert_eq!(kind("style = \"flip\""), flip);
        assert!(kind("style = \"cuckoo\"").is_err());
    }

    #[test]
    fn reads_the_panels_style() {
        let style = |text: &str| parse(text).map(|s| s.monitor);
        assert_eq!(style("[panel]\ncpu = false"), Ok(None));
        let crt = crate::skin::Choice::named("crt");
        assert_eq!(style("[panel]\nstyle = \"crt\""), Ok(Some(crt)));
        assert!(style("[panel]\nstyle = \"\"").is_err());
    }

    #[test]
    fn reads_the_tv() {
        let tv = |text: &str| parse(text).map(|s| s.tv);
        let vintage = crate::tv::default_choice();
        assert_eq!(tv(""), Ok(Some(vintage.clone())), "on by default");
        assert_eq!(tv("[youtube]\ntv = \"vintage\""), Ok(Some(vintage)));
        assert_eq!(tv("[youtube]\ntv = \"none\""), Ok(None));
        assert!(tv("[youtube]\ntv = \"../x\"").is_err());
    }

    #[test]
    fn reads_the_hands_color() {
        let hand =
            |text: &str| parse(&format!("[youtube]\n{text}")).map(|s| s.hand);
        assert_eq!(hand(""), Ok(None));
        let color = Rgb::from_hex("8D5A3B");
        assert_eq!(hand("hand = \"#8D5A3B\""), Ok(color));
        assert!(hand("hand = \"brown\"").is_err());
    }

    #[test]
    fn numbers_each_tv_and_player() {
        let settings = parse(
            "[[layout]]\n\
             [[layout.widget]]\nkind = \"visualizer\"\nstyle = \"turntable\"\n\
             [[layout.widget]]\nkind = \"visualizer\"\n\
             [[layout.widget]]\nkind = \"youtube\"\n\
             [[layout.widget]]\nkind = \"visualizer\"\nstyle = \"turntable\"\n\
             [[layout.widget]]\nkind = \"camera\"\n\
             [[layout.widget]]\nkind = \"panel\"",
        )
        .unwrap();
        let mut numbered = super::Numbered::default();
        let widgets = ["A", "B"].map(|monitor| {
            let mut layout = settings.layouts[0].clone();
            numbered.number(&mut layout, monitor);
            layout.widgets.iter().map(|p| p.widget).collect::<Vec<_>>()
        });
        let is = |first, tv, second| {
            [
                Widget::Visualizer(first),
                Widget::Visualizer(0),
                Widget::Youtube(400, tv),
                Widget::Visualizer(second),
                Widget::Camera(CameraLook::Wall),
                Widget::Panel(tv),
            ]
        };
        assert_eq!(widgets, [is(1, 0, 2), is(3, 1, 4)]);
        assert_eq!(numbered.tvs, ["A", "B"]);
        assert_eq!(numbered.panels, ["A", "B"]);
        let pairs = [0, 0, 1, 1].map(|tv| (1, Some(tv)));
        assert_eq!(numbered.players, pairs);
    }

    #[test]
    fn reads_the_weather() {
        use crate::weather::{Place, Units};
        let settings = parse(
            "[weather]\nplace = \"Leeds\"\nlatitude = 53.8\n\
             longitude = -1.55\nunits = \"celsius\"\n\
             [[layout]]\n[[layout.widget]]\nkind = \"weather\"\n\
             style = \"hologram\"",
        )
        .unwrap();
        let place = Place::At("Leeds".to_owned(), 53.8, -1.55);
        assert_eq!(settings.weather.place, place);
        assert_eq!(settings.weather.units, Some(Units::Celsius));
        let widget = settings.layouts[0].widgets[0].widget;
        let pane = WeatherLook::Pane(Glass::Hologram);
        assert_eq!(widget, Widget::Weather(pane));
        for bad in [
            "place = \"Leeds\"",
            "latitude = 53.8\nlongitude = -1.55",
            "place = \"\"\nlatitude = 1.0\nlongitude = 1.0",
            "place = \"X\"\nlatitude = 91.0\nlongitude = 1.0",
            "place = \"X\"\nlatitude = nan\nlongitude = 1.0",
            "units = \"kelvin\"",
        ] {
            assert!(parse(&format!("[weather]\n{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_the_youtube_widget() {
        let widget = |extra: &str| {
            parse(&format!(
                "[[layout]]\n[[layout.widget]]\nkind = \"youtube\"\n{extra}"
            ))
            .map(|s| s.layouts[0].widgets[0].widget)
        };
        assert_eq!(widget(""), Ok(Widget::Youtube(400, 0)));
        assert_eq!(widget("width = 800"), Ok(Widget::Youtube(800, 0)));
        assert!(widget("width = 100").is_err(), "too small for YouTube");
        assert!(widget("gpu = 1").is_err());
        let cpu = "[[layout]]\n[[layout.widget]]\nkind = \"cpu\"\nwidth = 400";
        assert!(parse(cpu).is_err(), "only youtube has a width");

        let link = |link: &str| {
            parse(&format!("[youtube]\nlink = \"{link}\""))
                .map(|s| s.lineup.link.map(|l| l.to_string()))
        };
        assert_eq!(
            link("https://youtu.be/abc"),
            Ok(Some("https://www.youtube.com/watch?v=abc".to_owned()))
        );
        assert_eq!(link(""), Ok(None));
        assert!(link("https://example.com/").is_ok(), "any website");
        assert!(link("example").is_err());
    }

    #[test]
    fn reads_the_channels() {
        let names = |text: &str| {
            parse(text).map(|s| {
                let names = s.lineup.channels.into_iter().map(|c| c.name);
                names.collect::<Vec<_>>()
            })
        };
        let text = "[[channel]]\nname = \"News\"\n\
                    link = \"https://tv.youtube.com/live\"\n\
                    [[channel]]\nlink = \"https://kick.com/someone\"";
        assert_eq!(names(text).unwrap(), ["News", "someone"]);
        assert!(names("[[channel]]\nname = \"No link\"").is_err());
        let bad = format!("{text}\n[[channel]]\nlink = \"nope\"");
        assert!(names(&bad).unwrap_err().0.starts_with("channel 3: link"));
        let long = "x".repeat(41);
        let long =
            format!("[[channel]]\nname = \"{long}\"\nlink = \"kick.com/a\"");
        assert!(names(&long).is_err());
    }

    #[test]
    fn numbers_the_things_on_the_desk_by_monitor() {
        let text = "[[layout]]\nmonitor = \"*\"\n\
            [[layout.widget]]\nkind = \"lamp\"\n\
            [[layout.widget]]\nkind = \"books\"\nstyle = \"pile\"\n\
            [[layout.widget]]\nkind = \"lamp\"\nstyle = \"ring\"\n";
        let settings = parse(text).unwrap();
        let mut numbered = super::Numbered::default();
        for monitor in ["A", "B"] {
            let mut layout = settings.layouts[0].clone();
            numbered.number(&mut layout, monitor);
        }
        let places = [
            "A lamp", "A books", "A lamp 2", "B lamp", "B books", "B lamp 2",
        ];
        assert_eq!(numbered.props, places);
        let wrong = text.replace("ring", "lava");
        assert!(parse(&wrong).unwrap_err().0.contains("terrarium"));
    }
}
