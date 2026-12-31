//! The running video player (`wallflex-player.exe`): starts it, sends it
//! commands and notices when it ends. Dropping it closes the pipe it
//! listens to, which ends it; so does Wallflex exiting for any reason.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::desktop::{DesktopHost, Layout};
use crate::geometry::Rect;
use crate::log;
use crate::player::{Beat, Command, Report, Role, Shape};
use crate::source::Source;

/// The player, next to this exe.
const PLAYER_APP: &str = "wallflex-player.exe";
/// Stack size for the thread that waits for the player to end.
const THREAD_STACK: usize = 64 * 1024;

/// A running player.
pub struct Player {
    /// The process.
    child: Child,
    /// Its commands.
    commands: ChildStdin,
    /// What it has told us.
    reports: Receiver<Report>,
    /// Which `YouTube` widget it covers, counting across the monitors.
    spot: usize,
    /// Where it is, in desktop pixels.
    area: Rect,
    /// The pointer is over it.
    hovered: bool,
    /// Other windows cover it, so it doesn't draw.
    hidden: bool,
    /// It's showing an advert.
    advert: bool,
    /// The address it was last told to show.
    address: String,
    /// What it does while the TVs show the same.
    role: Role,
}

impl Player {
    /// Starts a player inside `host`, over widget number `spot` at
    /// `area`, cut to `shape`. Posts to `notify`, with its
    /// [id](Self::id) as the `WPARAM`: `ended` when it ends, and
    /// `told` when there's something for [`Self::reports`].
    ///
    /// # Errors
    ///
    /// Why it couldn't start (most likely it isn't installed).
    pub fn start(
        host: &DesktopHost,
        (spot, area, shape): (usize, Rect, Shape),
        (notify, ended, told): (HWND, u32, u32),
    ) -> Result<Self, String> {
        let mut command = std::process::Command::new(app()?);
        command
            .arg("--parent")
            .arg(host.parent.0.expose_provenance().to_string())
            .arg("--data")
            .arg(data_dir().ok_or("can't find %LOCALAPPDATA%")?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if host.layout == Layout::Raised {
            command
                .arg("--icons")
                .arg(host.icons.0.expose_provenance().to_string());
        }
        let mut child = command.spawn().map_err(|e| e.to_string())?;
        let (Some(commands), Some(output)) =
            (child.stdin.take(), child.stdout.take())
        else {
            return Err("the player has no pipes".to_owned());
        };
        let notify = notify.0.expose_provenance();
        let id = process_id(&child);
        let (sender, reports) = mpsc::channel();
        thread::Builder::new()
            .name("player".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let hwnd = HWND(std::ptr::with_exposed_provenance_mut(notify));
                let post = |message| {
                    // SAFETY: posting is safe from any thread. If the
                    // window is gone, Wallflex is closing and needn't
                    // know.
                    let _ = unsafe {
                        PostMessageW(Some(hwnd), message, WPARAM(id), LPARAM(0))
                    };
                };
                // Its output ends when it does.
                for line in BufReader::new(output).lines() {
                    let Ok(line) = line else {
                        break;
                    };
                    if let Ok(report) = line.parse::<Report>() {
                        // Nobody to tell: the TV was just turned off.
                        let _ = sender.send(report);
                        post(told);
                    } else {
                        log!("video player: {line}");
                    }
                }
                post(ended);
            })
            .map_err(|e| e.to_string())?;
        let mut player = Self {
            child,
            commands,
            reports,
            spot,
            area,
            hovered: false,
            hidden: false,
            advert: false,
            address: String::new(),
            role: Role::Alone,
        };
        player.place((spot, area, shape));
        Ok(player)
    }

    /// Sends a command.
    pub fn send(&mut self, command: &Command) {
        // A broken pipe means the player has ended; the message its
        // thread posts then cleans up.
        let _ = writeln!(self.commands, "{command}");
    }

    /// Shows this address.
    pub fn play(&mut self, address: String) {
        self.send(&Command::Play(address.clone()));
        self.address = address;
        self.advert = false;
    }

    /// The address it was last told to show.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Has it lead other players, follow one, or neither.
    pub fn set_role(&mut self, role: Role) {
        if role != self.role {
            self.role = role;
            self.send(&Command::Role(role));
        }
    }

    /// Tells it where the player it follows is. Nobody sees or hears it
    /// while other windows cover it, so it waits then.
    pub fn follow(&mut self, beat: Beat) {
        let playing = beat.playing && !self.hidden;
        self.send(&Command::Follow(Beat { playing, ..beat }));
    }

    /// Whether it's showing an advert, as far as it can tell.
    pub fn shows_advert(&self) -> bool {
        self.advert
    }

    /// What it has told us since the last call.
    pub fn reports(&mut self) -> Vec<Report> {
        let reports: Vec<_> = self.reports.try_iter().collect();
        for report in &reports {
            if let Report::Advert(on) = report {
                self.advert = *on;
            }
        }
        reports
    }

    /// Covers widget number `spot`, at `area`, cut to `shape`.
    pub fn place(&mut self, (spot, area, shape): (usize, Rect, Shape)) {
        self.spot = spot;
        self.area = area;
        let place = [area.left, area.top, area.width(), area.height()];
        self.send(&Command::Place(place, shape));
    }

    /// Where it is, in desktop pixels.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Notes whether other windows cover it: then it only plays the
    /// sound.
    pub fn set_hidden(&mut self, hidden: bool) {
        if hidden != self.hidden {
            self.hidden = hidden;
            self.send(&if hidden { Command::Hide } else { Command::Show });
        }
    }

    /// Which `YouTube` widget it covers.
    pub fn spot(&self) -> usize {
        self.spot
    }

    /// `point` (desktop pixels) from the player's top-left, if it's
    /// inside.
    fn inside(&self, point: POINT) -> Option<(i32, i32)> {
        self.area.contains(point.x, point.y).then(|| {
            (
                point.x.saturating_sub(self.area.left),
                point.y.saturating_sub(self.area.top),
            )
        })
    }

    /// Passes on a click at `point`. Returns whether it was the
    /// player's.
    pub fn click(&mut self, point: POINT) -> bool {
        let Some((x, y)) = self.inside(point) else {
            return false;
        };
        self.send(&Command::Click(x, y));
        true
    }

    /// Passes on a wheel turn at `point`. Returns whether it was the
    /// player's.
    pub fn scroll(&mut self, point: POINT, notches: i32) -> bool {
        let Some((x, y)) = self.inside(point) else {
            return false;
        };
        self.send(&Command::Scroll(x, y, notches));
        true
    }

    /// Passes on the pointer's position (`None`: over a window that's in
    /// front). Returns whether it's over the player.
    pub fn hover(&mut self, point: Option<POINT>) -> bool {
        let at = point.and_then(|point| self.inside(point));
        match at {
            Some((x, y)) => self.send(&Command::Move(x, y)),
            None if self.hovered => self.send(&Command::Leave),
            None => {}
        }
        self.hovered = at.is_some();
        self.hovered
    }

    /// Its process id, to tell its end from an earlier player's.
    pub fn id(&self) -> usize {
        process_id(&self.child)
    }

    /// Whether the process has ended.
    pub fn has_ended(&mut self) -> bool {
        // An error means there's no process left to ask about.
        !matches!(self.child.try_wait(), Ok(None))
    }
}

/// Opens `source`'s website in an ordinary window, where it can be
/// signed in to; the player on the TV is then signed in too.
///
/// # Errors
///
/// Why it couldn't start (most likely it isn't installed).
pub fn open_window(source: &Source) -> Result<(), String> {
    std::process::Command::new(app()?)
        .arg("--window")
        .arg(source.to_string())
        .arg("--data")
        .arg(data_dir().ok_or("can't find %LOCALAPPDATA%")?)
        .stdin(Stdio::null())
        // The settings app waits for this program's output to close.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The player's program.
fn app() -> Result<PathBuf, String> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(PLAYER_APP)))
        .filter(|app| app.is_file())
        .ok_or_else(|| format!("{PLAYER_APP} isn't installed"))
}

/// A process's id, as a `WPARAM` holds it.
fn process_id(child: &Child) -> usize {
    // usize is at least as big as u32 on Windows; 0 is never a player.
    usize::try_from(child.id()).unwrap_or(0)
}

/// Where the player's browser keeps its data. Not the guides reader's
/// folder: two programs can only share one with identical options.
fn data_dir() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local).join("Wallflex").join("WebView2Player"))
}
