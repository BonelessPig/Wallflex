//! What Wallflex tells the video player (`wallflex-player.exe`): one
//! command per line on its standard input. Both programs include this
//! file, so they can't disagree about it.

use std::fmt;
use std::str::FromStr;

/// The player's window class, so Wallflex knows its window when checking
/// what's just below the icons.
pub const CLASS: &str = "WallflexPlayer";
/// The start of every address the player will show.
const EMBED: &str = "https://www.youtube-nocookie.com/embed/";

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
    /// Show this embedded-player address.
    Play(String),
    /// Cover this area (left, top, width and height in desktop pixels),
    /// cut to this shape.
    Place([i32; 4], Shape),
    /// Go back to just below the icons.
    Raise,
    /// The pointer is here (pixels from the window's top-left).
    Move(i32, i32),
    /// The pointer left the window.
    Leave,
    /// The left button was clicked here.
    Click(i32, i32),
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Play(url) => write!(f, "play {url}"),
            Self::Place([x, y, width, height], Shape { corner, bulge }) => {
                write!(f, "place {x} {y} {width} {height} {corner} {bulge}")
            }
            Self::Raise => write!(f, "raise"),
            Self::Move(x, y) => write!(f, "move {x} {y}"),
            Self::Leave => write!(f, "leave"),
            Self::Click(x, y) => write!(f, "click {x} {y}"),
        }
    }
}

impl FromStr for Command {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, String> {
        let bad = || format!("bad command '{line}'");
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        if name == "play" {
            return is_embed(rest)
                .then(|| Self::Play(rest.to_owned()))
                .ok_or_else(bad);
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
            ("raise", []) => Ok(Self::Raise),
            ("move", &[x, y]) => Ok(Self::Move(x, y)),
            ("leave", []) => Ok(Self::Leave),
            ("click", &[x, y]) => Ok(Self::Click(x, y)),
            _ => Err(bad()),
        }
    }
}

/// Whether `url` is an embedded player's address, made only of
/// characters that are safe inside the player's page.
fn is_embed(url: &str) -> bool {
    url.strip_prefix(EMBED).is_some_and(|rest| {
        rest.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_?&=".contains(&b))
    })
}

#[cfg(test)]
mod tests {
    use super::{Command, Shape};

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
            Command::Raise,
            Command::Move(1, 2),
            Command::Leave,
            Command::Click(3, 4),
        ] {
            assert_eq!(command.to_string().parse(), Ok(command));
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
            "play https://example.com/",
            "play https://www.youtube-nocookie.com/embed/a\"><script>",
        ] {
            assert!(line.parse::<Command>().is_err(), "{line}");
        }
    }
}
