//! Wallflex Settings: an optional app for editing `config.toml` without
//! writing TOML by hand.
//!
//! It serves one page on `127.0.0.1` and opens it in an app window
//! (Microsoft Edge's `--app` mode, or the default browser). The page
//! shows the monitors with the widgets where they'd go, so they can be
//! dragged into place, and has forms for everything else in the file.
//! Checking, previews and monitor details come from `wallflex.exe`
//! itself (`--check`, `--preview ... --widget all`, `--info`), so this
//! app never disagrees with it. Saving writes the file; the running
//! Wallflex picks it up within a second, as it does any edit. Setups can
//! be kept by name as scenes (`scenes.json`) and switched between.
//!
//! It exits a few seconds after its window closes.
//!
//! When the guides reader is installed too, its window shows the page
//! instead (`wallflex-reader.exe --settings`), borderless and in the
//! reader's theme: started on its own this app hands over to it, and the
//! reader starts this app with `--attached` to serve the page.

// Release builds have no console window; debug builds keep one for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod http;
mod library;
mod scenes;
mod server;
mod styles;
mod window;

use std::path::PathBuf;
use std::process::ExitCode;

/// Help text for `--help` and usage errors.
const USAGE: &str = "\
Usage: wallflex-settings [options]

Opens a window for editing Wallflex's settings
(%APPDATA%\\Wallflex\\config.toml).

Options:
  --config <FILE>  edit this settings file instead
  --browser        open in the default browser, not an app window
  --window         open a window of its own, even if the guides reader could
                   show the settings
  --attached       serve the guides reader: print the address, and exit when
                   standard input closes
  --no-open        don't open a window; just print the address
  -h, --help       show this help";

/// Exit code for a bad command line.
const EXIT_USAGE: u8 = 2;

/// Where the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Show {
    /// In the guides reader if it's installed, else as [`Show::Window`].
    #[default]
    Reader,
    /// In an Edge app window.
    Window,
    /// In the default browser.
    Browser,
    /// In whatever started this app, until standard input closes.
    Attached,
    /// Nowhere: the address is only printed.
    Nowhere,
}

/// Command-line options.
#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    /// Settings file from `--config`.
    config: Option<PathBuf>,
    /// Where to show the page.
    show: Show,
    /// Show the help.
    help: bool,
}

/// Parses the arguments after the program name.
fn parse_args<I: IntoIterator<Item = String>>(
    args: I,
) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => {
                let file = args.next().ok_or("--config needs a file")?;
                options.config = Some(PathBuf::from(file));
            }
            "--browser" => options.show = Show::Browser,
            "--window" => options.show = Show::Window,
            "--attached" => options.show = Show::Attached,
            "--no-open" => options.show = Show::Nowhere,
            "-h" | "--help" => options.help = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("wallflex-settings: {error}\n\n{USAGE}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    if options.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let Some(config) = options.config.clone().or_else(default_config_path)
    else {
        eprintln!("wallflex-settings: can't find %APPDATA%");
        return ExitCode::FAILURE;
    };
    if options.show == Show::Reader && window::open_in_reader(&config) {
        return ExitCode::SUCCESS;
    }
    let wallflex = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("wallflex.exe")))
        .unwrap_or_else(|| PathBuf::from("wallflex.exe"));
    let server = match server::Server::start(config, wallflex) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("wallflex-settings: can't start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let url = server.url();
    println!("Wallflex Settings: {url}");
    if matches!(options.show, Show::Reader | Show::Window | Show::Browser) {
        window::open(&url, options.show == Show::Browser);
    }
    server.run(options.show == Show::Attached);
    ExitCode::SUCCESS
}

/// `%APPDATA%\Wallflex\config.toml`, as Wallflex uses.
fn default_config_path() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(app_data).join("Wallflex").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::{Options, Show, parse_args};
    use std::path::PathBuf;

    fn run(args: &[&str]) -> Result<Options, String> {
        parse_args(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn reads_options() {
        assert_eq!(run(&[]), Ok(Options::default()));
        let options = run(&["--config", "a.toml", "--browser"]).unwrap();
        assert_eq!(options.config, Some(PathBuf::from("a.toml")));
        assert_eq!(options.show, Show::Browser);
        assert_eq!(run(&["--attached"]).unwrap().show, Show::Attached);
        assert_eq!(run(&["--window"]).unwrap().show, Show::Window);
        assert_eq!(run(&["--no-open"]).unwrap().show, Show::Nowhere);
        assert!(run(&["--config"]).is_err());
        assert!(run(&["--bogus"]).is_err());
    }
}
