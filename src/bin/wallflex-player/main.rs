//! Wallflex video player: shows one video (`YouTube`, Twitch, Kick or a
//! website's) behind the desktop icons, over Wallflex's "youtube" widget.
//! With `--window` it opens a website in an ordinary window instead, to
//! sign in there: both share one browser profile.
//!
//! It's a separate program so Wallflex itself stays light: the player
//! uses `WebView2` (Edge's engine, part of Windows 11), which costs real
//! memory, but only while a video is open. Wallflex starts it, sends it
//! commands on its standard input (see [`player`]) and ends it by
//! closing that, so the player never outlives Wallflex. Problems go to
//! its standard output, which Wallflex logs.

// Release builds have no console window; debug builds keep one for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
#[path = "../../logo.rs"]
mod logo;
mod outline;
#[path = "../../player.rs"]
mod player;
mod win32;

use std::process::ExitCode;

use args::Options;

/// Exit code for a bad command line.
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let options = match args::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            println!("{error}\n\n{}", args::USAGE);
            return ExitCode::from(EXIT_USAGE);
        }
    };
    let ran = match &options {
        Options::Desktop(desktop) => win32::run(desktop),
        Options::Window { url, data } => win32::window::run(url, data),
    };
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("{error}");
            ExitCode::FAILURE
        }
    }
}
