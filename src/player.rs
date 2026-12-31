//! What Wallflex tells the video player (`wallflex-player.exe`): one
//! command per line on its standard input. Both programs include this
//! file, so they can't disagree about it.

use std::fmt;
use std::str::FromStr;

use crate::logo::Card;

/// The player's window class, so Wallflex knows its window when checking
/// what's just below the icons.
pub const CLASS: &str = "WallflexPlayer";
/// How a [`Report::Link`] starts.
const LINK: &str = "link ";
/// How a [`Report::At`] starts.
const AT: &str = "at ";
/// A [`Report::Search`].
const SEARCH: &str = "search";
/// How a [`Report::Volume`] starts.
const VOLUME: &str = "volume ";
/// How a [`Report::Track`] starts.
const TRACK: &str = "track ";
/// What it says when something plays, and when nothing does.
const PLAYING: (&str, &str) = ("playing", "stopped");
/// What it says when it can't tell how much has played.
const NO_PART: &str = "none";
/// The [`Track::part`] of something that's over.
pub const PART_END: u16 = 1_000;
/// How a [`Report::Beat`] starts.
const BEAT: &str = "beat ";
/// How a [`Report::Advert`] starts, and what it says.
const ADVERT: (&str, &str, &str) = ("advert ", "on", "off");
/// The fastest [`Beat::rate`].
const RATE_MAX: u16 = 1_600;
/// The player's own page with the PC's camera on it.
pub const CAMERA: &str = "https://player.wallflex/camera";
/// Longest address the player will open.
const ADDRESS_MAX: usize = 2_000;
/// Loudest volume.
pub const VOLUME_MAX: u8 = 100;

/// The shape of a TV's screen, which the player cuts its window to.
/// Zeros are a plain rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    /// How round the corners are, in percent of the height.
    pub corner: u8,
    /// How far the edges curve in at the corners, in percent of the
    /// height, as on a picture tube.
    pub bulge: u8,
}

/// What a player does while the TVs show the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// It's the only one.
    #[default]
    Alone,
    /// The others follow it, so it tells its [`Beat`].
    Lead,
    /// It follows another's, without sound.
    Follow,
}

impl Role {
    /// Every role and what it's called.
    const ALL: [(Self, &str); 3] = [
        (Self::Alone, "alone"),
        (Self::Lead, "lead"),
        (Self::Follow, "follow"),
    ];

    /// What it's called.
    pub fn name(self) -> &'static str {
        let found = Self::ALL.iter().find(|(role, _)| *role == self);
        found.map_or("alone", |(_, name)| *name)
    }
}

/// Where a player that others follow is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beat {
    /// It's playing.
    pub playing: bool,
    /// How far in it is, in milliseconds; `None` for a live stream.
    pub at: Option<u32>,
    /// How fast it plays, in percent.
    pub rate: u16,
}

impl fmt::Display for Beat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (playing, stopped) = PLAYING;
        f.write_str(if self.playing { playing } else { stopped })?;
        match self.at {
            Some(at) => write!(f, " {at}")?,
            None => write!(f, " {NO_PART}")?,
        }
        write!(f, " {}", self.rate)
    }
}

impl FromStr for Beat {
    /// It isn't one.
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let mut words = text.split(' ');
        let (Some(state), Some(at), Some(rate), None) =
            (words.next(), words.next(), words.next(), words.next())
        else {
            return Err(());
        };
        let playing = state == PLAYING.0;
        let rate = rate.parse().map_err(|_| ())?;
        if (!playing && state != PLAYING.1) || rate > RATE_MAX {
            return Err(());
        }
        let at = if at == NO_PART {
            None
        } else {
            Some(at.parse().map_err(|_| ())?)
        };
        Ok(Self { playing, at, rate })
    }
}

/// One command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Show this address: an embedded player's or a website's.
    Play(String),
    /// Set the volume, 0 to [`VOLUME_MAX`].
    Volume(u8),
    /// Cover this area (left, top, width and height in desktop pixels),
    /// cut to this shape.
    Place([i32; 4], Shape),
    /// Show this over the screen for a moment: the channel changed.
    Card(Card),
    /// Go back to the page before.
    Back,
    /// Play on if it's paused, or at the usual speed if it's winding.
    Resume,
    /// Pause.
    Pause,
    /// Skip this many seconds; negative is back.
    Skip(i32),
    /// Go to the next video, or the one before if it's negative.
    Step(i32),
    /// Wind forward, or back if it's negative; 0 stops.
    Wind(i32),
    /// The record is being held: stop there.
    Grab,
    /// It was let go this many milliseconds on (or back): play on there.
    LetGo(i32),
    /// Lead other players, follow one, or neither.
    Role(Role),
    /// Be where the player that leads is.
    Follow(Beat),
    /// Go back to just below the icons.
    Raise,
    /// Nobody can see it: play on without drawing.
    Hide,
    /// It can be seen again.
    Show,
    /// The pointer is here (pixels from the window's top-left).
    Move(i32, i32),
    /// The pointer left the window.
    Leave,
    /// The left button was clicked here.
    Click(i32, i32),
    /// The wheel turned here, this many notches (up is positive).
    Scroll(i32, i32, i32),
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Play(url) => write!(f, "play {url}"),
            Self::Volume(percent) => write!(f, "volume {percent}"),
            Self::Place([x, y, width, height], Shape { corner, bulge }) => {
                write!(f, "place {x} {y} {width} {height} {corner} {bulge}")
            }
            Self::Card(card) => write!(f, "card {card}"),
            Self::Back => write!(f, "back"),
            Self::Resume => write!(f, "resume"),
            Self::Pause => write!(f, "pause"),
            Self::Skip(seconds) => write!(f, "skip {seconds}"),
            Self::Step(to) => write!(f, "step {to}"),
            Self::Wind(to) => write!(f, "wind {to}"),
            Self::Grab => write!(f, "grab"),
            Self::LetGo(ms) => write!(f, "letgo {ms}"),
            Self::Role(role) => write!(f, "role {}", role.name()),
            Self::Follow(beat) => write!(f, "follow {beat}"),
            Self::Raise => write!(f, "raise"),
            Self::Hide => write!(f, "hide"),
            Self::Show => write!(f, "show"),
            Self::Move(x, y) => write!(f, "move {x} {y}"),
            Self::Leave => write!(f, "leave"),
            Self::Click(x, y) => write!(f, "click {x} {y}"),
            Self::Scroll(x, y, notches) => {
                write!(f, "scroll {x} {y} {notches}")
            }
        }
    }
}

impl FromStr for Command {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, String> {
        let bad = || format!("bad command '{line}'");
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        if name == "play" {
            return is_address(rest)
                .then(|| Self::Play(rest.to_owned()))
                .ok_or_else(bad);
        }
        if name == "card" {
            return rest.parse().map(Self::Card).map_err(|()| bad());
        }
        if name == "role" {
            let found = Role::ALL.iter().find(|(_, called)| *called == rest);
            return found.map(|(role, _)| Self::Role(*role)).ok_or_else(bad);
        }
        if name == "follow" {
            return rest.parse().map(Self::Follow).map_err(|()| bad());
        }
        let numbers = rest
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<Vec<i32>, _>>()
            .map_err(|_| bad())?;
        match (name, numbers.as_slice()) {
            ("place", &[x, y, w, h, corner, bulge]) if w > 0 && h > 0 => {
                let percent = |n: i32| u8::try_from(n).map_err(|_| bad());
                let shape = Shape {
                    corner: percent(corner)?,
                    bulge: percent(bulge)?,
                };
                Ok(Self::Place([x, y, w, h], shape))
            }
            ("volume", &[percent]) => u8::try_from(percent)
                .ok()
                .filter(|percent| *percent <= VOLUME_MAX)
                .map(Self::Volume)
                .ok_or_else(bad),
            ("back", []) => Ok(Self::Back),
            ("resume", []) => Ok(Self::Resume),
            ("pause", []) => Ok(Self::Pause),
            ("skip", &[seconds]) => Ok(Self::Skip(seconds)),
            ("step", &[to]) => Ok(Self::Step(to)),
            ("wind", &[to]) => Ok(Self::Wind(to)),
            ("grab", []) => Ok(Self::Grab),
            ("letgo", &[ms]) => Ok(Self::LetGo(ms)),
            ("raise", []) => Ok(Self::Raise),
            ("hide", []) => Ok(Self::Hide),
            ("show", []) => Ok(Self::Show),
            ("move", &[x, y]) => Ok(Self::Move(x, y)),
            ("leave", []) => Ok(Self::Leave),
            ("click", &[x, y]) => Ok(Self::Click(x, y)),
            ("scroll", &[x, y, notches]) => Ok(Self::Scroll(x, y, notches)),
            _ => Err(bad()),
        }
    }
}

/// How far along what's on is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Track {
    /// It's playing, even if it's silent now.
    pub playing: bool,
    /// How much of it has played, up to [`PART_END`]; `None` for a live
    /// stream or nothing.
    pub part: Option<u16>,
}

impl fmt::Display for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (playing, stopped) = PLAYING;
        f.write_str(if self.playing { playing } else { stopped })?;
        match self.part {
            Some(part) => write!(f, " {part}"),
            None => write!(f, " {NO_PART}"),
        }
    }
}

impl FromStr for Track {
    /// It isn't one.
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (state, part) = text.split_once(' ').ok_or(())?;
        let playing = state == PLAYING.0;
        if !playing && state != PLAYING.1 {
            return Err(());
        }
        let part = if part == NO_PART {
            None
        } else {
            let part = part.parse().map_err(|_| ())?;
            Some(part)
                .filter(|part| *part <= PART_END)
                .ok_or(())
                .map(Some)?
        };
        Ok(Self { playing, part })
    }
}

/// What the player tells Wallflex, one line each on its standard output;
/// other lines are for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// A link that wants a new window was clicked.
    Link(String),
    /// The website it shows went to this address.
    At(String),
    /// The website's search box was clicked; nothing can be typed there.
    Search,
    /// The website's own volume control was used: it's this now, 0 to
    /// [`VOLUME_MAX`].
    Volume(u8),
    /// How far along what's on is.
    Track(Track),
    /// Exactly where it is, for the players that follow it.
    Beat(Beat),
    /// An advert started or ended.
    Advert(bool),
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Link(url) => write!(f, "{LINK}{url}"),
            Self::At(url) => write!(f, "{AT}{url}"),
            Self::Search => f.write_str(SEARCH),
            Self::Volume(percent) => write!(f, "{VOLUME}{percent}"),
            Self::Track(track) => write!(f, "{TRACK}{track}"),
            Self::Beat(beat) => write!(f, "{BEAT}{beat}"),
            Self::Advert(on) => {
                let (start, yes, no) = ADVERT;
                write!(f, "{start}{}", if *on { yes } else { no })
            }
        }
    }
}

impl FromStr for Report {
    /// It's a line for the log.
    type Err = ();

    fn from_str(line: &str) -> Result<Self, ()> {
        if let Some(url) = line.strip_prefix(LINK) {
            Ok(Self::Link(url.to_owned()))
        } else if let Some(url) = line.strip_prefix(AT) {
            Ok(Self::At(url.to_owned()))
        } else if line == SEARCH {
            Ok(Self::Search)
        } else if let Some(percent) = line.strip_prefix(VOLUME) {
            let percent = percent.parse().map_err(|_| ())?;
            (percent <= VOLUME_MAX)
                .then_some(Self::Volume(percent))
                .ok_or(())
        } else if let Some(track) = line.strip_prefix(TRACK) {
            track.parse().map(Self::Track)
        } else if let Some(beat) = line.strip_prefix(BEAT) {
            beat.parse().map(Self::Beat)
        } else if let Some(advert) = line.strip_prefix(ADVERT.0) {
            match advert {
                on if on == ADVERT.1 => Ok(Self::Advert(true)),
                off if off == ADVERT.2 => Ok(Self::Advert(false)),
                _ => Err(()),
            }
        } else {
            Err(())
        }
    }
}

/// Whether `url` is a web address the player may open: `https`, a full
/// host name without a user name or port, and only characters that are
/// safe inside the player's own page.
pub fn is_address(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let labels = || host.split('.');
    let is_name = |label: &str| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    url.len() <= ADDRESS_MAX
        && labels().count() > 1
        && labels().all(is_name)
        // A name, not a number: the last part of an IP address is digits.
        && labels().next_back().is_some_and(|last| {
            last.bytes().any(|b| b.is_ascii_alphabetic())
        })
        && rest
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"\"'<>\\`{}|^".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::{Beat, Command, Report, Role, Shape, Track};
    use crate::logo::{Card, Logo};

    #[test]
    fn commands_read_back_as_written() {
        for command in [
            Command::Play(
                "https://www.youtube-nocookie.com/embed/a-_b?x=1&y=2".into(),
            ),
            Command::Place(
                [-10, 20, 300, 400],
                Shape {
                    corner: 14,
                    bulge: 5,
                },
            ),
            Command::Play("https://tv.youtube.com/watch/a?b=c#d".into()),
            Command::Volume(100),
            Command::Card(Card {
                logo: Logo::Twitch,
                title: "CH 2 NEWS".into(),
            }),
            Command::Back,
            Command::Resume,
            Command::Pause,
            Command::Skip(-10),
            Command::Step(1),
            Command::Wind(-1),
            Command::Grab,
            Command::LetGo(-250),
            Command::Role(Role::Alone),
            Command::Role(Role::Lead),
            Command::Role(Role::Follow),
            Command::Follow(Beat {
                playing: true,
                at: Some(61_250),
                rate: 150,
            }),
            Command::Raise,
            Command::Hide,
            Command::Show,
            Command::Move(1, 2),
            Command::Leave,
            Command::Scroll(5, 6, -2),
            Command::Click(3, 4),
        ] {
            assert_eq!(command.to_string().parse(), Ok(command));
        }
    }

    #[test]
    fn reports_read_back_as_written() {
        for report in [
            Report::Link("https://a.example/".into()),
            Report::At("https://b.example/".into()),
            Report::Search,
            Report::Volume(45),
            Report::Track(Track {
                playing: true,
                part: Some(412),
            }),
            Report::Track(Track::default()),
            Report::Beat(Beat::default()),
            Report::Advert(true),
            Report::Advert(false),
        ] {
            assert_eq!(report.to_string().parse(), Ok(report));
        }
        assert!("WebView2 didn't start".parse::<Report>().is_err());
        for bad in [
            "track playing 1001",
            "track 5",
            "volume 101",
            "volume",
            "beat playing 1",
            "beat playing -1 100",
            "beat playing 1 9999",
            "advert",
        ] {
            assert!(bad.parse::<Report>().is_err(), "{bad}");
        }
    }

    #[test]
    fn refuses_bad_commands() {
        for line in [
            "",
            "dance",
            "move 1",
            "move 1 x",
            "place 0 0 0 10 0 0",
            "place 0 0 10 10",
            "place 0 0 10 10 0 -1",
            "role boss",
            "follow playing",
            "volume 101",
            "volume -1",
            "play http://example.com/",
            "play https://localhost/",
            "play https://192.168.0.1/",
            "play https://me@example.com/",
            "play https://example.com:8080/",
            "play file:///c:/x",
            "play https://www.youtube-nocookie.com/embed/a\"><script>",
        ] {
            assert!(line.parse::<Command>().is_err(), "{line}");
        }
    }
}
