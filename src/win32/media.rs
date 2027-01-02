//! Watches what's playing through Windows' media controls (the sessions
//! the volume flyout shows), on its own thread. Every couple of seconds
//! it picks the session to show (see [`crate::media::pick`]); when the
//! song changes it fetches the thumbnail and tells the UI. It also has the
//! music app do what the record and tape players' buttons say.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as MediaSession,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, IWICImagingFactory,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance,
    CoInitializeEx, IStream,
};
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::Result;

use super::images::decode_stream;
use crate::image::Image;
use crate::log;
use crate::media::{
    AppCommand, AppState, MediaChange, NowPlaying, Session, Timeline, Works,
    artist_of, pick, pick_app,
};

/// Stack size for the watcher thread.
const THREAD_STACK: usize = 512 * 1024;
/// How often the sessions are checked.
const CHECK_EVERY: Duration = Duration::from_secs(2);
/// How long after a command they're checked: apps take a moment to say
/// what they did.
const SETTLE: Duration = Duration::from_millis(400);
/// Windows' units of time in a nanosecond: one is this many.
const NANOS_PER_TICK: u128 = 100;
/// From 1601, where Windows' time starts, to 1970, in those units.
const TICKS_TO_1970: i64 = 116_444_736_000_000_000;
/// Milliseconds in a second.
const MS_PER_SECOND: i32 = 1_000;
/// Thumbnails are decoded at this size (pixels), enough for 4K.
const THUMBNAIL_PX: u32 = 256;

/// The only app the tests work: never whatever the user is listening to.
const TEST_APP: &str = "powershell.exe";

/// What the watcher shares with the UI.
#[derive(Default)]
struct Shared {
    /// The latest change, waiting for the UI.
    latest: Mutex<Option<MediaChange>>,
    /// What the music app does, if that's new.
    app: Mutex<Option<AppState>>,
}

/// The running watcher; stopped on drop.
pub struct MediaWatcher {
    /// Shared with the thread.
    shared: Arc<Shared>,
    /// What the players work, which decides what shows.
    works: Works,
    /// Where commands for the music app go; dropping it stops the thread.
    commands: Option<Sender<AppCommand>>,
    /// The thread, joined on drop.
    thread: Option<JoinHandle<()>>,
}

impl MediaWatcher {
    /// Starts watching. Each change is announced by posting `message` to
    /// `notify`; collect it with [`MediaWatcher::take`] and
    /// [`MediaWatcher::take_app`].
    pub fn start(notify: HWND, message: u32, works: Works) -> Self {
        let (commands, orders) = mpsc::channel();
        let shared = Arc::new(Shared::default());
        let theirs = Arc::clone(&shared);
        let notify = notify.0.expose_provenance();
        let thread = thread::Builder::new()
            .name("media".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                run(&theirs, &orders, works, &|| post(notify, message));
            });
        let thread = match thread {
            Ok(thread) => Some(thread),
            Err(error) => {
                log!("can't start the media thread: {error}");
                None
            }
        };
        Self {
            shared,
            works,
            commands: Some(commands),
            thread,
        }
    }

    /// What it was started for the players to work.
    pub fn works(&self) -> Works {
        self.works
    }

    /// Has the music app do `command`.
    pub fn send(&self, command: AppCommand) {
        if let Some(commands) = &self.commands {
            // Without the thread there's no app either.
            let _ = commands.send(command);
        }
    }

    /// What the music app does, if that's new.
    pub fn take_app(&self) -> Option<AppState> {
        self.shared.app.lock().ok()?.take()
    }

    /// The latest change, if there's one waiting.
    pub fn take(&self) -> Option<MediaChange> {
        self.shared.latest.lock().ok()?.take()
    }
}

impl Drop for MediaWatcher {
    fn drop(&mut self) {
        self.commands = None;
        if let Some(thread) = self.thread.take() {
            // It was waiting for just that.
            let _ = thread.join();
        }
    }
}

/// The thread: checks the sessions, and passes on `orders`, until their
/// sender is gone.
fn run(
    shared: &Shared,
    orders: &Receiver<AppCommand>,
    works: Works,
    notify: &dyn Fn(),
) {
    // SAFETY: once per thread, before any COM or WinRT call.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // SAFETY: creates WIC's factory, an in-process COM object.
    let factory: Option<IWICImagingFactory> = unsafe {
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
    }
    .ok();
    let manager = SessionManager::RequestAsync().and_then(|op| op.join());
    let manager = match manager {
        Ok(manager) => manager,
        Err(error) => {
            log!("media: can't watch what's playing ({})", error.message());
            return;
        }
    };
    let mut watch = Watch {
        manager,
        factory,
        works,
        shown: None,
        app: None,
        last: None,
        sent: None,
        told: None,
        grabbed: None,
    };
    let mut wait = Duration::ZERO;
    loop {
        match orders.recv_timeout(wait) {
            Ok(command) => {
                watch.obey(command);
                // The UI may have guessed what it would do.
                watch.told = None;
                wait = SETTLE;
            }
            Err(RecvTimeoutError::Timeout) => {
                if watch.check(shared) {
                    notify();
                }
                wait = CHECK_EVERY;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// What the thread keeps between looks.
struct Watch {
    /// Gives the sessions.
    manager: SessionManager,
    /// Decodes thumbnails.
    factory: Option<IWICImagingFactory>,
    /// What the players work.
    works: Works,
    /// What was last shown.
    shown: Option<Session>,
    /// The music app's session.
    app: Option<MediaSession>,
    /// The id of the last music app there was.
    last: Option<String>,
    /// Where the music app was sent, and when.
    sent: Option<(i64, i64)>,
    /// What the UI was last told it does.
    told: Option<AppState>,
    /// The session whose record is held, whether it played, and where it
    /// was.
    grabbed: Option<(MediaSession, bool, i64)>,
}

impl Watch {
    /// Looks at the sessions. Returns whether there's something new for
    /// the UI.
    fn check(&mut self, shared: &Shared) -> bool {
        let sessions = read_sessions(&self.manager);
        let details: Vec<Session> =
            sessions.iter().map(|(s, _)| s.clone()).collect();
        let app = pick_app(&details, self.last.as_deref())
            .and_then(|at| sessions.get(at));
        let id = app.map(|(details, _)| details.app.as_str());
        if id != self.last.as_deref() {
            self.sent = None;
        }
        let state = AppState(app.map(|(details, _)| {
            let line = details.timeline.map(|line| line.sent(self.sent));
            let details = Session {
                timeline: line,
                ..details.clone()
            };
            details.track(now())
        }));
        self.app = app.map(|(_, session)| session.clone());
        if let Some((details, _)) = app {
            self.last = Some(details.app.clone());
        }
        let news = self.told != Some(state);
        if news && let Ok(mut latest) = shared.app.lock() {
            *latest = Some(state);
            self.told = Some(state);
        }
        let best = pick(&details, self.works, self.last.as_deref()).cloned();
        let change = self.change(best.as_ref(), &sessions);
        self.shown = best;
        let changed = change.is_some();
        if let Some(change) = change {
            hand_over(shared, change);
        }
        news || changed
    }

    /// What's new now that `best` is the one of the `sessions` to show.
    fn change(
        &self,
        best: Option<&Session>,
        sessions: &[(Session, MediaSession)],
    ) -> Option<MediaChange> {
        match (best, &self.shown) {
            (None, None) => None,
            (None, Some(_)) => Some(MediaChange::Nothing),
            (Some(b), Some(s)) if b.same_song(s) => (b.playing != s.playing)
                .then_some(MediaChange::Playing(b.playing)),
            (Some(b), _) => {
                let session = sessions.iter().find(|(s, _)| s == b);
                Some(MediaChange::Song(NowPlaying {
                    title: b.title.clone(),
                    artist: b.artist.clone(),
                    playing: b.playing,
                    thumbnail: session.and_then(|(_, session)| {
                        thumbnail(session, self.factory.as_ref())
                    }),
                }))
            }
        }
    }

    /// Has the music app do `command`.
    fn obey(&mut self, command: AppCommand) {
        let done = match command {
            AppCommand::LetGo(ms) => self.let_go(ms),
            command => match self.app.clone() {
                Some(app) => self.tell(&app, command),
                // It was closed just now.
                None => return,
            },
        };
        match done {
            Ok(true) => {}
            Ok(false) => log!("media: the app refused {command:?}"),
            Err(error) => {
                log!("media: {command:?} failed ({})", error.message());
            }
        }
    }

    /// Has `app` do `command`. Returns whether it did.
    fn tell(
        &mut self,
        app: &MediaSession,
        command: AppCommand,
    ) -> Result<bool> {
        match command {
            AppCommand::Play => self.play(app, self.place(app)),
            AppCommand::Pause => self.pause(app),
            AppCommand::Step(way) => self.step(app, way),
            AppCommand::Skip(seconds) => {
                let ms = seconds.saturating_mul(MS_PER_SECOND);
                if can_seek(app) && self.seek(app, self.place(app), ms)? {
                    return Ok(true);
                }
                self.step(app, seconds.signum())
            }
            AppCommand::Grab => {
                let plays = is_playing(app);
                self.grabbed = Some((app.clone(), plays, self.place(app)));
                if plays { self.pause(app) } else { Ok(true) }
            }
            // Only the one that was held can be let go.
            AppCommand::LetGo(ms) => self.let_go(ms),
        }
    }

    /// The held record was let go, turned on by `ms`: its app goes there,
    /// and plays on if it did before.
    fn let_go(&mut self, ms: i32) -> Result<bool> {
        let Some((app, plays, from)) = self.grabbed.take() else {
            return Ok(true);
        };
        // Playing on matters more than from where.
        let moved = if can_seek(&app) {
            self.seek(&app, from, ms)
        } else {
            Ok(true)
        };
        if plays && !self.play(&app, self.place(&app))? {
            return Ok(false);
        }
        moved
    }

    /// Plays `app`, which is at `place`.
    fn play(&mut self, app: &MediaSession, place: i64) -> Result<bool> {
        let done = app.TryPlayAsync()?.join()?;
        // Or the time it was paused would seem to have been played.
        self.note(place, done);
        Ok(done)
    }

    /// Pauses `app`.
    fn pause(&mut self, app: &MediaSession) -> Result<bool> {
        let place = self.place(app);
        let done = app.TryPauseAsync()?.join()?;
        self.note(place, done);
        Ok(done)
    }

    /// Goes to the song after in `app`, or before if `way` is negative.
    fn step(&mut self, app: &MediaSession, way: i32) -> Result<bool> {
        self.sent = None;
        if way < 0 {
            app.TrySkipPreviousAsync()?.join()
        } else {
            app.TrySkipNextAsync()?.join()
        }
    }

    /// Goes to `ms` milliseconds on from `from` in `app`.
    fn seek(&mut self, app: &MediaSession, from: i64, ms: i32) -> Result<bool> {
        let Some(line) = timeline(app) else {
            return Ok(false);
        };
        let to = line.moved(from, ms);
        let done = app.TryChangePlaybackPositionAsync(to)?.join()?;
        self.note(to, done);
        Ok(done)
    }

    /// Where `app` is now.
    fn place(&self, app: &MediaSession) -> i64 {
        timeline(app)
            .map_or(0, |line| line.sent(self.sent).at(is_playing(app), now()))
    }

    /// The music app is at `place` now, if it did as it was told.
    fn note(&mut self, place: i64, done: bool) {
        if done {
            self.sent = Some((place, now()));
        }
    }
}

/// The time now, as Windows counts it.
fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanos = since.unwrap_or_default().as_nanos();
    let ticks = nanos.checked_div(NANOS_PER_TICK).unwrap_or(0);
    i64::try_from(ticks)
        .unwrap_or(i64::MAX)
        .saturating_add(TICKS_TO_1970)
}

/// Whether `app` lets its place be changed.
fn can_seek(app: &MediaSession) -> bool {
    let controls = app.GetPlaybackInfo().and_then(|info| info.Controls());
    controls
        .and_then(|controls| controls.IsPlaybackPositionEnabled())
        .unwrap_or(false)
}

/// Whether `app` plays.
fn is_playing(app: &MediaSession) -> bool {
    app.GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == PlaybackStatus::Playing)
}

/// How far along `app` is, if it says.
fn timeline(app: &MediaSession) -> Option<Timeline> {
    let line = app.GetTimelineProperties().ok()?;
    Some(Timeline {
        start: line.StartTime().ok()?.Duration,
        end: line.EndTime().ok()?.Duration,
        position: line.Position().ok()?.Duration,
        updated: line.LastUpdatedTime().ok()?.UniversalTime,
    })
}

/// Leaves `change` for the UI. A play/pause change after a new song
/// still waiting just updates that song.
fn hand_over(shared: &Shared, change: MediaChange) {
    let Ok(mut latest) = shared.latest.lock() else {
        return;
    };
    *latest = match (latest.take(), change) {
        (Some(MediaChange::Song(mut song)), MediaChange::Playing(playing)) => {
            song.playing = playing;
            Some(MediaChange::Song(song))
        }
        (_, change) => Some(change),
    };
}

/// Every session with its details. Sessions that fail to answer are
/// left out.
fn read_sessions(manager: &SessionManager) -> Vec<(Session, MediaSession)> {
    let Ok(list) = manager.GetSessions() else {
        return Vec::new();
    };
    let count = list.Size().unwrap_or(0);
    (0..count)
        .filter_map(|index| {
            let session = list.GetAt(index).ok()?;
            let app = session.SourceAppUserModelId().ok()?.to_string();
            if cfg!(test) && app != TEST_APP {
                return None;
            }
            let playing = is_playing(&session);
            let properties =
                session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
            let title = properties.Title().ok()?.to_string();
            let artist = properties
                .Artist()
                .map(|a| artist_of(&app, &a.to_string()))
                .unwrap_or_default();
            Some((
                Session {
                    app,
                    playing,
                    title,
                    artist,
                    timeline: timeline(&session),
                },
                session,
            ))
        })
        .collect()
}

/// The session's album art or video thumbnail, if it has one.
fn thumbnail(
    session: &MediaSession,
    factory: Option<&IWICImagingFactory>,
) -> Option<Image> {
    let factory = factory?;
    let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let reference = properties.Thumbnail().ok()?;
    let stream = reference.OpenReadAsync().ok()?.join().ok()?;
    // SAFETY: wraps the WinRT stream in a COM IStream for WIC; plain
    // interface conversion.
    let stream: IStream =
        unsafe { CreateStreamOverRandomAccessStream(&stream) }.ok()?;
    decode_stream(factory, &stream, (THUMBNAIL_PX, THUMBNAIL_PX))
        .map_err(|error| log!("media: thumbnail: {error}"))
        .ok()
}

/// Posts `message` to the window at `notify`.
fn post(notify: usize, message: u32) {
    let hwnd = HWND(std::ptr::with_exposed_provenance_mut(notify));
    // SAFETY: posting is safe from any thread; plain values.
    let _ = unsafe { PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::{Child, Command};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::MediaWatcher;
    use crate::media::{AppCommand, AppState, Works};
    use crate::player::Track;
    use windows::Win32::Foundation::HWND;

    /// How long an app gets to do as it's told.
    const PATIENCE: Duration = Duration::from_secs(15);

    /// Waits for the app to be as `wanted`, and returns what it does.
    fn wait_for(
        watcher: &MediaWatcher,
        what: &str,
        wanted: impl Fn(Track) -> bool,
    ) -> Track {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            if let Some(AppState(Some(track))) = watcher.take_app()
                && wanted(track)
            {
                return track;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("{what}: it didn't");
    }

    /// A silent song, played by a script until this is dropped, and its
    /// file.
    struct Silence(Child, PathBuf);

    impl Silence {
        /// Starts it.
        fn start() -> Self {
            let root = env!("CARGO_MANIFEST_DIR");
            let name = format!("wallflex-silence-{}.wav", std::process::id());
            let wav = std::env::temp_dir().join(name);
            let script = format!(r"{root}\tools\silent-session.ps1");
            let script = Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(script)
                .arg("-Wav")
                .arg(&wav)
                .spawn();
            Self(script.unwrap(), wav)
        }
    }

    impl Drop for Silence {
        fn drop(&mut self) {
            // It ends by itself soon if this fails.
            let _ = self.0.kill();
            let _ = self.0.wait();
            // At worst it's left among the temporary files.
            let _ = std::fs::remove_file(&self.1);
        }
    }

    #[test]
    #[ignore = "needs Windows' media controls, and takes a while"]
    fn works_an_app() {
        let _silence = Silence::start();
        let watcher = MediaWatcher::start(HWND::default(), 0, Works::default());
        wait_for(&watcher, "play at first", |t| t.playing);
        watcher.send(AppCommand::Pause);
        let paused = wait_for(&watcher, "pause", |t| !t.playing);
        watcher.send(AppCommand::Skip(10));
        let on = wait_for(&watcher, "skip", |t| t.part > paused.part);
        watcher.send(AppCommand::Skip(10));
        let on = wait_for(&watcher, "skip again", |t| t.part > on.part);
        watcher.send(AppCommand::Skip(-10));
        wait_for(&watcher, "skip back", |t| t.part < on.part);
        watcher.send(AppCommand::Play);
        let plays = wait_for(&watcher, "play", |t| t.playing);
        watcher.send(AppCommand::Grab);
        wait_for(&watcher, "wait while held", |t| !t.playing);
        watcher.send(AppCommand::LetGo(20_000));
        wait_for(&watcher, "play on", |t| t.playing && t.part > plays.part);
    }
}
