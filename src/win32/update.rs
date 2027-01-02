//! Asks GitHub once a day whether a newer Wallflex is out, on a thread
//! that only lives as long as that takes. Nothing runs in between: the
//! sensor tick asks whether it's due.
//!
//! [`install`] downloads the newer version's setup, checks it against the
//! SHA-256 GitHub gives, and runs it. The setup closes Wallflex, replaces it
//! and starts it again (`/RELAUNCH=1`, in `installer\wallflex.iss`).

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

use super::hash::Sha256;
use super::{http, struct_size};
use crate::log;
use crate::update::{self, Newer, Version};

/// Stack size for the thread.
const THREAD_STACK: usize = 512 * 1024;
/// How long after starting to ask first: at sign-in the network may not
/// be up yet, and the PC is busy.
const FIRST: Duration = Duration::from_secs(60);
/// How long an answer is good for.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How soon to try again after it failed.
const RETRY: Duration = Duration::from_secs(60 * 60);
/// The answer to a good request.
const HTTP_OK: u32 = 200;
/// Folder the setup is downloaded to, in the temporary one.
const FOLDER: &str = "wallflex-update";
/// How long a downloaded setup is left alone: it may have only just been
/// started, by this copy or by the settings app.
const SETUP_KEPT: Duration = Duration::from_secs(60 * 60);
/// Largest setup accepted, so a bad answer can't fill the disk.
const MAX_SETUP: usize = 256 * 1024 * 1024;
/// The uninstaller the setup puts next to the exe; a copy from the zip has
/// none, and the setup would install a second Wallflex beside it.
const UNINSTALLER: &str = "unins000.exe";
/// What the setup is told: only show how far it is, leave "Start with
/// Windows" as it is now, and start Wallflex afterwards.
const SETUP_OPTIONS: &str = "/SILENT /SUPPRESSMSGBOXES /NORESTART \
                             /MERGETASKS=\"!startup\" /RELAUNCH=1";

/// The newer version, if there is one, or what went wrong.
type Found = Result<Option<Newer>, String>;
/// Where a thread leaves what it found.
type Answer = Arc<Mutex<Option<Found>>>;

/// Knows whether there's a newer version.
#[derive(Default)]
pub struct Checker {
    /// The thread's answer, while one is at it.
    answer: Option<Answer>,
    /// When to ask next; `None` until the first [`Checker::tick`].
    due: Option<Instant>,
    /// The newer version, if there is one.
    newest: Option<Version>,
}

impl Checker {
    /// Takes in an answer that's here, and asks again if it's time to.
    /// With checking turned off (`on` is false) it forgets everything and
    /// asks nothing.
    pub fn tick(&mut self, on: bool) {
        if !on {
            *self = Self::default();
            return;
        }
        let now = Instant::now();
        if let Some(found) = self.take() {
            let wait = match found {
                Ok(newest) => {
                    let newest = newest.map(|newer| newer.version);
                    if let Some(version) = newest
                        && newest != self.newest
                    {
                        log!("Wallflex {version} is out");
                    }
                    self.newest = newest;
                    EVERY
                }
                Err(error) => {
                    log!("can't check for a newer version: {error}");
                    RETRY
                }
            };
            self.due = now.checked_add(wait);
        }
        match self.due {
            None => self.due = now.checked_add(FIRST),
            Some(due) if now >= due && self.answer.is_none() => {
                self.due = now.checked_add(RETRY);
                self.ask();
            }
            Some(_) => {}
        }
    }

    /// The newer version, if there is one.
    pub fn newest(&self) -> Option<Version> {
        self.newest
    }

    /// Starts a thread that asks.
    fn ask(&mut self) {
        let answer = Answer::default();
        let theirs = Arc::clone(&answer);
        let started = thread::Builder::new()
            .name("update".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                clear_old(&folder(), SETUP_KEPT);
                let found = fetch();
                if let Ok(mut slot) = theirs.lock() {
                    *slot = Some(found);
                }
            });
        match started {
            Ok(_) => self.answer = Some(answer),
            Err(error) => log!("can't start the update thread: {error}"),
        }
    }

    /// The answer, if it's here.
    fn take(&mut self) -> Option<Found> {
        let found = self.answer.as_ref()?.lock().ok()?.take()?;
        self.answer = None;
        Some(found)
    }
}

/// Where a thread leaves why installing failed; `None` in it if it didn't.
type Outcome = Arc<Mutex<Option<Result<(), String>>>>;

/// Installs the newer version when asked to.
#[derive(Default)]
pub struct Installer {
    /// The thread's outcome, while one is at it.
    outcome: Option<Outcome>,
}

impl Installer {
    /// Whether the setup is being downloaded.
    pub fn busy(&self) -> bool {
        self.outcome.is_some()
    }

    /// Starts installing, on a thread. `message` is posted to `notify` when
    /// the setup runs or it failed; collect which with [`Installer::take`].
    /// Returns whether it started.
    pub fn start(&mut self, (notify, message): (HWND, u32)) -> bool {
        if self.busy() {
            return false;
        }
        let outcome = Outcome::default();
        let theirs = Arc::clone(&outcome);
        let notify = notify.0.expose_provenance();
        let started = thread::Builder::new()
            .name("install".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let done = install();
                if let Ok(mut slot) = theirs.lock() {
                    *slot = Some(done);
                }
                let hwnd = HWND(std::ptr::with_exposed_provenance_mut(notify));
                // SAFETY: posting to a window that's gone just fails.
                let _ = unsafe {
                    PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0))
                };
            });
        match started {
            Ok(_) => {
                self.outcome = Some(outcome);
                true
            }
            Err(error) => {
                log!("can't start the install thread: {error}");
                false
            }
        }
    }

    /// How it went, once it's known.
    pub fn take(&mut self) -> Option<Result<(), String>> {
        let done = self.outcome.as_ref()?.lock().ok()?.take()?;
        self.outcome = None;
        Some(done)
    }
}

/// This exe's folder, if the setup installed it there, so that it can
/// replace it.
fn installed_in() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join(UNINSTALLER).is_file().then(|| dir.to_path_buf())
}

/// Whether [`install`] can replace this copy.
pub fn can_install() -> bool {
    installed_in().is_some()
}

/// Where the setup is downloaded to.
fn folder() -> PathBuf {
    std::env::temp_dir().join(FOLDER)
}

/// Deletes the files in `folder` that are older than `age`: setups can't
/// delete themselves. One that won't go is left for the next time.
fn clear_old(folder: &Path, age: Duration) {
    let Ok(files) = std::fs::read_dir(folder) else {
        return;
    };
    for file in files.flatten() {
        let modified = file.metadata().and_then(|data| data.modified());
        let old = modified
            .is_ok_and(|at| at.elapsed().is_ok_and(|elapsed| elapsed >= age));
        if old {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// Downloads the newer version's setup, checks it and runs it. Blocks until
/// it runs; it then closes this copy.
///
/// # Errors
///
/// A message when there's nothing newer, this copy isn't from the setup, or
/// the download fails or isn't what GitHub says it should be.
pub fn install() -> Result<(), String> {
    let dir = installed_in().ok_or("this copy isn't from the setup")?;
    let newer = fetch()?.ok_or("this is the newest version")?;
    let digest = newer.digest.ok_or("GitHub gives no checksum for it")?;
    let setup = download(newer.version, &digest)?;
    run_setup(&setup, &dir)
}

/// Downloads the setup of `version` and returns where it is, if its SHA-256
/// is `digest`. Otherwise it's deleted.
fn download(version: Version, digest: &str) -> Result<PathBuf, String> {
    let folder = folder();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join(version.setup());
    // Shared with nobody, so a second download can't mix with this one.
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .open(&path)
        .map_err(|e| format!("can't write {}: {e}", path.display()))?;
    let saved = save(version, &mut file);
    drop(file);
    let problem = match saved {
        Ok(hash) if hash == digest => return Ok(path),
        Ok(_) => "the download doesn't match its checksum".to_owned(),
        Err(error) => error,
    };
    // Best effort: a later check deletes it.
    let _ = std::fs::remove_file(&path);
    Err(problem)
}

/// Downloads the setup of `version` into `file`. Returns its SHA-256.
fn save(version: Version, file: &mut File) -> Result<String, String> {
    let mut hash = Sha256::new()?;
    let mut left = MAX_SETUP;
    http::download(update::DOWNLOAD_HOST, &version.setup_path(), |chunk| {
        left = left.checked_sub(chunk.len()).ok_or("it's too large")?;
        hash.add(chunk)?;
        file.write_all(chunk).map_err(|e| e.to_string())
    })?;
    file.sync_all().map_err(|e| e.to_string())?;
    hash.finish()
}

/// Runs `setup` to replace the copy in `dir`. By the shell, which doesn't
/// pass on our handles: the settings app waits for its pipe to us to close.
fn run_setup(setup: &Path, dir: &Path) -> Result<(), String> {
    let options = format!("{SETUP_OPTIONS} /DIR=\"{}\"", dir.display());
    let setup = HSTRING::from(setup.as_os_str());
    let options = HSTRING::from(options);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: struct_size::<SHELLEXECUTEINFOW>(),
        // Not in the background: `--update` exits straight afterwards, and
        // the setup would never start.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(setup.as_ptr()),
        lpParameters: PCWSTR(options.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` has its size set, and its strings are null-terminated
    // and outlive the call.
    unsafe { ShellExecuteExW(&raw mut info) }
        .map_err(|e| format!("can't run the setup: {}", e.message()))
}

/// Asks GitHub for the newer version, if there is one. Blocks. Nothing
/// about the PC or its owner is sent.
///
/// # Errors
///
/// A message when GitHub can't be reached or its answer can't be read.
pub fn fetch() -> Found {
    let answer =
        http::request("GET", update::HOST, update::PATH, update::HEADERS, &[])?;
    match answer.status {
        HTTP_OK => update::newer(&answer.body),
        status => Err(format!("GitHub answered {status}")),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Checker, SETUP_KEPT, clear_old, download, fetch};
    use crate::update;

    #[test]
    fn nothing_is_asked_at_first_or_when_off() {
        let mut checker = Checker::default();
        checker.tick(true);
        assert!(checker.due.is_some() && checker.answer.is_none());
        checker.tick(false);
        assert!(checker.due.is_none() && checker.newest().is_none());
    }

    #[test]
    fn only_old_setups_are_cleared() {
        let name = format!("wallflex-update-test-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let setup = dir.join("setup.exe");
        std::fs::write(&setup, "x").unwrap();
        clear_old(&dir, SETUP_KEPT);
        assert!(setup.is_file());
        clear_old(&dir, Duration::ZERO);
        assert!(!setup.exists());
        std::fs::remove_dir(&dir).unwrap();
        clear_old(&dir, Duration::ZERO);
    }

    /// Needs the internet: `cargo test asks_github -- --ignored`.
    #[test]
    #[ignore = "asks GitHub"]
    fn asks_github() {
        fetch().unwrap();
    }

    /// Downloads a setup (31 MB) without running it:
    /// `cargo test downloads_a_setup -- --ignored`.
    #[test]
    #[ignore = "downloads a setup from GitHub"]
    fn downloads_a_setup() {
        let digest = "f978237168b52a22a45379ee0151e2a1\
                      769b0631c5b1d80229d1006400153a1c";
        let body = br#"{"tag_name": "v0.11.0"}"#;
        let version = update::newer_than("0.0.1", body).unwrap().unwrap();
        let wrong = download(version.version, "0").unwrap_err();
        assert!(wrong.contains("checksum"), "{wrong}");
        let path = download(version.version, digest).unwrap();
        assert!(path.is_file());
        std::fs::remove_file(path).unwrap();
    }
}
