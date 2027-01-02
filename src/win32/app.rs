//! The main loop: a hidden controller window owns one surface per
//! monitor, checks on them every few seconds, and rebuilds them when
//! Explorer restarts, the displays change, the PC wakes up or the config
//! file is saved.

mod looks;
mod pace;
mod tvs;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::{
    HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GA_ROOT, GW_HWNDNEXT, GetAncestor, GetMessageW, GetWindow,
    IsWindow, KillTimer, MSG, PBT_APMRESUMEAUTOMATIC, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SPI_SETWORKAREA,
    SW_SHOWNORMAL, SetTimer, TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_LBUTTONUP, WM_POWERBROADCAST, WM_RBUTTONUP,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP,
    WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR, w};

use super::audio::AudioTap;
use super::cover::{self, Watch};
use super::desktop::{self, DesktopHost, Layout};
use super::discord::{BotSettings, DiscordLink};
use super::guide::{self, InHand, Notify};
use super::images::ImageFetcher;
use super::layer;
use super::media::MediaWatcher;
use super::mouse::{self, Messages, MouseHook};
use super::note::{self, Note};
use super::player::{Player, open_window};
use super::scratch::Scratch;
use super::search;
use super::sensors::Sensors;
use super::startup;
use super::surface::{self, Surface};
use super::tray::{self, Choice, Offer, Tray};
use super::update::{self, Checker, Installer};
use super::usage::{self, CpuMeter};
use super::weather::Fetcher;
use super::{class_name, clipboard, monitors, struct_size};
use crate::args::Options;
use crate::backdrop::{self, Backdrop, Background, Screen};
use crate::color::Rgb;
use crate::config::{self, DiscordSettings, MonitorInfo, Numbered, Settings};
use crate::deck::Button;
use crate::discord::session::Credentials;
use crate::geometry::{Point, Rect};
use crate::log;
use crate::media::{AppCommand, AppState, Target};
use crate::pace::{GLIDE_MS, Governor, Level};
use crate::player::{self, Command, Report, Role};
use crate::source::{self, Follow, Lineup, Place, Source};
use crate::tv::Spec;
use crate::update::Version;
use crate::weather::{self, Weather};
use crate::widgets::{
    Action, Books, Dashboard, Hold, KeptProps, KeptScreens, Knob, Press,
    Pressed, Prop, Turn, Widget,
};
use looks::{
    apply_panel_settings, apply_prop_settings, apply_visualizer_settings,
    apply_youtube_settings,
};
use pace::{
    apply_level, apply_performance_settings, check_cover, check_memory,
    check_pace, current_level, current_level_of, on_flow_frame, on_frame,
    start_frames,
};
use tvs::{
    after_turn, on_guide, on_player_end, on_player_report, on_power_frame,
    on_remote, on_search, on_tuning_frame, on_youtube_click, place_players,
    player_at, send_volume, start_power_frames, start_tuning_frames, tell_app,
    tell_player, turn_knob, youtube_spot_at,
};

/// Window class of the hidden controller window. Also how `--quit` and
/// the single-instance check find a running copy.
const CONTROLLER_CLASS: PCWSTR = w!("WallflexController");

/// Timer that checks the surfaces are still in place.
const HEALTH_TIMER: usize = 1;
/// How often the health check runs, in milliseconds.
const HEALTH_INTERVAL_MS: u32 = 5_000;
/// One-shot timer that rebuilds the surfaces.
const REBUILD_TIMER: usize = 2;
/// Wait after a display change before rebuilding, in milliseconds, so a
/// burst of changes causes one rebuild.
const DISPLAY_SETTLE_MS: u32 = 1_000;
/// Wait after Explorer restarts before rebuilding, in milliseconds,
/// while it recreates the desktop.
const EXPLORER_SETTLE_MS: u32 = 2_000;
/// Timer that takes a sensor reading, refreshes the widgets and checks
/// the config file for changes.
const SENSOR_TIMER: usize = 3;
/// Milliseconds per full reading (GPUs, RAM, SSDs, config check, pace
/// check): once a second. Sensor ticks between them read only the CPU
/// and network; how often they come depends on the performance level.
const FULL_READING_MS: u32 = 1_000;
/// Wallflex's memory budget (private bytes). Over it, pictures are
/// dropped and the working set trimmed.
const MEMORY_BUDGET: u64 = 120 * 1024 * 1024;
/// Timer for the frames of a glide to a new reading; runs only while
/// the bars and rings are moving.
const FRAME_TIMER: usize = 4;

/// Timer for visualizer frames; runs only while sound plays or the bars
/// are still falling.
const VISUALIZER_TIMER: usize = 5;
/// Timer id for checking, while asleep, whether a widget is visible
/// again.
const WAKE_TIMER: usize = 6;
/// How often to check that, in milliseconds.
const WAKE_CHECK_MS: u32 = 1_000;
/// Timer for the frames of the TV turning on or off.
const POWER_TIMER: usize = 7;
/// Timer for the frames of the TV's dials gliding and a new channel's
/// logo; runs only while one is.
const TUNING_TIMER: usize = 8;
/// Timer for the frames of the lava lamps; runs only while one that's on
/// can be seen.
const FLOW_TIMER: usize = 10;
/// The one-shot timer after a work area change.
const WORK_AREA_TIMER: usize = 9;
/// How long after one to look: the guides reader takes its strip just
/// before moving there, and only then can it be told from other bars.
const WORK_AREA_MS: u32 = 300;

/// Health checks to skip after a failed attempt, so a desktop that won't
/// split is asked again every 30 seconds rather than every 5.
const RETRY_SKIP_TICKS: u32 = 5;

/// Posted by the Discord thread when it has a new view.
const WM_DISCORD: u32 = WM_APP + 1;
/// Posted by the mouse hook when the desktop was clicked.
const WM_DESKTOP_CLICK: u32 = WM_APP + 2;
/// Posted by the mouse hook when the button goes down on a player's button
/// that shows it, and when it's let go.
const WM_KEY_PRESS: u32 = WM_APP + 18;
/// See [`WM_KEY_PRESS`].
const WM_KEY_LIFT: u32 = WM_APP + 19;
/// Posted by the image thread when a picture is ready.
const WM_IMAGES: u32 = WM_APP + 3;
/// Sent by the tray icon when it's clicked.
const WM_TRAY: u32 = WM_APP + 4;
/// Posted by the mouse hook when the pointer moves over (or off) a
/// widget with hover highlights.
const WM_DESKTOP_HOVER: u32 = WM_APP + 5;
/// Posted by the audio thread when sound starts after silence.
const WM_AUDIO: u32 = WM_APP + 6;
/// Posted by the media thread when what's playing changes.
const WM_MEDIA: u32 = WM_APP + 7;
/// Posted when the video player ends.
const WM_PLAYER: u32 = WM_APP + 8;
/// Posted by the mouse hook when the wheel turns over a widget.
const WM_DESKTOP_WHEEL: u32 = WM_APP + 9;
/// Posted when the video player has something to tell.
const WM_PLAYER_REPORT: u32 = WM_APP + 10;
/// Posted when something was typed in the search box.
const WM_SEARCH: u32 = WM_APP + 11;
/// Posted by the mouse hook when a dial that was dragged is let go.
const WM_DIAL_RELEASE: u32 = WM_APP + 12;
/// Posted when a window came to the front, was moved or was minimised.
const WM_WINDOWS: u32 = WM_APP + 13;
/// Posted when a channel is picked in the channel guide.
const WM_GUIDE: u32 = WM_APP + 14;
/// Posted when a button of a TV's remote is pressed.
const WM_REMOTE: u32 = WM_APP + 17;
/// The forecast is here, or why not.
const WM_WEATHER: u32 = WM_APP + 15;
/// Posted when a note has been written.
const WM_NOTE: u32 = WM_APP + 16;
/// Posted when the newer version's setup runs, or why it doesn't.
const WM_INSTALL: u32 = WM_APP + 20;
/// How long every widget is covered before Wallflex sleeps.
const SLEEP_AFTER: Duration = Duration::from_secs(10);
/// How long a program fills the screen before it counts as a game.
const GAME_AFTER: Duration = Duration::from_millis(1_500);
/// The log's file name, next to the config.
const LOG_FILE: &str = "wallflex.log";
/// The optional settings app, installed next to this exe.
const SETTINGS_APP: &str = "wallflex-settings.exe";
/// The guides reader, next to this exe.
const READER_APP: &str = "wallflex-reader.exe";
/// `ShellExecuteW` results above this mean success.
const SHELL_EXECUTE_OK: usize = 32;
/// Top-level desktop windows: a click on one of these reached the
/// desktop rather than an app.
const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];
/// File the Discord sign-in token is kept in, next to the config.
const DISCORD_TOKEN_FILE: &str = "discord-token.json";
/// File the TV's link and volume are kept in, next to the config.
const YOUTUBE_FILE: &str = "youtube.json";
/// How the things on the desk and shelf were left, next to the config.
const PROPS_FILE: &str = "props.json";
/// Which panels' monitors are off, next to the config.
const PANELS_FILE: &str = "panels.json";
/// Shown when the clipboard doesn't hold a link to play.
const NOT_A_LINK: &str = "NO VIDEO LINK ON THE CLIPBOARD";
/// Shown when a TV is to play the camera while that's off.
const CAMERA_OFF: &str = "TURN ON THE SECURITY CAMERA";
/// Shown when a TV is to mirror another and there's none that's on.
const NO_MIRROR: &str = "NO TV TO MIRROR IS ON";
/// Shown when the player can't be started.
const NO_PLAYER: &str = "THE PLAYER DIDN'T START (SEE THE LOG)";

/// Options for this run, set once at startup.
static OPTIONS: OnceLock<Options> = OnceLock::new();
/// The controller window's handle as an address, for the Ctrl+C handler
/// (which runs on another thread). 0 when not running.
static CONTROLLER: AtomicUsize = AtomicUsize::new(0);
/// Message id Explorer broadcasts when it (re)starts.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// Whether Wallflex is asleep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sleep {
    /// Running as usual.
    #[default]
    Awake,
    /// Other windows cover every widget, so sensors, sound and frames
    /// are stopped.
    Asleep,
}

/// What the controller owns. Lives on the UI thread only.
#[derive(Default)]
struct State {
    /// Where the surfaces are, when they exist.
    host: Option<DesktopHost>,
    /// One per monitor.
    surfaces: Vec<Surface>,
    /// Health checks to skip before retrying after a failure.
    skip_ticks: u32,
    /// A rebuild is already scheduled, so nothing else asks for one.
    rebuild_pending: bool,
    /// Sensor sources; `None` until `run` starts.
    sensors: Option<Sensors>,
    /// What the widgets show.
    dashboard: Dashboard,
    /// The current settings.
    settings: Settings,
    /// The config file, if there is one to watch.
    config: Option<ConfigFile>,
    /// The running Discord session, if Discord is set up.
    discord: Option<DiscordLink>,
    /// The settings it was started with.
    discord_settings: Option<DiscordSettings>,
    /// Where the Discord token is kept.
    token_path: Option<PathBuf>,
    /// The mouse hook, while a clickable widget may be showing.
    mouse_hook: Option<MouseHook>,
    /// Downloads pictures, started with the Discord session.
    images: Option<ImageFetcher>,
    /// The tray icon.
    tray: Option<Tray>,
    /// When the last glide frame (or the reading that started it) was.
    last_frame: Option<Instant>,
    /// Sensor ticks so far, to know which are full readings.
    sensor_ticks: u32,
    /// The audio capture, while something shown moves with the sound.
    audio: Option<AudioTap>,
    /// What's playing, watched while a layout has a visualizer.
    media: Option<MediaWatcher>,
    /// Gets the forecast, while something shows it.
    weather: Fetcher,
    /// Knows whether a newer Wallflex is out.
    updates: Checker,
    /// Installs it when asked to.
    installer: Installer,
    /// When the last visualizer frame was (for a scrolling title).
    visualizer_frame: Option<Instant>,
    /// Reused buffer for the latest samples.
    samples: Vec<f32>,
    /// The visualizer timer is running.
    visualizer_running: bool,
    /// Nothing that moves with the sound can be seen, or a game is
    /// being played, so the visualizer rests.
    sound_rests: bool,
    /// Whether to do less.
    quiet: Quiet,
    /// Tells when windows come and go.
    watch: Option<Watch>,
    /// Whether everything is stopped while the widgets are hidden.
    sleep: Sleep,
    /// Picks how smoothly to animate.
    governor: Option<Governor>,
    /// Wallflex's own CPU use.
    cpu_meter: CpuMeter,
    /// The video players, one for each TV that has something open.
    players: Vec<Player>,
    /// The TVs being turned on or off.
    power: PowerSwitch,
    /// The last frame of the TV's dials gliding or a logo showing, while
    /// one is.
    tuning_frame: Cell<Option<Instant>>,
    /// The last frame of the lava lamps, while they flow.
    flow_frame: Option<Instant>,
    /// The dial or record being dragged.
    held: Option<Held>,
    /// The sound of the record being scratched, while one is.
    scratch: Option<Scratch>,
    /// Which `YouTube` widget the search box is for.
    search_spot: usize,
    /// The config's link and channels last applied; `None`: not yet.
    lineup_applied: Option<Lineup>,
}

/// Reasons to do less.
#[derive(Default)]
struct Quiet {
    /// A game is being played.
    game: bool,
    /// Since when a game has filled the screen, while one does.
    game_since: Option<Instant>,
    /// Since when no widget can be seen, while none can.
    hidden_since: Option<Instant>,
}

/// The TVs being turned on or off.
#[derive(Default)]
struct PowerSwitch {
    /// The players that are closing, by process id, and the numbers of the
    /// TVs that go off once they have: they cover the screens.
    closing: Vec<(usize, usize)>,
    /// The last frame of one turning on or off.
    frame: Option<Instant>,
}

/// A dial or record held with the mouse.
#[derive(Clone, Copy)]
struct Held {
    /// Its middle, in desktop pixels.
    middle: Point,
    /// The number of the TV it works.
    tv: usize,
    /// It's a record that works the music app instead.
    app: bool,
}

/// The config file and when it was last loaded.
struct ConfigFile {
    /// Where it is.
    path: PathBuf,
    /// Its modification time when last loaded.
    modified: Option<SystemTime>,
    /// The files of the styles people made, when last loaded.
    styles: crate::widgets::StyleFiles,
}

impl ConfigFile {
    /// The file's current modification time, if it exists.
    fn modified_now(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok()
    }

    /// The folder it's in, where pictures and styles are found.
    fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(&self.path)
    }

    /// Loads the file if it or a style changed since the last load. Returns the new
    /// settings, or `None` if it didn't change or has a problem (which
    /// is logged; the old settings stay).
    fn reload_if_changed(&mut self) -> Option<Settings> {
        let now = self.modified_now();
        let styles = crate::widgets::style_stamps(self.folder());
        if now == self.modified && styles == self.styles {
            return None;
        }
        self.modified = now;
        self.styles = styles;
        crate::widgets::load_styles(self.folder());
        self.load()
    }

    /// Reads and parses the file, logging any problem.
    fn load(&self) -> Option<Settings> {
        let path = self.path.display();
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) => {
                log!("can't read {path}: {error}; keeping the settings");
                return None;
            }
        };
        match config::parse(&text) {
            Ok(settings) => {
                log!("loaded settings from {path}");
                Some(settings.with_base_dir(self.folder()))
            }
            Err(error) => {
                log!(
                    "{path} has a problem, so the previous settings stay:
{error}"
                );
                None
            }
        }
    }
}

thread_local! {
    /// The controller's state.
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Why Wallflex couldn't run.
#[derive(Debug)]
pub enum AppError {
    /// Another copy is already running.
    AlreadyRunning,
    /// A Win32 call failed.
    Windows(windows::core::Error),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => write!(f, "Wallflex is already running"),
            Self::Windows(error) => write!(f, "Windows error: {error}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<windows::core::Error> for AppError {
    fn from(error: windows::core::Error) -> Self {
        Self::Windows(error)
    }
}

/// Health of the surfaces, from [`check`].
enum Health {
    /// Everything in place.
    Good,
    /// Surfaces exist but something got above them.
    WrongOrder,
    /// Surfaces or the host are gone; rebuild.
    Broken,
}

/// Runs until `--quit`, Ctrl+C or the window is closed.
///
/// # Errors
///
/// [`AppError::AlreadyRunning`] if another copy is running, or the Win32
/// error that stopped startup or the message loop.
/// `config_path` is the settings file to load and watch; without one the
/// built-in defaults are used.
pub fn run(
    options: Options,
    config_path: Option<PathBuf>,
) -> Result<(), AppError> {
    if find_controller().is_some() {
        return Err(AppError::AlreadyRunning);
    }
    // Only fails if already set, which can't happen before this point.
    let _ = OPTIONS.set(options);

    let instance = module_instance()?;
    register_controller_class(instance)?;
    surface::register_class(instance)?;
    layer::register_class(instance)?;

    // SAFETY: the string is a valid null-terminated constant.
    let taskbar = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    TASKBAR_CREATED.store(taskbar, Ordering::Relaxed);

    // A hidden top-level window: it never shows, but it receives the
    // broadcasts (Explorer restart, display change, resume) we act on.
    // SAFETY: the class is registered and the strings are constants.
    let controller = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CONTROLLER_CLASS,
            w!("Wallflex"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }?;
    CONTROLLER.store(controller.0.expose_provenance(), Ordering::Release);

    // SAFETY: the handler is a plain function that only posts a message.
    // Without a console (release builds) this fails harmlessly.
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_console_ctrl), true) };

    let token_path = config_path
        .as_ref()
        .and_then(|p| p.parent())
        .map(|dir| dir.join(DISCORD_TOKEN_FILE));
    let mut config = config_path.map(|path| ConfigFile {
        path,
        modified: None,
        styles: crate::widgets::StyleFiles::new(),
    });
    let settings = config
        .as_mut()
        .and_then(ConfigFile::reload_if_changed)
        .unwrap_or_default();
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.sensors = Some(Sensors::new());
            state.governor = Some(Governor::new(settings.performance));
            state.settings = settings;
            state.config = config;
            state.token_path = token_path;
            state.tray = Tray::add(controller, WM_TRAY);
            state.watch = Watch::start(controller, WM_WINDOWS);
        }
    });
    let _ = on_sensor_tick();

    rebuild();
    let level = current_level();
    apply_level(controller, level);
    // SAFETY: our own window; no callback, so WM_TIMER is posted.
    if unsafe {
        SetTimer(Some(controller), SENSOR_TIMER, level.sensor_ms(), None)
    } == 0
    {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: as above.
    if unsafe {
        SetTimer(Some(controller), HEALTH_TIMER, HEALTH_INTERVAL_MS, None)
    } == 0
    {
        return Err(windows::core::Error::from_thread().into());
    }

    let result = message_loop();
    CONTROLLER.store(0, Ordering::Release);
    result
}

/// Asks a running copy to quit. Returns whether one was found.
pub fn request_quit() -> bool {
    find_controller().is_some_and(post_close)
}

/// Describes the desktop windows, for `--diagnose`.
pub fn diagnose() -> String {
    desktop::describe()
}

/// Paints the surface whose window is `hwnd`. Returns whether it was
/// painted: not while it's being created or during a rebuild (the default
/// handler then just validates it).
pub(super) fn paint_surface(hwnd: HWND) -> bool {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        let State {
            surfaces,
            dashboard,
            ..
        } = &mut *state;
        let found = surfaces.iter_mut().find(|s| s.hwnd() == hwnd);
        let painted = found.map(|surface| surface.paint(dashboard)).is_some();
        if painted {
            let zones =
                surfaces.iter().flat_map(Surface::hover_zones).collect();
            let holds = surfaces.iter().flat_map(Surface::holds);
            let holds = holds.map(|(_, grip)| grip).collect();
            let springs = surfaces.iter().flat_map(|s| s.springs(dashboard));
            mouse::set_zones(zones, holds, springs.collect());
        }
        painted
    })
}

/// Pumps messages until `WM_QUIT`.
fn message_loop() -> Result<(), AppError> {
    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` is a valid place for the call to write to.
        let status = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        match status.0 {
            0 => return Ok(()),
            -1 => return Err(windows::core::Error::from_thread().into()),
            // Enter or Esc in the search box.
            _ if search::is_key(&msg) || note::is_key(&msg) => {}
            _ => {
                // SAFETY: `msg` was just filled by GetMessageW. Both
                // results are informational, not errors.
                unsafe {
                    let _ = TranslateMessage(&raw const msg);
                    let _ = DispatchMessageW(&raw const msg);
                }
            }
        }
    }
}

/// This exe's module handle.
fn module_instance() -> windows::core::Result<HINSTANCE> {
    // SAFETY: `None` asks for the current exe, which is always loaded.
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    Ok(module.into())
}

/// Registers the controller window class.
fn register_controller_class(instance: HINSTANCE) -> windows::core::Result<()> {
    let class = WNDCLASSEXW {
        cbSize: struct_size::<WNDCLASSEXW>(),
        lpfnWndProc: Some(controller_proc),
        hInstance: instance,
        lpszClassName: CONTROLLER_CLASS,
        ..Default::default()
    };
    // SAFETY: `class` is fully initialised and its strings are constants.
    if unsafe { RegisterClassExW(&raw const class) } == 0 {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// A running copy's controller window, if any.
fn find_controller() -> Option<HWND> {
    // SAFETY: both strings are valid null-terminated constants.
    unsafe { FindWindowW(CONTROLLER_CLASS, PCWSTR::null()) }.ok()
}

/// Posts `WM_CLOSE` to `hwnd`. Returns whether it was posted.
fn post_close(hwnd: HWND) -> bool {
    // SAFETY: posting is safe from any thread; plain values only.
    unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// Ctrl+C / console close: ask the UI thread to shut down cleanly.
unsafe extern "system" fn on_console_ctrl(_kind: u32) -> BOOL {
    let address = CONTROLLER.load(Ordering::Acquire);
    if address != 0 {
        let _posted =
            post_close(HWND(std::ptr::with_exposed_provenance_mut(address)));
    }
    true.into()
}

/// Wallflex is closing: stops everything it runs.
fn on_destroy() {
    note::close();
    drop(take_surfaces());
    stop_discord();
    let threads = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        state.tray = None;
        state.mouse_hook = None;
        state.watch = None;
        state.players.clear();
        Some((state.audio.take(), state.media.take()))
    });
    // Left to the thread-local's own drop, they'd be waited for
    // after Windows has killed them, which panics.
    drop(threads);
}

/// Window procedure for the controller.
unsafe extern "system" fn controller_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            on_timer(hwnd, wparam.0);
            return LRESULT(0);
        }
        WM_DISPLAYCHANGE => {
            schedule_rebuild(hwnd, DISPLAY_SETTLE_MS);
            return LRESULT(0);
        }
        WM_SETTINGCHANGE => {
            if u32::try_from(wparam.0) == Ok(SPI_SETWORKAREA.0) {
                schedule_work_area_change(hwnd);
            }
            return LRESULT(0);
        }
        WM_POWERBROADCAST => {
            if u32::try_from(wparam.0) == Ok(PBT_APMRESUMEAUTOMATIC) {
                schedule_rebuild(hwnd, DISPLAY_SETTLE_MS);
            }
            return LRESULT(1);
        }
        WM_CLOSE => {
            // SAFETY: our own window, on its own thread. On failure the
            // loop keeps running, which is the only sane fallback.
            let _ = unsafe { DestroyWindow(hwnd) };
            return LRESULT(0);
        }
        WM_DESTROY => {
            on_destroy();
            // SAFETY: plain value; ends the message loop.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ if on_own_message(hwnd, msg, wparam, lparam) => return LRESULT(0),
        _ => {}
    }
    let taskbar_created = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar_created != 0 && msg == taskbar_created {
        on_explorer_restart(hwnd);
        return LRESULT(0);
    }
    // SAFETY: forwards the message unchanged, as Win32 requires.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Handles the messages Wallflex's own threads and windows post. False if
/// `msg` isn't one of them.
fn on_own_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> bool {
    match msg {
        WM_DISCORD => {
            on_discord_update();
        }
        WM_TRAY => {
            on_tray(hwnd, lparam);
        }
        WM_IMAGES => {
            on_images_ready();
        }
        WM_DESKTOP_CLICK => {
            if let Some(point) = mouse::take_click() {
                on_desktop_click(point);
            }
        }
        WM_KEY_PRESS => {
            if let Some(point) = mouse::take_press() {
                on_key_press(point);
            }
        }
        WM_KEY_LIFT => {
            on_key_lift();
        }
        WM_AUDIO => {
            start_visualizer(hwnd);
        }
        WM_MEDIA => {
            on_media_change();
        }
        WM_WEATHER => {
            on_weather();
        }
        WM_INSTALL => {
            on_install();
        }
        WM_NOTE => {
            on_note();
        }
        WM_PLAYER => {
            on_player_end(wparam.0);
        }
        WM_PLAYER_REPORT => {
            on_player_report(wparam.0);
        }
        WM_WINDOWS => {
            cover::seen();
            check_cover(hwnd);
        }
        WM_SEARCH => {
            on_search();
        }
        WM_GUIDE => {
            on_guide(wparam.0, lparam.0.cast_unsigned());
        }
        WM_REMOTE => {
            on_remote(wparam.0, lparam.0.cast_unsigned());
        }
        WM_DESKTOP_HOVER => {
            on_desktop_hover();
        }
        WM_DIAL_RELEASE => {
            on_release();
        }
        WM_DESKTOP_WHEEL => {
            if let Some((notches, point)) = mouse::take_wheel() {
                on_desktop_wheel(notches, point);
            }
        }
        _ => return false,
    }
    true
}

/// Handles both timers.
fn on_timer(hwnd: HWND, timer: usize) {
    match timer {
        REBUILD_TIMER => {
            // SAFETY: our own timer; failure only means it was already
            // gone.
            let _ = unsafe { KillTimer(Some(hwnd), REBUILD_TIMER) };
            set_rebuild_pending(false);
            rebuild();
        }
        HEALTH_TIMER => {
            on_health_tick(hwnd);
            check_memory();
        }
        SENSOR_TIMER => {
            let (reload, full) = on_sensor_tick();
            start_frames(hwnd);
            if full {
                check_pace(hwnd);
                check_cover(hwnd);
            }
            if reload {
                rebuild();
            }
        }
        FRAME_TIMER => on_frame(hwnd),
        VISUALIZER_TIMER => on_visualizer_frame(hwnd),
        WAKE_TIMER => check_cover(hwnd),
        WORK_AREA_TIMER => {
            // SAFETY: our own timer; failure only means it was already
            // gone.
            let _ = unsafe { KillTimer(Some(hwnd), WORK_AREA_TIMER) };
            on_work_area_change(hwnd);
        }
        POWER_TIMER => on_power_frame(hwnd),
        TUNING_TIMER => on_tuning_frame(hwnd),
        FLOW_TIMER => on_flow_frame(hwnd),
        _ => {}
    }
}

/// (Re)starts the one-shot rebuild timer. Every rebuild goes through it,
/// so requests that arrive close together cause a single rebuild.
fn schedule_rebuild(hwnd: HWND, delay_ms: u32) {
    set_rebuild_pending(true);
    // SAFETY: our own window; re-arming an existing id resets it.
    if unsafe { SetTimer(Some(hwnd), REBUILD_TIMER, delay_ms, None) } == 0 {
        // Let the next health check try again.
        set_rebuild_pending(false);
    }
}

/// Has [`on_work_area_change`] called in a moment.
fn schedule_work_area_change(hwnd: HWND) {
    // SAFETY: our own window; a missed timer only leaves the widgets where
    // they are until the next change.
    unsafe { SetTimer(Some(hwnd), WORK_AREA_TIMER, WORK_AREA_MS, None) };
}

/// A monitor's work area changed (an app bar docked or left, or the
/// taskbar moved): moves the widgets to fit,
/// without a rebuild. If the monitors themselves changed, rebuilds.
fn on_work_area_change(hwnd: HWND) {
    let monitors = monitors::list();
    let matched = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        let state = &mut *state;
        let mut matched = true;
        for surface in &mut state.surfaces {
            match monitors.iter().find(|m| m.rect == surface.monitor()) {
                Some(monitor) => {
                    surface.set_work_area(monitor.work, &state.dashboard);
                }
                None => matched = false,
            }
        }
        if matched {
            place_players(state, Some);
        }
        matched
    });
    if !matched {
        schedule_rebuild(hwnd, DISPLAY_SETTLE_MS);
    }
}

/// Records whether a rebuild is scheduled.
fn set_rebuild_pending(pending: bool) {
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.rebuild_pending = pending;
        }
    });
}

/// Explorer restarted. Puts the tray icon back, and rebuilds unless a
/// rebuild is already scheduled or a health check has already put the
/// surfaces back.
fn on_explorer_restart(hwnd: HWND) {
    STATE.with(|state| {
        if let Ok(state) = state.try_borrow()
            && let Some(tray) = &state.tray
        {
            tray.show();
        }
    });
    let settled = STATE.with(|state| {
        state.try_borrow().is_ok_and(|state| {
            state.rebuild_pending
                || state.host.is_some_and(|host| {
                    matches!(check(&host, &state.surfaces, false), Health::Good)
                })
        })
    });
    if !settled {
        schedule_rebuild(hwnd, EXPLORER_SETTLE_MS);
    }
}

/// Checks the surfaces, then repairs them or schedules a rebuild.
fn on_health_tick(hwnd: HWND) {
    let verdict = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        if state.rebuild_pending {
            return None;
        }
        match state.host {
            Some(host) => {
                let playing = !state.players.is_empty();
                Some(check(&host, &state.surfaces, playing))
            }
            None if state.skip_ticks > 0 => {
                state.skip_ticks = state.skip_ticks.saturating_sub(1);
                Some(Health::Good)
            }
            None => Some(Health::Broken),
        }
    });
    match verdict {
        // Waiting lets Explorer finish starting if that's what broke them.
        Some(Health::Broken) => schedule_rebuild(hwnd, EXPLORER_SETTLE_MS),
        Some(Health::WrongOrder) => restore_order(),
        Some(Health::Good) | None => {}
    }
}

/// Starts or stops listening to the sound to suit what's shown.
fn apply_audio_settings() {
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            set_audio(&mut state);
        }
    });
}

/// Listens to the sound while a layout has something that moves with it
/// (the visualizer, or a TV with bars that's on), and watches what's
/// playing while one has the visualizer. Goes by the widgets on the
/// surfaces: only there does each TV and player have its number.
fn set_audio(state: &mut State) {
    let controller = CONTROLLER.load(Ordering::Acquire);
    let notify = HWND(std::ptr::with_exposed_provenance_mut(controller));
    let awake = state.sleep == Sleep::Awake && !state.quiet.game;
    let shown = |wanted: &dyn Fn(Widget) -> bool| {
        let mut widgets = state.surfaces.iter().flat_map(Surface::widgets);
        awake && widgets.any(wanted)
    };
    let dashboard = &state.dashboard;
    let sound = shown(&|w| !dashboard.visualizer_areas(w).is_empty());
    let media = shown(&|w| matches!(w, Widget::Visualizer(_)));
    if !sound {
        state.audio = None;
        state.dashboard.rest_visualizer();
    } else if state.audio.is_none() {
        state.audio = Some(AudioTap::start(notify, WM_AUDIO));
    }
    if let Some(audio) = &state.audio {
        audio.keep_history(state.dashboard.has_records());
    }
    let works = state.settings.controls.works;
    state.dashboard.set_works(works);
    if state.media.as_ref().is_some_and(|m| m.works() != works) {
        state.media = None;
    }
    if !media {
        state.media = None;
        state.dashboard.set_app(None);
    } else if state.media.is_none() {
        state.media = Some(MediaWatcher::start(notify, WM_MEDIA, works));
    }
}

/// Gets a new forecast if it's time for one, and the weather shows
/// somewhere.
fn refresh_weather(state: &mut State) {
    let dashboard = &state.dashboard;
    let mut widgets = state.surfaces.iter().flat_map(Surface::widgets);
    if state.quiet.game || !widgets.any(|w| dashboard.shows_weather(w)) {
        return;
    }
    let settings = &state.settings.weather;
    let units = settings.units.unwrap_or_else(super::clock::units);
    let controller = CONTROLLER.load(Ordering::Acquire);
    let notify = HWND(std::ptr::with_exposed_provenance_mut(controller));
    let changed = state
        .weather
        .keep_fresh((settings, units), (notify, WM_WEATHER));
    if changed {
        let place = match &settings.place {
            weather::Place::Here => String::new(),
            weather::Place::At(name, ..) => name.clone(),
        };
        state.dashboard.weather = Weather {
            place,
            units,
            ..Weather::default()
        };
        repaint_weather(state);
    }
}

/// The forecast is here, or it couldn't be had.
fn on_weather() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if let Some(report) = state.weather.take() {
            state.dashboard.weather.take(report);
            repaint_weather(&state);
        }
    });
}

/// Repaints whatever shows the weather.
fn repaint_weather(state: &State) {
    repaint_all(state, |widget| state.dashboard.shows_weather(widget));
}

/// What's playing changed: shows it under the visualizer, and has the
/// players' buttons follow the music app.
fn on_media_change() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let app = state.media.as_ref().and_then(MediaWatcher::take_app);
        if let Some(AppState(app)) = app {
            state.dashboard.set_app(app);
            start_tuning_frames(&state);
        }
        let Some(change) = state.media.as_ref().and_then(MediaWatcher::take)
        else {
            return;
        };
        state.dashboard.set_now_playing(change);
        repaint_all(&state, |w| matches!(w, Widget::Visualizer(_)));
    });
}

/// Sound started: runs the visualizer frames, unless they rest.
fn start_visualizer(hwnd: HWND) {
    let start = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        let start = state.audio.is_some()
            && !state.sound_rests
            && !state.visualizer_running;
        if start {
            state.visualizer_running = true;
        }
        start
    });
    if start {
        let interval = current_level().visualizer_ms();
        // SAFETY: our own window; no callback, so WM_TIMER is posted. A
        // failure only means the bars stay still.
        let _ =
            unsafe { SetTimer(Some(hwnd), VISUALIZER_TIMER, interval, None) };
    }
}

/// One visualizer frame: the latest sound to bars, repainting only the
/// visualizer. Stops once the sound has stopped and the bars are down.
fn on_visualizer_frame(hwnd: HWND) {
    let keep = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return true;
        };
        let State {
            audio,
            samples,
            dashboard,
            surfaces,
            visualizer_running,
            visualizer_frame,
            ..
        } = &mut *state;
        let Some(tap) = audio.as_ref() else {
            *visualizer_running = false;
            return false;
        };
        let loud = tap.is_loud();
        let rate = tap.latest(samples);
        if !loud {
            // The last sound stays in the buffer; let the bars fall.
            samples.clear();
        }
        let now = Instant::now();
        let elapsed = visualizer_frame
            .map_or_else(Default::default, |last| now.duration_since(last));
        *visualizer_frame = Some(now);
        dashboard.feed_audio(samples, rate, elapsed);
        for surface in surfaces.iter() {
            surface.invalidate_visualizer(dashboard);
        }
        let keep = loud || !dashboard.visualizer_resting();
        *visualizer_running = keep;
        keep
    });
    if !keep {
        // SAFETY: our own timer; failure only means it was already gone.
        let _ = unsafe { KillTimer(Some(hwnd), VISUALIZER_TIMER) };
    }
}

/// Notes whether to rest the visualizer: nothing that moves with the
/// sound can be seen, or a game is being played. It picks up again
/// afterwards.
fn check_sound(hwnd: HWND) {
    let (stop, resume) = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return (false, false);
        };
        let mut surfaces = state.surfaces.iter();
        let seen = surfaces.any(|s| s.shows_sound(&state.dashboard));
        let rests = !seen || state.quiet.game;
        let was = std::mem::replace(&mut state.sound_rests, rests);
        let stop = rests && state.visualizer_running;
        if stop {
            state.visualizer_running = false;
            state.dashboard.rest_visualizer();
            for surface in &state.surfaces {
                surface.invalidate_visualizer(&state.dashboard);
            }
        }
        let resume = was
            && !rests
            && state.audio.as_ref().is_some_and(AudioTap::is_loud);
        (stop, resume)
    });
    if stop {
        // SAFETY: our own timer; failure only means it was already gone.
        let _ = unsafe { KillTimer(Some(hwnd), VISUALIZER_TIMER) };
    }
    if resume {
        start_visualizer(hwnd);
    }
}

/// Takes a sensor reading, repaints the widgets and, on a full reading,
/// checks the config file. Returns whether new settings were loaded (the
/// surfaces need rebuilding) and whether this was a full reading.
fn on_sensor_tick() -> (bool, bool) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return (false, false);
        };
        let State {
            sensors,
            dashboard,
            surfaces,
            settings,
            config,
            sensor_ticks,
            governor,
            ..
        } = &mut *state;
        let per_full = FULL_READING_MS
            .checked_div(current_level_of(governor.as_ref()).sensor_ms())
            .unwrap_or(1)
            .max(1);
        let full = sensor_ticks.is_multiple_of(per_full);
        *sensor_ticks = sensor_ticks.wrapping_add(1);
        if dashboard.set_time(super::clock::now()) {
            for surface in surfaces.iter() {
                surface.invalidate_clocks(dashboard);
            }
        }
        if let Some(sensors) = sensors.as_mut() {
            if full {
                dashboard.update(sensors.sample());
                for surface in surfaces.iter() {
                    surface.invalidate_data(dashboard);
                }
            } else {
                dashboard.update(sensors.sample_quick());
                for surface in surfaces.iter() {
                    surface.invalidate_quick(dashboard);
                }
            }
        }
        if !full {
            return (false, false);
        }
        let new = config.as_mut().and_then(ConfigFile::reload_if_changed);
        let changed = new.is_some();
        if let Some(new) = new {
            *settings = new;
        }
        refresh_weather(&mut state);
        if !state.quiet.game {
            let on = state.settings.check_for_updates;
            state.updates.tick(on);
        }
        (changed, true)
    })
}

/// Judges whether the surfaces are still where they should be, with the
/// video players in front of them if any is `playing`.
fn check(host: &DesktopHost, surfaces: &[Surface], playing: bool) -> Health {
    // SAFETY: IsWindow only reads window state.
    let host_alive = unsafe {
        IsWindow(Some(host.parent)).as_bool()
            && IsWindow(Some(host.icons)).as_bool()
    };
    if !host_alive
        || surfaces.is_empty()
        || surfaces.iter().any(|s| !s.is_attached(host))
    {
        return Health::Broken;
    }
    if host.layout == Layout::Raised {
        // SAFETY: GetWindow only reads window relationships.
        let mut below_icons =
            unsafe { GetWindow(host.icons, GW_HWNDNEXT) }.ok();
        // The video players belong in front of the widgets.
        let mut players = false;
        while let Some(hwnd) = below_icons
            && class_name(hwnd) == player::CLASS
        {
            players = true;
            // SAFETY: as above.
            below_icons = unsafe { GetWindow(hwnd, GW_HWNDNEXT) }.ok();
        }
        if playing && !players {
            return Health::WrongOrder;
        }
        let ours = below_icons.is_some_and(|hwnd| {
            surfaces.iter().any(|surface| surface.owns(hwnd))
        });
        if !ours {
            return Health::WrongOrder;
        }
    }
    Health::Good
}

/// Puts every surface back just below the icons.
fn restore_order() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let Some(host) = state.host else {
            return;
        };
        for surface in &state.surfaces {
            if let Err(error) = surface.place_below_icons(&host) {
                log!("can't restore window order: {error}");
            }
        }
        for player in &mut state.players {
            player.send(&Command::Raise);
        }
    });
}

/// Removes the surfaces from the state so they can be dropped without
/// the state borrowed (dropping destroys windows, which sends messages).
fn take_surfaces() -> Vec<Surface> {
    STATE.with(|state| {
        state
            .try_borrow_mut()
            .map(|mut state| {
                state.host = None;
                std::mem::take(&mut state.surfaces)
            })
            .unwrap_or_default()
    })
}

/// Destroys the surfaces and creates fresh ones on every monitor, each
/// with the layout the settings give it.
fn rebuild() {
    drop(take_surfaces());
    apply_discord_settings();
    apply_performance_settings();
    apply_youtube_settings();
    apply_visualizer_settings();
    apply_panel_settings();
    apply_prop_settings();
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            let kbps = state.settings.net_max_mbps.map(|mbps| mbps * 1_000.0);
            state.dashboard.set_net_limit(kbps);
            let seconds = state.settings.net_seconds;
            state.dashboard.set_net_seconds(seconds);
            let parts = state.settings.parts.clone();
            state.dashboard.set_parts(parts);
        }
    });
    let Some(settings) = STATE.with(|state| {
        state.try_borrow().ok().map(|state| state.settings.clone())
    }) else {
        return;
    };
    // A --color on the command line beats the config file.
    let color = OPTIONS.get().and_then(|o| o.background);

    let host = match desktop::find() {
        Ok(host) => host,
        Err(error) => {
            log!("{error}; will retry");
            set_retry_delay();
            return;
        }
    };
    let instance = match module_instance() {
        Ok(instance) => instance,
        Err(error) => {
            log!("{error}");
            return;
        }
    };

    let (surfaces, numbered) = make_surfaces(&host, instance, &settings, color);
    log!(
        "drawing on {} monitor(s), {:?} layout",
        surfaces.len(),
        host.layout
    );
    for surface in &surfaces {
        surface.invalidate();
    }
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.host = Some(host);
            state.surfaces = surfaces;
            state.skip_ticks = 0;
            let kept = kept_panels(&state);
            state.dashboard.screens.set_kept(kept);
            state.dashboard.screens.set_places(numbered.panels);
            let kept = kept_props(&state);
            state.dashboard.props.set_kept(kept);
            state.dashboard.props.set_places(numbered.props);
            read_notes(&mut state);
            let moved = state.dashboard.tvs.set_places(numbered.tvs);
            state.dashboard.set_player_widgets(&numbered.players);
            // After the TVs are known, as they may have bars.
            set_audio(&mut state);
            place_players(&mut state, |tv| moved.get(tv).copied().flatten());
            // The players' buttons go where the TV has them.
            start_tuning_frames(&state);
        }
    });
}

/// Creates a surface on every monitor, each with the layout and
/// backdrop the settings give it (`color`, from `--color`, beats the
/// settings' backdrop). Returns them and the TVs and players on them.
fn make_surfaces(
    host: &DesktopHost,
    instance: HINSTANCE,
    settings: &Settings,
    color: Option<Rgb>,
) -> (Vec<Surface>, Numbered) {
    let monitors = monitors::list();
    let layouts: Vec<_> = monitors
        .iter()
        .map(|monitor| settings.layout_for(&monitor_info(monitor)))
        .collect();
    let backdrops: Vec<Backdrop> = layouts
        .iter()
        .map(|&layout| match color {
            Some(color) => Backdrop {
                background: Background::Color(color),
                image: None,
            },
            None => settings.backdrop_for(layout),
        })
        .collect();
    // Placed together: a spanned picture depends on every monitor.
    let screens: Vec<Screen<'_>> = monitors
        .iter()
        .zip(&backdrops)
        .map(|(monitor, backdrop)| Screen {
            rect: monitor.rect,
            image: backdrop.image.as_ref(),
            pitch: monitor.pitch(),
        })
        .collect();
    let views = backdrop::views(&screens);
    let mut surfaces = Vec::new();
    let mut numbered = Numbered::default();
    for (((monitor, layout), backdrop), view) in
        monitors.iter().zip(layouts).zip(&backdrops).zip(views)
    {
        let short_name = monitor.name.trim_start_matches(r"\\.\");
        let widgets = layout.map_or(0, |l| l.widgets.len());
        log!(
            "{short_name} ({}x{}): {widgets} widget(s)",
            monitor.rect.width(),
            monitor.rect.height()
        );
        if let (Some(image), Some(view)) = (&backdrop.image, view) {
            log!(
                "{short_name}: picture {} ({:?}, zoom {:.3})",
                image.path.display(),
                view.fit,
                view.zoom
            );
        }
        let picture = backdrop.image.as_ref().zip(view);
        let mut layout = layout.cloned();
        let before = numbered.clone();
        if let Some(layout) = &mut layout {
            numbered.number(layout, short_name);
        }
        let made = surface::create(
            host,
            monitor,
            instance,
            (backdrop, picture.map(|(image, view)| (&*image.path, view))),
            layout.as_ref(),
        );
        match made {
            Ok(surface) => surfaces.push(surface),
            Err(error) => {
                log!("no surface for {short_name}: {error}");
                numbered = before;
            }
        }
    }
    (surfaces, numbered)
}

/// After a failed attempt, waits a few health checks before retrying.
fn set_retry_delay() {
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.skip_ticks = RETRY_SKIP_TICKS;
        }
    });
}

/// Watches the mouse while there's something to click, unless a game is
/// being played.
fn set_mouse_hook(state: &mut State) {
    let clickable = state.settings.discord.is_some()
        // Its monitor may have a power button.
        || state.settings.monitor.is_some()
        || state.settings.layouts.iter().any(|layout| {
            layout.widgets.iter().any(|p| {
                matches!(
                    p.widget,
                    Widget::Guides(_)
                        | Widget::Settings(_)
                        | Widget::Youtube(..)
                        | Widget::Camera(_)
                        | Widget::Prop(..)
                        | Widget::Visualizer(1..)
                )
            })
        });
    if !clickable || state.quiet.game {
        state.mouse_hook = None;
        // No release would arrive. A dial stays where it was turned to.
        state.dashboard.let_key_go();
        let _ = let_go(state);
    } else if state.mouse_hook.is_none() {
        let controller = CONTROLLER.load(Ordering::Acquire);
        let notify = HWND(std::ptr::with_exposed_provenance_mut(controller));
        state.mouse_hook = Some(MouseHook::start(
            notify,
            Messages {
                click: WM_DESKTOP_CLICK,
                hover: WM_DESKTOP_HOVER,
                wheel: WM_DESKTOP_WHEEL,
                release: WM_DIAL_RELEASE,
                press: WM_KEY_PRESS,
                lift: WM_KEY_LIFT,
            },
        ));
    }
}

/// Starts, restarts or stops the Discord session to match the settings.
fn apply_discord_settings() {
    let controller = CONTROLLER.load(Ordering::Acquire);
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let wanted = state.settings.discord.clone();
        state.dashboard.set_discord_configured(
            wanted.is_some(),
            wanted.as_ref().is_some_and(|d| d.bot_token.is_some()),
        );
        set_mouse_hook(&mut state);
        if wanted == state.discord_settings {
            return;
        }
        // Stop the old session before starting a new one.
        state.discord = None;
        state.discord_settings.clone_from(&wanted);
        let (Some(settings), Some(token_path)) =
            (wanted, state.token_path.clone())
        else {
            return;
        };
        let bot = settings.bot_token.map(|token| BotSettings {
            token,
            friends: settings.friends,
        });
        let credentials = Credentials {
            client_id: settings.client_id,
            client_secret: settings.client_secret,
            redirect_uri: settings.redirect_uri,
        };
        let notify = HWND(std::ptr::with_exposed_provenance_mut(controller));
        state.discord = Some(DiscordLink::start(
            credentials,
            bot,
            token_path,
            notify,
            WM_DISCORD,
        ));
        if state.images.is_none() {
            state.images = Some(ImageFetcher::start(notify, WM_IMAGES));
        }
        log!("Discord: started");
    });
}

/// The pointer moved over (or off) a widget: highlights the control
/// under it, repainting only when that changes.
fn on_desktop_hover() {
    let Some(point) = mouse::take_hover() else {
        return;
    };
    if let Some(from) = mouse::dragged_from() {
        on_drag(from, point);
        return;
    }
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let over = state.surfaces.iter().find_map(|s| s.hit_test(point));
        // Only the desktop itself counts, not a window above it.
        let hover = over.filter(|_| desktop_under(point));
        // The player covers part of its widget, so being over it always
        // means being over a control.
        let at = hover.is_some().then_some(point);
        let on_player = hover_players(&mut state, at);
        mouse::set_hovering(hover.is_some() || on_player);
        let tv = at.and_then(|at| youtube_spot_at(&state, at));
        let State {
            surfaces,
            dashboard,
            ..
        } = &mut *state;
        let on_tv = dashboard.tvs.set_hover(tv, hover.as_ref());
        if dashboard.set_hover(hover) {
            for surface in surfaces.iter() {
                surface.invalidate_hoverable(dashboard);
            }
        }
        if on_tv {
            for surface in surfaces.iter() {
                surface.invalidate_youtube_highlights(dashboard);
            }
        }
    });
}

/// Passes the pointer's place (`None`: not over the desktop) on to the
/// video players. Over one that shows the same as another, both show
/// their controls: clicks there are for the other. Returns whether it's
/// over any.
fn hover_players(state: &mut State, at: Option<POINT>) -> bool {
    let meant = at.and_then(|at| player_at(state, at));
    let meant = meant.map(|(player, at)| (player.id(), at));
    let mut over = false;
    for player in &mut state.players {
        let its = meant.filter(|(id, _)| *id == player.id());
        over |= player.hover(its.map(|(_, at)| at).or(at));
    }
    over
}

/// The mouse is at `point`, dragging the TV's dial or the record that was
/// pressed at `from`.
fn on_drag(from: POINT, point: POINT) {
    let taken = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        let taken = state.held.is_none();
        if taken {
            let mut holds = state.surfaces.iter().flat_map(Surface::holds);
            let on = holds.find(|(_, grip)| grip.contains(from));
            let Some((hold, grip)) = on else {
                return false;
            };
            let dashboard = &state.dashboard;
            let (tv, app) = match hold {
                Hold::Dial(_) => {
                    (youtube_spot_at(&state, from).unwrap_or(0), false)
                }
                Hold::Record(look) => (
                    dashboard.tv_for(look),
                    dashboard.target_for(look) == Target::App,
                ),
            };
            // Kept even if it can't be turned, so it's only tried once.
            let middle = grip.rect.center();
            state.held = Some(Held { middle, tv, app });
            let turns = match hold {
                Hold::Dial(knob) => state.dashboard.tvs.at_mut(tv).grab(knob),
                Hold::Record(look) => hold_record(&mut state, look),
            };
            if turns {
                turn_held(&mut state, from);
            }
        }
        turn_held(&mut state, point);
        taken
    });
    if taken {
        // The press never reached the box, so it's still open.
        search::close();
    }
}

/// Takes hold of the record on the player numbered `look`: the TV or app
/// it works waits while it's scratched. Returns whether there's one.
fn hold_record(state: &mut State, look: u8) -> bool {
    if !state.dashboard.hold_record(look) {
        return false;
    }
    let sound = state.audio.as_ref().map(AudioTap::history);
    state.scratch = sound.map(Scratch::start);
    match state.held {
        Some(Held { app: true, .. }) => tell_app(state, AppCommand::Grab),
        Some(Held { tv, .. }) => tell_player(state, tv, &Command::Grab),
        None => {}
    }
    true
}

/// Lets go of what's held, if anything is: a record's TV or app plays on
/// from where it was turned to. Returns the dial it was and the number of its
/// TV, if it's set to something else now.
fn let_go(state: &mut State) -> Option<(usize, Knob)> {
    state.scratch = None;
    let turned = state.dashboard.release_record();
    let Held { tv, app, .. } = state.held.take()?;
    if let Some(seconds) = turned {
        let moved = super::paint::round_px(seconds * 1_000.0);
        if app {
            tell_app(state, AppCommand::LetGo(moved));
        } else {
            tell_player(state, tv, &Command::LetGo(moved));
        }
    }
    let knob = state.dashboard.tvs.at_mut(tv).release()?;
    Some((tv, knob))
}

/// Turns the dial or record being dragged to where the mouse is.
fn turn_held(state: &mut State, point: POINT) {
    let Some(Held { middle, tv, .. }) = state.held else {
        return;
    };
    let offset = (
        f64::from(point.x.saturating_sub(middle.x)),
        f64::from(point.y.saturating_sub(middle.y)),
    );
    if let Some(seconds) = state.dashboard.turn_record(offset) {
        if let Some(scratch) = &state.scratch {
            scratch.move_to(seconds);
        }
        for surface in &state.surfaces {
            surface.invalidate_tuning(&state.dashboard);
        }
    } else if state.dashboard.tvs.at_mut(tv).drag(offset) {
        send_volume(state, tv);
        for surface in &state.surfaces {
            surface.invalidate_youtube_highlights(&state.dashboard);
        }
        start_tuning_frames(state);
    }
}

/// What was dragged was let go: keeps the volume, changes the channel, or
/// plays the record on.
fn on_release() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if let Some((tv, knob)) = let_go(&mut state) {
            after_turn(&mut state, tv, knob);
        }
        repaint_youtube(&state);
    });
}

/// The mouse went down at `point` on a player's button that's only in
/// while it's held: shows it in. What it does waits for the click.
fn on_key_press(point: POINT) {
    if !desktop_under(point) {
        return;
    }
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let on = state.surfaces.iter().find_map(|s| s.hit_test(point));
        if let Some(Action::PlayerButton(look, button)) = on {
            state.dashboard.hold_key(look, button);
            start_tuning_frames(&state);
        }
    });
}

/// It was let go: the button comes out again.
fn on_key_lift() {
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.dashboard.let_key_go();
            start_tuning_frames(&state);
        }
    });
}

/// The wheel turned over a widget: scrolls the website under the
/// pointer, or turns the TV's dial.
fn on_desktop_wheel(notches: i32, point: POINT) {
    if !desktop_under(point) {
        return;
    }
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if let Some((player, at)) = player_at(&mut state, point) {
            player.scroll(at, notches);
            return;
        }
        let over = state.surfaces.iter().find_map(|s| s.hit_test(point));
        if let Some(Action::YoutubeTurn(knob, _)) = over
            && let Some(tv) = youtube_spot_at(&state, point)
        {
            let turn = if notches > 0 { Turn::Up } else { Turn::Down };
            let steps = u8::try_from(notches.unsigned_abs());
            let steps = steps.unwrap_or(u8::MAX);
            turn_knob(&mut state, tv, (knob, turn), steps);
            repaint_youtube(&state);
        }
    });
}

/// Posts `message` to the controller window.
fn post_to_controller(message: u32) {
    let address = CONTROLLER.load(Ordering::Acquire);
    if address != 0 {
        let hwnd = HWND(std::ptr::with_exposed_provenance_mut(address));
        // SAFETY: posting is safe from any thread; plain values. If it
        // fails, the click is just lost.
        let _ =
            unsafe { PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)) };
    }
}

/// Whether the desktop (not an app window) is under `point`.
pub(super) fn desktop_under(point: POINT) -> bool {
    // SAFETY: both only read window state.
    let root = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
    !root.is_invalid() && DESKTOP_CLASSES.contains(&class_name(root).as_str())
}

/// Handles a click on the desktop: if it hit a widget's control, acts on
/// it and repaints.
fn on_desktop_click(point: POINT) {
    if !desktop_under(point) {
        return;
    }
    search::close();
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if let Some((player, at)) = player_at(&mut state, point) {
            player.click(at);
            return;
        }
        let action = state.surfaces.iter().find_map(|s| s.hit_test(point));
        if let Some(action) = &action
            && on_youtube_click(&mut state, action, point)
        {
            return;
        }
        if let Some(Action::PanelPower(panel)) = action {
            state.dashboard.screens.switch(panel);
            remember_panels(&state);
            start_power_frames(&mut state);
            return;
        }
        if let Some(Action::PanelPage(panel)) = action {
            state.dashboard.screens.turn_page(panel);
            remember_panels(&state);
            refresh_weather(&mut state);
            repaint_all(&state, |w| matches!(w, Widget::Panel(_)));
            return;
        }
        if let Some(Action::Prop(prop, at, part)) = action {
            on_prop_click(&mut state, (prop, at, part), point);
            return;
        }
        let State {
            surfaces,
            dashboard,
            discord,
            images,
            config,
            ..
        } = &mut *state;
        let Some(action) = action else {
            return;
        };
        if action == Action::OpenGuides {
            open_reader(config.as_ref().map(|c| c.path.as_path()), point);
            return;
        }
        if action == Action::OpenSettings {
            if let Some(config) = config {
                open_settings(&config.path, Some(point));
            }
            return;
        }
        let command = dashboard.click(&action);
        if let Some(link) = discord.as_ref() {
            for command in
                command.into_iter().chain(dashboard.discord_request())
            {
                link.send(command);
            }
        }
        fetch_wanted_images(dashboard, images.as_mut());
        for surface in surfaces.iter() {
            surface.invalidate_data(dashboard);
        }
    });
}

/// Handles a click at `point` on a part of something on the desk or shelf:
/// what it is, its number, and the part.
fn on_prop_click(
    state: &mut State,
    (prop, at, part): (Prop, u8, u8),
    point: POINT,
) {
    if let Prop::Books(look) = prop {
        if let Err(error) = open_note(state, (at, part), look, point) {
            log!("no note: {error}");
        }
        return;
    }
    if state.dashboard.props.click(prop, at) {
        let kept = state.dashboard.props.kept();
        remember(state, PROPS_FILE, kept);
    }
    start_tuning_frames(state);
}

/// Opens the note in book `part` of the books numbered `at`, which look
/// like `look`, by `point`.
fn open_note(
    state: &State,
    (at, part): (u8, u8),
    look: Books,
    point: POINT,
) -> Result<(), String> {
    let place = state.dashboard.props.place(at).ok_or("no such books")?;
    let path = note_path(state, place, part).ok_or("there's no config")?;
    let at = (point.x, point.y);
    let monitor = monitors::list().into_iter().find(|monitor| {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = monitor.rect;
        (left..right).contains(&at.0) && (top..bottom).contains(&at.1)
    });
    let monitor = monitor.ok_or("no monitor there")?;
    let note = Note {
        path,
        heading: format!("Note {}", u16::from(part).saturating_add(1)),
        glass: look == Books::Crystals,
    };
    let owner = CONTROLLER.load(Ordering::Acquire);
    let owner = HWND(std::ptr::with_exposed_provenance_mut(owner));
    let room = (monitor.work, monitor.rect.height());
    note::open(note, at, room, (owner, WM_NOTE))
}

/// The file of the note in book `part` of the books at `place`.
fn note_path(state: &State, place: &str, part: u8) -> Option<PathBuf> {
    let dir = state.config.as_ref()?.path.parent()?;
    Some(crate::notes::path(dir, place, part))
}

/// Reads the first line of every note in the books on the desktop.
fn read_notes(state: &mut State) {
    let widgets = state.surfaces.iter().flat_map(Surface::widgets);
    let books: Vec<_> = widgets
        .filter_map(|widget| match widget {
            Widget::Prop(prop @ Prop::Books(_), at) => Some((at, prop)),
            _ => None,
        })
        .collect();
    for (at, prop) in books {
        let Some(place) = state.dashboard.props.place(at) else {
            continue;
        };
        let title = |part| {
            let path = note_path(state, place, part)?;
            let text = crate::notes::read(&path)
                .inspect_err(|error| log!("{error}"))
                .ok()?;
            crate::notes::title(&text)
        };
        let titles = (0..prop.notes()).map(title).collect();
        state.dashboard.props.set_notes(at, titles);
    }
}

/// A note was written: shows its first line on its book.
fn on_note() {
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            read_notes(&mut state);
            repaint_all(&state, |widget| {
                matches!(widget, Widget::Prop(Prop::Books(_), _))
            });
        }
    });
}

/// Repaints the `YouTube` widgets, and lets their dials catch up.
fn repaint_youtube(state: &State) {
    repaint_all(state, |widget| matches!(widget, Widget::Youtube(..)));
    start_tuning_frames(state);
}

/// Repaints the widgets that are `wanted`.
fn repaint_all(state: &State, wanted: impl Fn(Widget) -> bool) {
    for surface in &state.surfaces {
        for widget in surface.widgets().filter(|&widget| wanted(widget)) {
            surface.invalidate_widget(&state.dashboard, widget);
        }
    }
}

/// Where the TV's link and volume are kept, if there's a config folder.
fn youtube_file(state: &State) -> Option<PathBuf> {
    beside_config(state, YOUTUBE_FILE)
}

/// The file called `name` next to the config, if there's one.
fn beside_config(state: &State, name: &str) -> Option<PathBuf> {
    let config = state.config.as_ref()?;
    config.path.parent().map(|dir| dir.join(name))
}

/// How the panels' monitors were left.
fn kept_panels(state: &State) -> KeptScreens {
    beside_config(state, PANELS_FILE)
        .and_then(|path| std::fs::read(path).ok())
        // There's no file until one is turned off, or to the weather.
        .map(|text| KeptScreens::read(&text))
        .unwrap_or_default()
}

/// How the things on the desk and shelf were left.
fn kept_props(state: &State) -> KeptProps {
    // There's no file until one is used.
    beside_config(state, PROPS_FILE)
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

/// Keeps how the panels' monitors are for next time.
fn remember_panels(state: &State) {
    remember(state, PANELS_FILE, state.dashboard.screens.kept());
}

/// Keeps `what` for next time, in the file called `name`.
fn remember(state: &State, name: &str, what: &impl serde::Serialize) {
    let Some(path) = beside_config(state, name) else {
        return;
    };
    let saved = serde_json::to_vec(what)
        .map_err(std::io::Error::from)
        .and_then(|text| std::fs::write(&path, text));
    if let Err(error) = saved {
        log!("can't write {}: {error}", path.display());
    }
}

/// Keeps what the TVs are set to for next time.
fn remember_tuned(state: &State) {
    let tuned = state.dashboard.tvs.tunings();
    if let Some(path) = youtube_file(state)
        && let Err(error) = state.settings.lineup.remember(&path, &tuned)
    {
        log!("can't write {}: {error}", path.display());
    }
}

/// What the settings need to know to pick `monitor`'s layout.
fn monitor_info(monitor: &monitors::Monitor) -> MonitorInfo<'_> {
    MonitorInfo {
        name: &monitor.name,
        width: monitor.rect.width(),
        height: monitor.rect.height(),
        primary: monitor.primary,
    }
}

/// Fetches the still pictures the TVs need, starting the image thread if
/// Discord hasn't.
fn fetch_thumbnail(state: &mut State) {
    let address = CONTROLLER.load(Ordering::Acquire);
    let notify = HWND(std::ptr::with_exposed_provenance_mut(address));
    for url in state.dashboard.tvs.wanted_images() {
        state
            .images
            .get_or_insert_with(|| ImageFetcher::start(notify, WM_IMAGES))
            .fetch(&url);
    }
}

/// Asks the image thread for pictures the widgets now need.
fn fetch_wanted_images(
    dashboard: &mut Dashboard,
    images: Option<&mut ImageFetcher>,
) {
    if let Some(images) = images {
        for url in dashboard.wanted_images() {
            images.fetch(&url);
        }
    }
}

/// Pictures arrived: hand them to the widgets and repaint.
fn on_images_ready() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let State {
            images,
            dashboard,
            surfaces,
            ..
        } = &mut *state;
        let Some(images) = images.as_mut() else {
            return;
        };
        let mut thumbnail = false;
        for (url, image) in images.take_ready() {
            thumbnail |= dashboard.add_image(url, image);
        }
        for surface in surfaces.iter() {
            surface.invalidate_data(dashboard);
        }
        if thumbnail {
            repaint_youtube(&state);
        }
    });
}

/// Stops the Discord session.
fn stop_discord() {
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.discord = None;
            state.discord_settings = None;
        }
    });
}

/// The Discord thread published a new view: show it.
fn on_discord_update() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let State {
            discord,
            dashboard,
            surfaces,
            images,
            sleep,
            ..
        } = &mut *state;
        let Some(link) = discord.as_ref() else {
            return;
        };
        dashboard.update_discord(link.view());
        dashboard.update_bot(link.bot_view());
        if let Some(command) = dashboard.discord_request() {
            link.send(command);
        }
        if *sleep == Sleep::Awake {
            fetch_wanted_images(dashboard, images.as_mut());
        }
        // Only the Discord widget shows Discord; repainting the rest for
        // every presence or speaking change was wasted work.
        for surface in surfaces.iter() {
            surface.invalidate_widget(dashboard, Widget::Discord);
        }
    });
}

/// The tray icon was clicked: shows the menu and does what was picked.
fn on_tray(hwnd: HWND, lparam: LPARAM) {
    let event = u32::try_from(lparam.0).unwrap_or(0);
    if event != WM_RBUTTONUP && event != WM_LBUTTONUP {
        return;
    }
    // Not borrowed while the menu is up: the timers go on meanwhile.
    let update = offer();
    let Some(choice) = tray::show_menu(hwnd, startup::is_enabled(), update)
    else {
        return;
    };
    let config = STATE.with(|state| {
        state
            .try_borrow()
            .ok()
            .and_then(|s| s.config.as_ref().map(|c| c.path.clone()))
    });
    match choice {
        Choice::Settings => {
            if let Some(path) = &config {
                open_settings(path, None);
            }
        }
        Choice::Log => {
            if let Some(dir) = config.as_ref().and_then(|p| p.parent()) {
                open_file(&dir.join(LOG_FILE));
            }
        }
        Choice::Startup => {
            let enable = !startup::is_enabled();
            match startup::set_enabled(enable) {
                Ok(()) => log!(
                    "start with Windows: {}",
                    if enable { "on" } else { "off" }
                ),
                Err(error) => {
                    log!("can't change starting with Windows: {error}");
                }
            }
        }
        Choice::Quit => post_to_controller(WM_CLOSE),
        Choice::Update => match update {
            Some(Offer::Install(version)) => start_install(hwnd, version),
            Some(Offer::Page(version)) => {
                tvs::open_in_browser(&version.page());
            }
            Some(Offer::Busy(_)) | None => {}
        },
    }
}

/// What the tray menu says about a newer version, if there is one.
fn offer() -> Option<Offer> {
    STATE.with(|state| {
        let state = state.try_borrow().ok()?;
        let version = state.updates.newest()?;
        Some(if state.installer.busy() {
            Offer::Busy(version)
        } else if update::can_install() {
            Offer::Install(version)
        } else {
            Offer::Page(version)
        })
    })
}

/// Downloads and installs the newer `version`, which closes this copy.
fn start_install(hwnd: HWND, version: Version) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if state.installer.start((hwnd, WM_INSTALL))
            && let Some(tray) = &state.tray
        {
            log!("updating to {version}");
            tray.say(
                &format!("Downloading Wallflex {version}"),
                "It installs by itself, then Wallflex starts again.",
            );
        }
    });
}

/// The setup runs, and closes this copy in a moment, or it couldn't be had.
fn on_install() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if let Some(Err(error)) = state.installer.take() {
            log!("can't update: {error}");
            if let Some(tray) = &state.tray {
                tray.say("Wallflex couldn't update", &error);
            }
        }
    });
}

/// Opens the settings: in the guides reader's window if it and the
/// settings app are both installed, next to `point` (where the settings
/// widget was clicked; the tray menu has none). Else raises the settings
/// app's own window if it's open, starts it on `config`, or opens the
/// file.
fn open_settings(config: &std::path::Path, point: Option<POINT>) {
    if installed(SETTINGS_APP).is_some()
        && start_reader(Some(config), point, true)
    {
        return;
    }
    if !super::discord::focus::focus_settings() && !open_settings_app(config) {
        open_file(config);
    }
}

/// Starts the optional settings app (`wallflex-settings.exe`, next to
/// this exe) on `config`. Returns false if it isn't installed or won't
/// start, so the caller can open the file instead.
fn open_settings_app(config: &std::path::Path) -> bool {
    let Some(app) = installed(SETTINGS_APP) else {
        return false;
    };
    match std::process::Command::new(&app)
        .arg("--config")
        .arg(config)
        .spawn()
    {
        Ok(_child) => true,
        Err(error) => {
            log!("can't start {}: {error}", app.display());
            false
        }
    }
}

/// Starts the guides reader (`wallflex-reader.exe`, next to this exe),
/// or tells a running one to show or hide itself. `point` is where the
/// book icon was clicked (desktop pixels), so the reader opens next to
/// it. A missing reader is logged.
fn open_reader(config: Option<&std::path::Path>, point: POINT) {
    if !start_reader(config, Some(point), false) {
        log!("the guides reader ({READER_APP}) didn't start");
    }
}

/// Starts the guides reader next to `point` on the guides, or on the
/// `settings`. Returns false if it isn't installed or won't start.
fn start_reader(
    config: Option<&std::path::Path>,
    point: Option<POINT>,
    settings: bool,
) -> bool {
    let Some(app) = installed(READER_APP) else {
        return false;
    };
    let mut command = std::process::Command::new(&app);
    if settings {
        command.arg("--settings");
    }
    if let Some(point) = point {
        command.arg("--at").arg(format!("{},{}", point.x, point.y));
    }
    if let Some(config) = config {
        command.arg("--config").arg(config);
    }
    match command.spawn() {
        Ok(_child) => true,
        Err(error) => {
            log!("can't start {}: {error}", app.display());
            false
        }
    }
}

/// Where one of the optional apps is, next to this exe, if it's there.
fn installed(app: &str) -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(app)))
        .filter(|app| app.is_file())
}

/// Opens a file in its default app, or Notepad if it has none (a
/// `.toml` file often doesn't).
fn open_file(path: &std::path::Path) {
    let file = windows::core::HSTRING::from(path.as_os_str());
    // SAFETY: the strings are null-terminated and outlive the calls. The
    // results only signal success (above 32).
    let opened = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &file,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if opened.0.addr() <= SHELL_EXECUTE_OK {
        // SAFETY: as above.
        let notepad = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                w!("notepad.exe"),
                &file,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if notepad.0.addr() <= SHELL_EXECUTE_OK {
            log!("can't open {}", path.display());
        }
    }
}
