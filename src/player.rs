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
/// How a [`Report::Progress`] starts, and what it says when there's no
/// telling.
const PROGRESS: (&str, &str) = ("progress ", "none");
/// The [`Report::Progress`] of something that's over.
pub const PROGRESS_END: u16 = 1_000;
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
    /// Go back to just below the icons.
    Raise,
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
            Self::Raise => write!(f, "raise"),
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
            ("raise", []) => Ok(Self::Raise),
            ("move", &[x, y]) => Ok(Self::Move(x, y)),
            ("leave", []) => Ok(Self::Leave),
            ("click", &[x, y]) => Ok(Self::Click(x, y)),
            ("scroll", &[x, y, notches]) => Ok(Self::Scroll(x, y, notches)),
            _ => Err(bad()),
        }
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
    /// How much of what plays has played, up to [`PROGRESS_END`]; `None`
    /// for a live stream or nothing.
    Progress(Option<u16>),
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Link(url) => write!(f, "{LINK}{url}"),
            Self::At(url) => write!(f, "{AT}{url}"),
            Self::Search => f.write_str(SEARCH),
            Self::Progress(Some(part)) => write!(f, "{}{part}", PROGRESS.0),
            Self::Progress(None) => write!(f, "{}{}", PROGRESS.0, PROGRESS.1),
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
        } else if let Some(part) = line.strip_prefix(PROGRESS.0) {
            if part == PROGRESS.1 {
                return Ok(Self::Progress(None));
            }
            let part = part.parse().map_err(|_| ())?;
            (part <= PROGRESS_END)
                .then_some(Self::Progress(Some(part)))
                .ok_or(())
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
    use super::{Command, Report, Shape};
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
            Command::Raise,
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
            Report::Progress(Some(412)),
            Report::Progress(None),
        ] {
            assert_eq!(report.to_string().parse(), Ok(report));
        }
        assert!("WebView2 didn't start".parse::<Report>().is_err());
        assert!("progress 1001".parse::<Report>().is_err());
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
