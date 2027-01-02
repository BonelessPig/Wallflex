//! What's playing: Windows' media sessions (the ones its volume flyout
//! shows) and which to show when there are several. Playing beats
//! paused; music apps beat browsers (`YouTube` and other sites), which
//! beat everything else. Also which of them the record and tape players
//! work, the TV or an app, and what their buttons do to an app.

use crate::deck::{Button, Controls, Stop, Wind};
use crate::image::Image;
use crate::player::{PART_END, Track};

/// The app id of sessions from our own video player: its browser's. Any
/// other app made with `WebView2` has the same, so those can't be worked.
const OWN_APP: &str = "msedgewebview2";
/// In the Apple Music app's id.
const APPLE_MUSIC: &str = "applemusic";
/// What it puts between the artist and the album.
const ALBUM_DASH: &str = " \u{2014} ";
/// Seconds rewind and fast forward skip in an app.
const SKIP_SECONDS: i32 = 10;
/// Windows' units of time in a millisecond.
const TICKS_PER_MS: i64 = 10_000;

/// One media session, as Windows reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// The app's id, such as `Spotify.exe` or `MSEdge`.
    pub app: String,
    /// Whether it's playing (not paused or stopped).
    pub playing: bool,
    /// Song or video title.
    pub title: String,
    /// Artist or channel.
    pub artist: String,
    /// How far along it is, if the app says.
    pub timeline: Option<Timeline>,
}

/// How far along a session is, in Windows' units of 100 ns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timeline {
    /// Where it starts.
    pub start: i64,
    /// Where it ends.
    pub end: i64,
    /// Where it was when the app last said.
    pub position: i64,
    /// When that was, since 1601; 0 if it doesn't say.
    pub updated: i64,
}

impl Timeline {
    /// This, knowing it was `sent` to a place at a time: apps can take
    /// seconds to say so, or wait until they play.
    pub fn sent(self, sent: Option<(i64, i64)>) -> Self {
        match sent {
            Some((position, updated)) if updated > self.updated => Self {
                position,
                updated,
                ..self
            },
            _ => self,
        }
    }

    /// Where it is at the time `now`, if it has been `playing` since the
    /// app last said.
    pub fn at(&self, playing: bool, now: i64) -> i64 {
        let since = if playing && self.updated > 0 {
            now.saturating_sub(self.updated).max(0)
        } else {
            0
        };
        self.within(self.position.saturating_add(since))
    }

    /// The place `ms` milliseconds on from `position`, or back.
    pub fn moved(&self, position: i64, ms: i32) -> i64 {
        let by = i64::from(ms).saturating_mul(TICKS_PER_MS);
        self.within(position.saturating_add(by))
    }

    /// `position`, or the nearest place there is.
    fn within(&self, position: i64) -> i64 {
        position.min(self.end).max(self.start)
    }

    /// How much of it has played at `position`, up to [`PART_END`];
    /// `None` if it has no length, as a live stream.
    fn part(&self, position: i64) -> Option<u16> {
        let length = self.end.saturating_sub(self.start);
        let played = position.saturating_sub(self.start).max(0);
        let part = played
            .saturating_mul(i64::from(PART_END))
            .checked_div(length)
            .filter(|_| length > 0)?;
        u16::try_from(part).ok().map(|part| part.min(PART_END))
    }
}

/// What the record and tape players work (`[visualizer] works`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Works {
    /// Whatever is playing.
    #[default]
    Playing,
    /// Always the TV.
    Tv,
    /// Always the music app.
    App,
}

/// What a player works right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    /// Its TV.
    #[default]
    Tv,
    /// The music app, or a browser's page.
    App,
}

impl Works {
    /// What a player works while its TV plays or not (`None`: there's no
    /// TV), and the app plays or not (`None`: there's none). If both play
    /// it's the TV; if neither does, whichever did `last`.
    pub fn target(
        self,
        tv: Option<bool>,
        app: Option<bool>,
        last: Target,
    ) -> Target {
        match (self, tv, app) {
            (Self::App, ..)
            | (Self::Playing, None, Some(_))
            | (Self::Playing, Some(false), Some(true)) => Target::App,
            (Self::Playing, Some(false), Some(false)) => last,
            _ => Target::Tv,
        }
    }
}

/// What the music app does; `None`: there's none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppState(pub Option<Track>);

/// Something to have the music app do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppCommand {
    /// Play on.
    Play,
    /// Pause.
    Pause,
    /// Go on this many seconds; negative is back. An app that can't goes
    /// to the song after or before.
    Skip(i32),
    /// Go to the song after (1) or before (-1).
    Step(i32),
    /// Its record is held: wait.
    Grab,
    /// It was let go, turned on by this many milliseconds.
    LetGo(i32),
}

impl AppCommand {
    /// What a player's `button` does to an app that's `playing` or not.
    /// Apps can't be wound or closed, so those skip and pause.
    pub fn of(
        button: Button,
        controls: Controls,
        playing: bool,
    ) -> Option<Self> {
        let Controls { wind, stop, .. } = controls;
        let pause = match stop {
            Stop::Pause | Stop::Close => Self::Pause,
        };
        let go = |way: i32| match wind {
            Wind::Skip | Wind::Fast => {
                Self::Skip(SKIP_SECONDS.saturating_mul(way))
            }
            Wind::Video => Self::Step(way),
        };
        match button {
            Button::Play | Button::PlayStop if !playing => Some(Self::Play),
            Button::Stop | Button::PlayStop if playing => Some(pause),
            Button::Rewind => Some(go(-1)),
            Button::Forward => Some(go(1)),
            Button::Play | Button::Stop | Button::PlayStop | Button::Eject => {
                None
            }
        }
    }
}

/// What the visualizer shows under its bars.
pub struct NowPlaying {
    /// Song or video title.
    pub title: String,
    /// Artist or channel.
    pub artist: String,
    /// Whether it's playing (a paused one is shown dimmed).
    pub playing: bool,
    /// The album art or video thumbnail, if the app gives one.
    pub thumbnail: Option<Image>,
}

/// A change for the UI.
pub enum MediaChange {
    /// Nothing is playing any more.
    Nothing,
    /// A new song or video.
    Song(NowPlaying),
    /// The same one was paused (`false`) or resumed (`true`).
    Playing(bool),
}

impl Session {
    /// Whether `other` is the same song from the same app (playing or
    /// not).
    pub fn same_song(&self, other: &Self) -> bool {
        self.app == other.app
            && self.title == other.title
            && self.artist == other.artist
    }

    /// Whether it's our own video player's.
    pub fn is_own(&self) -> bool {
        self.app.to_lowercase().contains(OWN_APP)
    }

    /// Whether it plays and how far along it is at the time `now`.
    pub fn track(&self, now: i64) -> Track {
        let part = self
            .timeline
            .and_then(|line| line.part(line.at(self.playing, now)));
        Track {
            playing: self.playing,
            part,
        }
    }
}

/// Words in the ids of music apps.
const MUSIC_APPS: [&str; 15] = [
    "spotify",
    "music",
    "tidal",
    "deezer",
    "amazon",
    "foobar",
    "musicbee",
    "winamp",
    "itunes",
    "soundcloud",
    "pandora",
    "plexamp",
    "aimp",
    "qobuz",
    "audirvana",
];
/// Words in the ids of web browsers (`YouTube`, web players).
const BROWSERS: [&str; 8] = [
    "chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "arc", "zen",
];
/// Score for a session that's playing.
const PLAYING: u32 = 100;
/// Score for the TV while it plays, unless the players work only apps:
/// what shows is what the buttons work.
const OWN: u32 = 60;
/// Score for a music app.
const MUSIC_APP: u32 = 50;
/// Score for a browser.
const BROWSER: u32 = 30;
/// Score for anything else.
const OTHER: u32 = 10;
/// Added for a paused app that was the last to be worked, so that playing
/// carries on with it: more than the others differ by, but less than
/// playing counts.
const LAST: u32 = 45;

/// The artist in what `app` says it is: Apple Music adds the album.
pub fn artist_of(app: &str, text: &str) -> String {
    let apple = app.to_lowercase().contains(APPLE_MUSIC);
    let artist = text.split_once(ALBUM_DASH).filter(|_| apple);
    artist.map_or(text, |(artist, _)| artist).to_owned()
}

/// The session to show, if any has a title: what the players work, going
/// by `works` and the id of the app they worked `last`.
pub fn pick<'a>(
    sessions: &'a [Session],
    works: Works,
    last: Option<&str>,
) -> Option<&'a Session> {
    titled(sessions)
        .max_by_key(|s| score(s, works, last))
        .map(|(_, session)| session)
}

/// The place in `sessions` of the one the players work as the app, if
/// there's one that isn't the TV's; `last` is the id of the one before.
pub fn pick_app(sessions: &[Session], last: Option<&str>) -> Option<usize> {
    titled(sessions)
        .filter(|(_, session)| !session.is_own())
        .max_by_key(|s| score(s, Works::App, last))
        .map(|(at, _)| at)
}

/// The sessions with a title, and where they are in the list.
fn titled(sessions: &[Session]) -> impl Iterator<Item = (usize, &Session)> {
    let all = sessions.iter().enumerate();
    all.filter(|(_, session)| !session.title.trim().is_empty())
}

/// How much a session deserves showing.
fn score(
    &(_, session): &(usize, &Session),
    works: Works,
    last: Option<&str>,
) -> u32 {
    let app = session.app.to_lowercase();
    let own = session.is_own() && session.playing && works != Works::App;
    let kind = if own {
        OWN
    } else if MUSIC_APPS.iter().any(|word| app.contains(word)) {
        MUSIC_APP
    } else if BROWSERS.iter().any(|word| app.contains(word)) {
        BROWSER
    } else {
        OTHER
    };
    let state = if session.playing {
        PLAYING
    } else if last == Some(session.app.as_str()) {
        LAST
    } else {
        0
    };
    kind.saturating_add(state)
}

#[cfg(test)]
mod tests {
    use super::{
        AppCommand, Session, Target, Timeline, Works, artist_of, pick, pick_app,
    };
    use crate::deck::{Button, Controls, Stop, Wind};
    use crate::player::Track;

    fn session(app: &str, playing: bool, title: &str) -> Session {
        Session {
            app: app.into(),
            playing,
            title: title.into(),
            artist: String::new(),
            timeline: None,
        }
    }

    /// The title of the one to show.
    fn shown(sessions: &[Session], works: Works) -> &str {
        &pick(sessions, works, None).unwrap().title
    }

    #[test]
    fn the_tv_shows_while_it_plays() {
        let mut sessions = [
            session("Spotify.exe", true, "A song"),
            session("msedgewebview2.exe", true, "On TV"),
        ];
        assert_eq!(shown(&sessions, Works::Playing), "On TV");
        assert_eq!(shown(&sessions, Works::App), "A song");
        assert_eq!(pick_app(&sessions, None), Some(0));
        sessions[1].playing = false;
        assert_eq!(shown(&sessions, Works::Playing), "A song");
        assert_eq!(pick_app(&sessions[1..], None), None, "that's the TV");
    }

    #[test]
    fn a_paused_app_is_carried_on_with() {
        let mut sessions = [
            session("Spotify.exe", false, "A song"),
            session("chrome", false, "A page"),
            session("game.exe", false, "A game"),
        ];
        let app = |sessions: &[Session], last| pick_app(sessions, last);
        assert_eq!(app(&sessions, None), Some(0));
        assert_eq!(app(&sessions, Some("chrome")), Some(1));
        assert_eq!(app(&sessions, Some("game.exe")), Some(2));
        let shows = pick(&sessions, Works::default(), Some("chrome"));
        assert_eq!(shows.unwrap().title, "A page", "the same one");
        sessions[2].playing = true;
        assert_eq!(app(&sessions, Some("Spotify.exe")), Some(2));
    }

    #[test]
    fn apple_music_names_the_album_too() {
        let apple = "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App";
        let both = "Some Artist \u{2014} An Album";
        assert_eq!(artist_of(apple, both), "Some Artist");
        assert_eq!(artist_of(apple, "Some Artist"), "Some Artist");
        assert_eq!(artist_of("Spotify.exe", both), both);
    }

    #[test]
    fn players_work_what_plays() {
        use Target::{App, Tv};
        let (on, off) = (Some(true), Some(false));
        for (tv, app, last, target) in [
            (on, on, App, Tv),
            (on, off, App, Tv),
            (off, on, Tv, App),
            (off, off, App, App),
            (off, off, Tv, Tv),
            (on, None, App, Tv),
            (off, None, App, Tv),
            (None, off, Tv, App),
            (None, on, Tv, App),
            (None, None, App, Tv),
        ] {
            let now = Works::Playing.target(tv, app, last);
            assert_eq!(now, target, "{tv:?} {app:?} {last:?}");
            assert_eq!(Works::Tv.target(tv, app, last), Tv);
            assert_eq!(Works::App.target(tv, app, last), App);
        }
    }

    #[test]
    fn buttons_work_an_app() {
        let usual = Controls::default();
        let of = |button, playing| AppCommand::of(button, usual, playing);
        assert_eq!(of(Button::Play, false), Some(AppCommand::Play));
        assert_eq!(of(Button::Play, true), None);
        assert_eq!(of(Button::Stop, true), Some(AppCommand::Pause));
        assert_eq!(of(Button::Stop, false), None);
        assert_eq!(of(Button::PlayStop, true), Some(AppCommand::Pause));
        assert_eq!(of(Button::PlayStop, false), Some(AppCommand::Play));
        assert_eq!(of(Button::Rewind, true), Some(AppCommand::Skip(-10)));
        assert_eq!(of(Button::Eject, true), None);
        let other = Controls {
            wind: Wind::Video,
            stop: Stop::Close,
            ..usual
        };
        let of = |button| AppCommand::of(button, other, true);
        assert_eq!(of(Button::Forward), Some(AppCommand::Step(1)));
        assert_eq!(of(Button::Stop), Some(AppCommand::Pause));
    }

    #[test]
    fn a_song_moves_on_between_looks() {
        let line = Timeline {
            start: 0,
            end: 1_000_000,
            position: 200_000,
            updated: 5_000_000,
        };
        assert_eq!(line.at(true, 5_300_000), 500_000);
        assert_eq!(line.at(false, 5_300_000), 200_000, "paused");
        assert_eq!(line.at(true, 9_000_000), 1_000_000, "no further");
        assert_eq!(line.at(true, 1), 200_000, "the clock was put back");
        let unsaid = Timeline { updated: 0, ..line };
        assert_eq!(unsaid.at(true, 5_300_000), 200_000);
        let sent = line.sent(Some((700_000, 6_000_000)));
        assert_eq!(sent.at(true, 6_100_000), 800_000, "not said yet");
        let said = line.sent(Some((700_000, 4_000_000)));
        assert_eq!(said, line, "it has said since");
        assert_eq!(line.moved(200_000, 10), 300_000);
        assert_eq!(line.moved(200_000, -1_000), 0);
        assert_eq!(line.moved(200_000, 1_000), 1_000_000);

        let mut song = session("Spotify.exe", true, "A song");
        let track = |part| Track {
            playing: true,
            part,
        };
        assert_eq!(song.track(5_300_000), track(None));
        song.timeline = Some(line);
        assert_eq!(song.track(5_300_000), track(Some(500)));
        song.timeline = Some(Timeline::default());
        assert_eq!(song.track(5_300_000), track(None), "live");
    }

    #[test]
    fn music_beats_browsers_beats_others() {
        let sessions = [
            session("vlc.exe", true, "A film"),
            session("MSEdge", true, "A video - YouTube"),
            session("Spotify.exe", true, "A song"),
        ];
        assert_eq!(shown(&sessions, Works::default()), "A song");
        assert_eq!(shown(&sessions[..2], Works::Tv), "A video - YouTube");
    }

    #[test]
    fn playing_beats_paused() {
        let sessions = [
            session("Spotify.exe", false, "Paused song"),
            session("chrome", true, "Playing video"),
        ];
        assert_eq!(shown(&sessions, Works::default()), "Playing video");
    }

    #[test]
    fn untitled_sessions_are_skipped() {
        let untitled = [session("Spotify.exe", true, "  ")];
        assert!(pick(&untitled, Works::default(), None).is_none());
        let apple = session(
            "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
            false,
            "Media Player song",
        );
        let game = session("game.exe", true, "Menu music");
        // A playing game beats a paused player.
        assert_eq!(shown(&[apple, game], Works::default()), "Menu music");
    }
}
