//! Wallflex video player: shows one embedded `YouTube` video behind the
//! desktop icons, over Wallflex's "youtube" widget.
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
mod outline;
#[path = "../../player.rs"]
mod player;
mod win32;

use std::process::ExitCode;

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
    match win32::run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("{error}");
            ExitCode::FAILURE
        }
    }
}
