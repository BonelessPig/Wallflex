//! The settings app (`wallflex-settings.exe`) behind the settings view:
//! it serves the page, and the reader's window shows it.

use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// The settings app, next to the reader.
const APP: &str = "wallflex-settings.exe";
/// `CREATE_NO_WINDOW`: no console flashes up.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// What its page's address starts with; the port follows.
const LOCAL: &str = "http://127.0.0.1:";

/// The running settings app. It ends when this goes: it watches its
/// standard input, which closes with the reader however that ends.
pub struct SettingsApp {
    /// The process, kept for its standard input.
    _child: Child,
    /// The page's address, its secret included.
    url: String,
}

impl SettingsApp {
    /// Starts it on `config` and waits for its page's address.
    ///
    /// # Errors
    ///
    /// Why it couldn't start.
    pub fn start(config: &Path) -> Result<Self, String> {
        let app = path().ok_or("the settings app isn't installed")?;
        let mut child = Command::new(app)
            .arg("--attached")
            .arg("--config")
            .arg(config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| error.to_string())?;
        let mut line = String::new();
        if let Some(out) = child.stdout.take() {
            BufReader::new(out)
                .read_line(&mut line)
                .map_err(|error| error.to_string())?;
        }
        let url = address(&line).ok_or("the settings app didn't answer")?;
        Ok(Self {
            _child: child,
            url: url.to_owned(),
        })
    }

    /// The page's address, opening in `theme` with the menu dot in
    /// `corner`, so it doesn't flash in another look first.
    pub fn page(&self, theme: &str, corner: &str) -> String {
        format!("{}&theme={theme}&corner={corner}", self.url)
    }

    /// What every address of the page starts with.
    pub fn origin(&self) -> String {
        origin(&self.url)
    }
}

/// Starts the settings app in a window of its own, for a PC where the
/// reader can't show it. Whether it started.
pub fn open_apart(config: &Path) -> bool {
    path().is_some_and(|app| {
        Command::new(app)
            .arg("--window")
            .arg("--config")
            .arg(config)
            .spawn()
            .is_ok()
    })
}

/// Where the settings app is, if it's installed.
fn path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.parent()?.join(APP);
    app.is_file().then_some(app)
}

/// The page's address in the line the settings app prints; only one on
/// this PC counts.
fn address(line: &str) -> Option<&str> {
    let start = line.find(LOCAL)?;
    line.get(start..)?.split_whitespace().next()
}

/// `url` up to and including the slash after its port.
fn origin(url: &str) -> String {
    let port: String = url
        .strip_prefix(LOCAL)
        .unwrap_or_default()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    format!("{LOCAL}{port}/")
}

#[cfg(test)]
mod tests {
    use super::{address, origin};

    #[test]
    fn reads_the_address() {
        let line = "Wallflex Settings: http://127.0.0.1:50123/?t=ab12\r\n";
        let url = address(line).unwrap();
        assert_eq!(url, "http://127.0.0.1:50123/?t=ab12");
        assert_eq!(origin(url), "http://127.0.0.1:50123/");
        assert_eq!(address("http://example.com/"), None);
        assert_eq!(address(""), None);
    }
}
