//! Wallflex: lightweight desktop widgets drawn behind the icons.
//!
//! Milestone 4 draws CPU, network and GPU widgets on a solid background
//! between the wallpaper and the desktop icons, placed on each monitor
//! by the layouts in `config.toml`.

// Release builds have no console window; debug builds keep one for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod audio;
mod backdrop;
mod bmp;
mod canvas;
mod color;
mod config;
mod crt;
mod deck;
mod discord;
mod dye;
mod edid;
mod geometry;
#[cfg(test)]
mod icon;
mod image;
mod log;
mod logo;
mod media;
mod notes;
mod pace;
mod player;
mod scratch;
mod sensors;
mod skin;
mod source;
mod text;
mod tv;
mod weather;
mod widgets;
mod win32;
mod youtube;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use args::{Command, Options};

/// Exit code for a bad command line.
const EXIT_USAGE: u8 = 2;
/// Gap between the two readings `--sensors` takes (rates need two).
const SENSOR_WARMUP: Duration = Duration::from_secs(1);
/// Readings `--preview` takes, a second apart, so the graph has a line.
const PREVIEW_READINGS: u32 = 4;

fn main() -> ExitCode {
    // Lets `--help`, `--diagnose` and errors print when a release build
    // is started from a terminal.
    win32::console::attach_parent();

    let options = match args::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("wallflex: {error}\n\n{}", args::USAGE);
            return ExitCode::from(EXIT_USAGE);
        }
    };

    match options.command.clone() {
        Command::Help => {
            println!("{}", args::USAGE);
            ExitCode::SUCCESS
        }
        Command::Sensors => {
            let mut sensors = win32::sensors::Sensors::new();
            let _first = sensors.sample();
            std::thread::sleep(SENSOR_WARMUP);
            for line in text::lines(&sensors.sample()) {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Command::Preview { height, path } => preview(height, &path, &options),
        Command::Check => check(&options),
        Command::OpenSite(link) => open_site(&link),
        Command::Info => {
            println!("{}", info(&options));
            ExitCode::SUCCESS
        }
        Command::Diagnose => {
            println!("{}", win32::app::diagnose());
            ExitCode::SUCCESS
        }
        Command::Quit => {
            if win32::app::request_quit() {
                ExitCode::SUCCESS
            } else {
                eprintln!("wallflex: no running copy found");
                ExitCode::FAILURE
            }
        }
        Command::Run => start(options),
    }
}

/// Runs Wallflex: finds the settings file (writing the commented default
/// on first run), starts the log next to it, then draws until quit.
fn start(options: Options) -> ExitCode {
    let custom = options.config.as_ref().map(PathBuf::from);
    let config_path = custom.clone().or_else(default_config_path);
    if let Some(path) = &config_path {
        if let Some(dir) = path.parent() {
            // If this fails, the log and default file just aren't written.
            let _ = std::fs::create_dir_all(dir);
            log::open(&dir.join("wallflex.log"));
        }
        if custom.is_none() && !path.exists() {
            match std::fs::write(path, config::DEFAULT_CONFIG) {
                Ok(()) => {
                    crate::log!("wrote default settings to {}", path.display());
                }
                Err(error) => {
                    crate::log!("can't write {}: {error}", path.display());
                }
            }
        }
    }
    match win32::app::run(options, config_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            crate::log!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// `%APPDATA%\Wallflex\config.toml`.
fn default_config_path() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(app_data).join("Wallflex").join("config.toml"))
}

/// Reads and checks a settings file: `--config`'s, or the default one.
///
/// # Errors
///
/// What's wrong, ready to show the user.
fn load_settings(options: &Options) -> Result<config::Settings, String> {
    let path = settings_path(options)
        .ok_or("can't find the settings folder (%APPDATA%)")?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("can't read {}: {e}", path.display()))?;
    load_styles(options);
    let settings = config::parse(&text).map_err(|e| e.to_string())?;
    Ok(match base_dir(options) {
        Some(folder) => settings.with_base_dir(&folder),
        None => settings,
    })
}

/// Reads the styles people made.
fn load_styles(options: &Options) {
    if let Some(base) = base_dir(options) {
        widgets::load_styles(&base);
    }
}

/// The settings file: `--config`'s, or the default one.
fn settings_path(options: &Options) -> Option<PathBuf> {
    let custom = options.config.as_ref().map(PathBuf::from);
    custom.or_else(default_config_path)
}

/// The folder the settings' pictures and TVs are found from: `--base`'s,
/// or the settings file's own.
fn base_dir(options: &Options) -> Option<PathBuf> {
    match &options.base {
        Some(dir) => Some(PathBuf::from(dir)),
        None => settings_path(options)?.parent().map(PathBuf::from),
    }
}

/// `--check`: says whether the settings file is valid, and if not why.
fn check(options: &Options) -> ExitCode {
    let checked = load_settings(options).and_then(|settings| {
        let tv = settings.tv.as_ref();
        tv.map(|tv| win32::images::load_tv(tv, |_| 1)).transpose()?;
        for player in &settings.players {
            win32::images::load_deck(player, |_| vec![1])?;
        }
        let monitor = settings.monitor.as_ref();
        monitor
            .map(|m| win32::images::load_monitor(m, |_| vec![1]))
            .transpose()
    });
    match checked {
        Ok(_) => {
            println!("ok");
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// `--open-site`: opens a channel's website in a window, to sign in.
fn open_site(link: &str) -> ExitCode {
    let opened = source::Source::parse(link)
        .ok_or_else(|| format!("'{link}' isn't a link that can be shown"))
        .and_then(|source| win32::player::open_window(&source));
    match opened {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// `--info`: the monitors, GPUs and TVs, as JSON for the settings app.
fn info(options: &Options) -> serde_json::Value {
    load_styles(options);
    let rect = |r: geometry::Rect| {
        serde_json::json!({
            "left": r.left, "top": r.top, "right": r.right, "bottom": r.bottom,
        })
    };
    let monitors: Vec<_> = win32::monitors::list()
        .into_iter()
        .map(|m| {
            serde_json::json!({
                "name": m.name.trim_start_matches(r"\\.\"),
                "rect": rect(m.rect),
                "work": rect(m.work),
                "primary": m.primary,
                "mm": m.size_mm.map(|(w, h)| [w, h]),
            })
        })
        .collect();
    let gpus: Vec<_> = win32::sensors::Sensors::new()
        .sample()
        .gpus
        .into_iter()
        .map(|g| g.name)
        .collect();
    // A TV's size is given for a video 1 unit wide.
    let tvs: Vec<_> = tv::list(base_dir(options).as_deref())
        .into_iter()
        .map(|(name, spec)| {
            let (width, height) = spec.units(1);
            serde_json::json!({
                "name": name,
                "label": spec.label,
                "size": [width, height],
                "row": spec.controls(1).is_none(),
                "hand": spec.has_hand(),
                "remote": spec.remote(1).is_some(),
            })
        })
        .collect();
    let players: Vec<_> = deck::list(base_dir(options).as_deref())
        .into_iter()
        .map(|(name, spec)| {
            serde_json::json!({
                "name": name, "label": spec.label,
                "size": [spec.size.0, spec.size.1], "winds": spec.winds(),
                "stops": spec.stops(),
            })
        })
        .collect();
    let panels: Vec<_> = crt::list(base_dir(options).as_deref())
        .into_iter()
        .map(|(name, spec)| {
            serde_json::json!({ "name": name, "label": spec.label })
        })
        .collect();
    serde_json::json!({
        "monitors": monitors, "gpus": gpus, "tvs": tvs, "players": players,
        "panels": panels, "looks": looks_info(), "styles": styles_info(),
    })
}

/// The looks of the clocks and of the things on the desk, by kind, each
/// kind's usual one first.
fn looks_info() -> serde_json::Value {
    let mut looks = std::collections::BTreeMap::<_, Vec<_>>::new();
    let clocks = widgets::ClockLook::all().into_iter();
    let clocks = clocks.map(|((name, label), _)| ("clock", name, label));
    let props = widgets::Prop::all().into_iter();
    let props = props.map(|(_, kind, name, label)| (kind, name, label));
    for (kind, name, label) in clocks.chain(props) {
        let look = serde_json::json!({ "name": name, "label": label });
        looks.entry(kind).or_default().push(look);
    }
    serde_json::json!(looks)
}

/// The styles every widget has, and those that don't work.
fn styles_info() -> serde_json::Value {
    let hex = |c: color::Rgb| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    let style = |gel: widgets::Gel| {
        let (name, label) = gel.names();
        // Only those made of boards can be started from.
        let colors = gel.boards().map(|b| {
            serde_json::json!({
                "wood": hex(b.wood.body), "metal": hex(b.metal.body),
                "screen": hex(b.screen), "light": hex(b.light),
                "accent": hex(b.accent.0), "button": hex(b.button.0),
                "icon": hex(b.button.1),
            })
        });
        let own = match gel {
            widgets::Gel::Own(own) => Some(own),
            _ => None,
        };
        serde_json::json!({
            "name": name, "label": label, "about": gel.about(),
            "own": own.is_some(), "colors": colors,
            "like": own.map(|own| own.like.names().0),
            "sign": gel.boards().map(|b| b.sign.name()),
            "wallpaper": own.and_then(widgets::Own::wallpaper),
        })
    };
    let broken = widgets::broken_styles().into_iter().map(
        |(name, error)| serde_json::json!({ "name": name, "error": error }),
    );
    serde_json::json!({
        "all": widgets::Gel::all().into_iter().map(style).collect::<Vec<_>>(),
        "broken": broken.collect::<Vec<_>>(),
    })
}

/// Puts the TV `choice` round the video, for a preview on a monitor
/// `height` pixels tall. Returns whether it could.
fn preview_tv(
    dashboard: &mut widgets::Dashboard,
    choice: &skin::Choice,
    height: u32,
) -> bool {
    let monitor = i32::try_from(height).unwrap_or(i32::MAX);
    let wide = |spec: &tv::Spec| {
        let units = spec.units(widgets::YOUTUBE_DEFAULT_WIDTH).0;
        win32::paint::pixels(units, monitor)
    };
    let tv = win32::images::load_tv(choice, wide)
        .inspect_err(|error| eprintln!("wallflex: {error}"));
    tv.is_ok_and(|tv| {
        dashboard.tvs.set_tv(Some(tv));
        true
    })
}

/// Puts the panel on the computer monitor `choice`, likewise.
fn preview_monitor(
    dashboard: &mut widgets::Dashboard,
    choice: &skin::Choice,
    height: u32,
) -> bool {
    let height = i32::try_from(height).unwrap_or(i32::MAX);
    let widths =
        |spec: &crt::Spec| vec![win32::paint::pixels(spec.width(), height)];
    let monitor = win32::images::load_monitor(choice, widths)
        .inspect_err(|error| eprintln!("wallflex: {error}"));
    monitor.is_ok_and(|monitor| {
        dashboard.set_monitor(Some(monitor));
        true
    })
}

/// Loads the pictures of the things for the desk and shelf, likewise.
fn preview_props(dashboard: &mut widgets::Dashboard, height: u32) {
    let height = i32::try_from(height).unwrap_or(i32::MAX);
    let props = widgets::Prop::all().into_iter().map(|(prop, ..)| prop);
    let art = win32::images::load_props(props, |_, wide| {
        vec![win32::paint::pixels(wide, height)]
    });
    dashboard.props.set_art(art);
}

/// Gives the visualizers the `players` as their looks, likewise.
fn preview_players(
    dashboard: &mut widgets::Dashboard,
    players: &[skin::Choice],
    height: u32,
) {
    let height = i32::try_from(height).unwrap_or(i32::MAX);
    let wide =
        |spec: &deck::Spec| vec![win32::paint::pixels(spec.size.0, height)];
    let players = players.iter().map(|player| {
        win32::images::load_deck(player, wide)
            .inspect_err(|error| eprintln!("wallflex: {error}"))
            .ok()
    });
    dashboard.set_players(players.collect());
}

/// Gives the visualizers and the panel the looks `settings` ask for, for a
/// preview on a monitor `height` pixels tall.
fn preview_looks(
    dashboard: &mut widgets::Dashboard,
    settings: &config::Settings,
    height: u32,
) {
    preview_players(dashboard, &settings.players, height);
    if let Some(monitor) = &settings.monitor {
        // It has said why if it couldn't; the panel shows without.
        let _ = preview_monitor(dashboard, monitor, height);
    }
}

/// Renders the widgets with live readings, as they'd look on a monitor
/// `height` pixels tall, and saves them as a BMP at `path` (or, for
/// `--widget all`, one see-through BMP per widget and look in the folder
/// `path`). With `--config`, that file's panel parts, graph length and
/// background apply.
fn preview(height: u32, path: &str, options: &Options) -> ExitCode {
    use args::PreviewWidget;
    use widgets::{BookLook, CameraLook, ClockLook, WeatherLook, Widget};
    let settings = match options.config.as_ref().map(|_| load_settings(options))
    {
        Some(Ok(settings)) => Some(settings),
        Some(Err(error)) => {
            eprintln!("wallflex: {error}");
            return ExitCode::FAILURE;
        }
        None => None,
    };
    load_styles(options);
    let mut sensors = win32::sensors::Sensors::new();
    let mut dashboard = widgets::Dashboard::default();
    dashboard.set_time(win32::clock::now());
    if let Some(settings) = &settings {
        dashboard.set_parts(settings.parts.clone());
        dashboard.set_net_seconds(settings.net_seconds);
        let lineup = settings.lineup.clone();
        dashboard.tvs.set_tunings(lineup.recall(None));
        dashboard.tvs.set_channels(lineup.channels);
    }
    let tv = settings
        .as_ref()
        .map_or_else(|| Some(tv::default_choice()), |s| s.tv.clone());
    if let Some(tv) = tv {
        // It has said why if it couldn't; the video shows without.
        let _ = preview_tv(&mut dashboard, &tv, height);
    }
    if let Some(settings) = &settings {
        preview_looks(&mut dashboard, settings, height);
    }
    for _ in 0..PREVIEW_READINGS {
        dashboard.update(sensors.sample());
        std::thread::sleep(SENSOR_WARMUP);
    }
    dashboard.settle();
    // A transparent background previews on black, as it'd look over a
    // dark wallpaper.
    let background = options
        .background
        .or(settings.as_ref().and_then(|s| match s.background {
            backdrop::Background::Color(color) => Some(color),
            backdrop::Background::Transparent => None,
        }))
        .unwrap_or(color::Rgb::BLACK);
    let widget = match options.widget {
        PreviewWidget::Panel => Widget::Panel(0),
        PreviewWidget::Cpu => Widget::Cpu,
        PreviewWidget::Network => Widget::Network,
        PreviewWidget::Gpus => Widget::Gpus,
        PreviewWidget::Info => Widget::Info,
        PreviewWidget::Guides => Widget::Guides(BookLook::Icon),
        PreviewWidget::Settings => Widget::Settings(BookLook::Icon),
        PreviewWidget::Camera => Widget::Camera(CameraLook::Wall),
        PreviewWidget::Clock => Widget::Clock(ClockLook::default()),
        PreviewWidget::Prop(prop) => {
            preview_props(&mut dashboard, height);
            Widget::Prop(prop, 0)
        }
        PreviewWidget::Weather => {
            dashboard.weather = weather::Weather::sample();
            Widget::Weather(WeatherLook::Paper)
        }
        PreviewWidget::Youtube => {
            dashboard.show_visualizer_demo();
            Widget::Youtube(widgets::YOUTUBE_DEFAULT_WIDTH, 0)
        }
        PreviewWidget::Visualizer => {
            dashboard.show_visualizer_demo();
            // The first one in the config, plain or not.
            settings
                .iter()
                .flat_map(|s| &s.layouts)
                .flat_map(|layout| &layout.widgets)
                .map(|placement| placement.widget)
                .find(|widget| matches!(widget, Widget::Visualizer(_)))
                .unwrap_or(Widget::Visualizer(0))
        }
        PreviewWidget::Discord
        | PreviewWidget::DiscordAvatars
        | PreviewWidget::DiscordInbox => {
            dashboard.show_discord_demo(match options.widget {
                PreviewWidget::DiscordAvatars => widgets::Demo::Avatars,
                PreviewWidget::DiscordInbox => widgets::Demo::Inbox,
                _ => widgets::Demo::Names,
            });
            fetch_preview_images(&mut dashboard);
            Widget::Discord
        }
        PreviewWidget::All => {
            let base = base_dir(options);
            return preview_all(&mut dashboard, base.as_deref(), height, path);
        }
    };
    if save_preview(&dashboard, widget, height, Some(background), path) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Most single GPUs `--widget all` saves (`gpu1.bmp` and up).
const PREVIEW_MAX_GPUS: usize = 8;

/// The ones of `plain` that can be on a pane, on each, with their names.
fn on_panes(
    plain: &[(String, widgets::Widget)],
) -> Vec<(String, widgets::Widget)> {
    let mut all = Vec::new();
    for (name, widget) in plain {
        let Some(content) = widgets::Content::of(*widget) else {
            continue;
        };
        for glass in widgets::Glass::all() {
            let name = format!("{name}-{}", glass.name());
            all.push((name, widgets::Widget::Pane(content, glass)));
        }
    }
    all
}

/// The guides, settings and camera in the looks of [`widgets::Gel`], and the
/// weather on each pane, with their names.
fn preview_gels() -> Vec<(String, widgets::Widget)> {
    use widgets::{BookLook, CameraLook, Gel, Glass, WeatherLook, Widget};
    let mut all = Vec::new();
    for gel in Gel::all() {
        for (name, widget) in [
            ("guides", Widget::Guides(BookLook::Gel(gel))),
            ("settings", Widget::Settings(BookLook::Gel(gel))),
            ("camera", Widget::Camera(CameraLook::Gel(gel))),
        ] {
            all.push((format!("{name}-{}", gel.names().0), widget));
        }
    }
    for glass in Glass::all() {
        let widget = Widget::Weather(WeatherLook::Pane(glass));
        all.push((format!("weather-{}", glass.name()), widget));
    }
    all
}

/// `--widget all`: saves every widget into the folder `dir`, as
/// `panel.bmp`, `cpu.bmp`, ..., `gpu1.bmp` for each GPU, see-through
/// around their shapes, with the visualizer and Discord showing sample
/// data (no avatars, so it's quick). The plain names are the plain looks;
/// the others are `visualizer-turntable.bmp`, `youtube-vintage.bmp`,
/// `panel-crt.bmp` and so on, with the user's own from `base`. Widgets
/// with nothing to show are left out.
fn preview_all(
    dashboard: &mut widgets::Dashboard,
    base: Option<&std::path::Path>,
    height: u32,
    dir: &str,
) -> ExitCode {
    use widgets::{BookLook, CameraLook, ClockLook, WeatherLook, Widget};
    if let Err(error) = std::fs::create_dir_all(dir) {
        eprintln!("wallflex: can't make {dir}: {error}");
        return ExitCode::FAILURE;
    }
    let choice = |name: &str| {
        let mut choice = skin::Choice::named(name);
        if let Some(base) = base {
            choice.set_base_dir(base);
        }
        choice
    };
    let players: Vec<skin::Choice> = deck::list(base)
        .iter()
        .map(|(name, _)| choice(name))
        .collect();
    preview_players(dashboard, &players, height);
    dashboard.show_visualizer_demo();
    dashboard.show_discord_demo(widgets::Demo::Names);
    dashboard.weather = weather::Weather::sample();
    dashboard.set_monitor(None);
    dashboard.tvs.set_tv(None);
    let youtube = Widget::Youtube(widgets::YOUTUBE_DEFAULT_WIDTH, 0);
    let mut all = vec![
        ("panel".to_owned(), Widget::Panel(0)),
        ("cpu".to_owned(), Widget::Cpu),
        ("network".to_owned(), Widget::Network),
        ("gpus".to_owned(), Widget::Gpus),
        ("info".to_owned(), Widget::Info),
        ("visualizer".to_owned(), Widget::Visualizer(0)),
        ("discord".to_owned(), Widget::Discord),
        ("guides".to_owned(), Widget::Guides(BookLook::Icon)),
        ("clock".to_owned(), Widget::Clock(ClockLook::default())),
        ("guides-book".to_owned(), Widget::Guides(BookLook::Book)),
        ("settings".to_owned(), Widget::Settings(BookLook::Icon)),
        ("settings-book".to_owned(), Widget::Settings(BookLook::Book)),
        ("youtube".to_owned(), youtube),
    ];
    for (number, index) in (1_u32..).zip(0..PREVIEW_MAX_GPUS) {
        all.push((format!("gpu{number}"), Widget::Gpu(index)));
    }
    for (number, player) in (1_u8..).zip(&players) {
        let name = format!("visualizer-{}", player.name());
        all.push((name, Widget::Visualizer(number)));
    }
    for (opener, widget) in [
        ("guides-hologram", Widget::Guides(BookLook::Hologram)),
        ("settings-hologram", Widget::Settings(BookLook::Hologram)),
        ("camera", Widget::Camera(CameraLook::Wall)),
        ("camera-hologram", Widget::Camera(CameraLook::Hologram)),
        ("weather", Widget::Weather(WeatherLook::Paper)),
    ] {
        all.push((opener.to_owned(), widget));
    }
    all.extend(preview_gels());
    preview_props(dashboard, height);
    all.extend(widgets::Prop::all().into_iter().map(
        |(prop, kind, style, _)| {
            let name = match style {
                skin::NONE => kind.to_owned(),
                style => format!("{kind}-{style}"),
            };
            (name, Widget::Prop(prop, 0))
        },
    ));
    all.extend(on_panes(&all));
    for ((name, _), look) in ClockLook::all() {
        all.push((format!("clock-{name}"), Widget::Clock(look)));
    }
    let save = |dashboard: &widgets::Dashboard, name: &str, widget| {
        let (width, height_units) = dashboard.size(widget);
        if width <= 0.0 || height_units <= 0.0 {
            return true;
        }
        let path = std::path::Path::new(dir).join(format!("{name}.bmp"));
        let path = path.to_string_lossy();
        save_preview(dashboard, widget, height, None, &path)
    };
    let mut ok = true;
    for (name, widget) in all {
        ok &= save(dashboard, &name, widget);
    }
    // A look that can't be read is left out; it has said why.
    for (name, _) in tv::list(base) {
        if preview_tv(dashboard, &choice(&name), height) {
            ok &= save(dashboard, &format!("youtube-{name}"), youtube);
        }
    }
    for (name, _) in crt::list(base) {
        if preview_monitor(dashboard, &choice(&name), height) {
            ok &= save(dashboard, &format!("panel-{name}"), Widget::Panel(0));
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Renders one widget and saves it as a BMP at `path`, see-through
/// without a `background`. Says what went wrong on stderr and returns
/// false if it couldn't.
fn save_preview(
    dashboard: &widgets::Dashboard,
    widget: widgets::Widget,
    height: u32,
    background: Option<color::Rgb>,
    path: &str,
) -> bool {
    let image = win32::paint::preview(dashboard, widget, height, background)
        .and_then(|(w, h, pixels)| match background {
            Some(_) => bmp::encode(w, h, &pixels),
            None => bmp::encode_alpha(w, h, &pixels),
        });
    let Some(image) = image else {
        eprintln!("wallflex: couldn't render the preview");
        return false;
    };
    match std::fs::write(path, image) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("wallflex: can't write {path}: {error}");
            false
        }
    }
}

/// Longest wait for `--preview`'s pictures.
const PREVIEW_IMAGE_WAIT: Duration = Duration::from_secs(10);
/// How often `--preview` checks for them.
const PREVIEW_IMAGE_POLL: Duration = Duration::from_millis(100);

/// Downloads the pictures the preview's sample data uses, waiting up to
/// [`PREVIEW_IMAGE_WAIT`].
fn fetch_preview_images(dashboard: &mut widgets::Dashboard) {
    let wanted = dashboard.wanted_images();
    // No window to notify: the preview checks for itself.
    let mut fetcher = win32::images::ImageFetcher::start(
        windows::Win32::Foundation::HWND::default(),
        0,
    );
    for url in &wanted {
        fetcher.fetch(url);
    }
    let start = std::time::Instant::now();
    let mut received = 0;
    while received < wanted.len() && start.elapsed() < PREVIEW_IMAGE_WAIT {
        std::thread::sleep(PREVIEW_IMAGE_POLL);
        for (url, image) in fetcher.take_ready() {
            dashboard.add_image(url, image);
            received = received.saturating_add(1);
        }
    }
    crate::log!("preview: {received} of {} pictures", wanted.len());
}
