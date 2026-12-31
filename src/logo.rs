//! The card that shows for a moment when the TV changes channel: the
//! site's logo and the channel's name. Wallflex draws it on a TV that's
//! stopped and the video player over what's playing, so both include
//! this file. The logos are drawn here from plain shapes, only to say
//! whose channel it is; they're their owners' trademarks.

use std::fmt;
use std::str::FromStr;

/// `YouTube`'s red.
const YOUTUBE_RED: Color = (0xff, 0x00, 0x33);
/// Twitch's purple.
const TWITCH_PURPLE: Color = (0x91, 0x46, 0xff);
/// Kick's green.
const KICK_GREEN: Color = (0x53, 0xfc, 0x18);
/// Behind the letter of a site without a logo here.
const BADGE: Color = (0x3a, 0x4a, 0x66);
/// The security camera's green.
const CAMERA_GREEN: Color = (0x4a, 0xde, 0x80);
/// The sun on the weather channel.
const SUN_YELLOW: Color = (0xff, 0xcb, 0x2e);
/// Plain white.
const WHITE: Color = (0xff, 0xff, 0xff);
/// Half the size of `YouTube`'s box, and how round its corners are.
const BOX: (f64, f64, f64) = (1.0, 0.7, 0.24);
/// The same for the letter's badge.
const BADGE_BOX: (f64, f64, f64) = (0.85, 0.85, 0.24);
/// Points along each round corner, less one.
const CORNER_STEPS: u32 = 6;
/// Twitch's logo is drawn on a grid this many squares to each side of
/// its middle.
const TWITCH_GRID: (f64, f64) = (12.0, 14.0);
/// The same for Kick's, whose squares are bigger.
const KICK_GRID: (f64, f64) = (4.0, 4.5);
/// How a [`Logo::Letter`] starts when written.
const LETTER: char = '=';

/// Red, green and blue.
pub type Color = (u8, u8, u8);

/// Points from -1 to 1 each way, down being positive.
type Points = Vec<(f64, f64)>;

/// A filled shape, part of a logo.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its colour.
    pub color: Color,
    /// Its corners.
    pub points: Points,
}

/// Whose channel it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logo {
    /// `YouTube`, or `YouTube` TV.
    Youtube,
    /// Twitch.
    Twitch,
    /// Kick.
    Kick,
    /// The security camera.
    Camera,
    /// The mirror channel: two screens.
    Mirror,
    /// The weather channel: the sun behind a cloud.
    Weather,
    /// Any other site: the first letter of the channel's name.
    Letter(char),
}

impl Logo {
    /// The shapes it's made of, back to front.
    pub fn parts(self) -> Vec<Part> {
        let part = |color, points| Part { color, points };
        let twitch = |points: &[(f64, f64)]| on_grid(points, TWITCH_GRID, 14.0);
        match self {
            Self::Youtube => vec![
                part(YOUTUBE_RED, rounded(BOX)),
                part(WHITE, vec![(-0.27, -0.33), (0.33, 0.0), (-0.27, 0.33)]),
            ],
            Self::Twitch => vec![
                part(
                    TWITCH_PURPLE,
                    twitch(&[
                        (5.0, 0.0),
                        (24.0, 0.0),
                        (24.0, 14.0),
                        (14.0, 24.0),
                        (10.0, 24.0),
                        (5.0, 28.0),
                        (5.0, 23.0),
                        (0.0, 23.0),
                        (0.0, 5.0),
                    ]),
                ),
                part(
                    WHITE,
                    twitch(&[
                        (6.0, 2.0),
                        (22.0, 2.0),
                        (22.0, 13.0),
                        (18.0, 17.0),
                        (14.0, 17.0),
                        (10.5, 20.5),
                        (10.5, 17.0),
                        (6.0, 17.0),
                    ]),
                ),
                part(TWITCH_PURPLE, twitch(&bar(11.0))),
                part(TWITCH_PURPLE, twitch(&bar(16.5))),
            ],
            Self::Kick => vec![part(
                KICK_GREEN,
                on_grid(
                    &[
                        (0.0, 0.0),
                        (3.0, 0.0),
                        (3.0, 2.0),
                        (4.0, 2.0),
                        (4.0, 1.0),
                        (5.0, 1.0),
                        (5.0, 0.0),
                        (8.0, 0.0),
                        (8.0, 3.0),
                        (7.0, 3.0),
                        (7.0, 4.0),
                        (6.0, 4.0),
                        (6.0, 5.0),
                        (7.0, 5.0),
                        (7.0, 6.0),
                        (8.0, 6.0),
                        (8.0, 9.0),
                        (5.0, 9.0),
                        (5.0, 8.0),
                        (4.0, 8.0),
                        (4.0, 7.0),
                        (3.0, 7.0),
                        (3.0, 9.0),
                        (0.0, 9.0),
                    ],
                    KICK_GRID,
                    5.0,
                ),
            )],
            Self::Camera => vec![
                // The wall and its arm, the body, its hood and the lens.
                part(BADGE, square(-0.95, -0.1, -0.75, 0.75)),
                part(BADGE, square(-0.8, 0.35, -0.2, 0.52)),
                part(BADGE, square(-0.35, 0.1, -0.15, 0.52)),
                part(WHITE, square(-0.7, -0.45, 0.6, 0.15)),
                part(BADGE, square(-0.8, -0.6, 0.85, -0.42)),
                part(BADGE, square(0.6, -0.38, 0.8, 0.08)),
                part(CAMERA_GREEN, square(-0.55, -0.22, -0.4, -0.07)),
            ],
            Self::Mirror => vec![
                part(WHITE, square(-1.0, -0.6, -0.1, 0.1)),
                part(BADGE, square(-0.9, -0.5, -0.2, 0.0)),
                part(WHITE, square(0.1, -0.1, 1.0, 0.6)),
                part(BADGE, square(0.2, 0.0, 0.9, 0.5)),
            ],
            Self::Weather => vec![
                part(SUN_YELLOW, round((0.32, -0.28), 0.5)),
                part(WHITE, round((-0.5, 0.3), 0.32)),
                part(WHITE, round((-0.1, 0.06), 0.44)),
                part(WHITE, round((0.44, 0.24), 0.38)),
                part(WHITE, square(-0.5, 0.2, 0.44, 0.62)),
            ],
            Self::Letter(_) => vec![part(BADGE, rounded(BADGE_BOX))],
        }
    }

    /// The letter to write on it, if it has one.
    pub fn letter(self) -> Option<char> {
        match self {
            Self::Letter(letter) => Some(letter),
            _ => None,
        }
    }
}

/// A disc round `middle`.
fn round(middle: (f64, f64), radius: f64) -> Points {
    let steps = CORNER_STEPS.saturating_mul(4);
    (0..steps)
        .map(|step| {
            let turn = f64::from(step) / f64::from(steps);
            let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
            (middle.0 + sin * radius, middle.1 - cos * radius)
        })
        .collect()
}

/// A box between these sides: left, top, right and bottom.
fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Points {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// One of the two bars in Twitch's logo, from `x` on its grid.
fn bar(x: f64) -> [(f64, f64); 4] {
    [(x, 6.0), (x + 2.0, 6.0), (x + 2.0, 12.0), (x, 12.0)]
}

/// Points on a grid from its top-left corner, `middle` being half its
/// size, as shares of `reach` squares from the middle.
fn on_grid(points: &[(f64, f64)], middle: (f64, f64), reach: f64) -> Points {
    points
        .iter()
        .map(|(x, y)| ((x - middle.0) / reach, (y - middle.1) / reach))
        .collect()
}

/// A box, `half_w` and `half_h` from its middle to its sides, with
/// corners rounded to `corner`.
fn rounded((half_w, half_h, corner): (f64, f64, f64)) -> Points {
    // Clockwise from the top right, each with the angle it starts at.
    let corners = [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)];
    (0_u32..)
        .zip(corners)
        .flat_map(|(quarter, (right, down))| {
            let x = right * (half_w - corner);
            let y = down * (half_h - corner);
            (0..=CORNER_STEPS).map(move |step| {
                let part = f64::from(step) / f64::from(CORNER_STEPS);
                let turn = (f64::from(quarter) + part) / 4.0;
                let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
                (x + sin * corner, y - cos * corner)
            })
        })
        .collect()
}

impl fmt::Display for Logo {
    /// One word; [`Logo::from_str`] reads it back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Youtube => f.write_str("youtube"),
            Self::Twitch => f.write_str("twitch"),
            Self::Kick => f.write_str("kick"),
            Self::Camera => f.write_str("camera"),
            Self::Mirror => f.write_str("mirror"),
            Self::Weather => f.write_str("weather"),
            Self::Letter(letter) => write!(f, "{LETTER}{letter}"),
        }
    }
}

impl FromStr for Logo {
    /// It isn't one.
    type Err = ();

    fn from_str(word: &str) -> Result<Self, ()> {
        match word {
            "youtube" => Ok(Self::Youtube),
            "twitch" => Ok(Self::Twitch),
            "kick" => Ok(Self::Kick),
            "camera" => Ok(Self::Camera),
            "mirror" => Ok(Self::Mirror),
            "weather" => Ok(Self::Weather),
            _ => {
                let mut rest = word.strip_prefix(LETTER).ok_or(())?.chars();
                match (rest.next(), rest.next()) {
                    (Some(letter), None) => Ok(Self::Letter(letter)),
                    _ => Err(()),
                }
            }
        }
    }
}

/// What shows when the channel changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// Whose channel it is.
    pub logo: Logo,
    /// The channel, in words: `CH 2 NEWS`.
    pub title: String,
}

impl fmt::Display for Card {
    /// On one line, whatever the title holds.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let title = self.title.replace(char::is_control, " ");
        write!(f, "{} {title}", self.logo)
    }
}

impl FromStr for Card {
    /// It isn't one.
    type Err = ();

    fn from_str(line: &str) -> Result<Self, ()> {
        let (logo, title) = line.split_once(' ').ok_or(())?;
        Ok(Self {
            logo: logo.parse()?,
            title: title.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Card, Logo};

    #[test]
    fn logos_stay_in_their_square() {
        for logo in [Logo::Youtube, Logo::Twitch, Logo::Kick, Logo::Letter('V')]
        {
            let parts = logo.parts();
            assert_ne!(parts.len(), 0, "{logo}");
            for (x, y) in parts.into_iter().flat_map(|part| part.points) {
                assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "{logo}");
            }
        }
    }

    #[test]
    fn cards_are_one_line() {
        let card = Card {
            logo: Logo::Letter('\u{c9}'),
            title: "CH 1 A\nB".to_owned(),
        };
        let read: Card = card.to_string().parse().unwrap();
        assert_eq!(read.logo, card.logo);
        assert_eq!(read.title, "CH 1 A B");
        assert!("nothing CH 1".parse::<Card>().is_err());
        assert!("=AB CH 1".parse::<Card>().is_err());
    }
}
