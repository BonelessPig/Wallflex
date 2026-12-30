//! The player's command line, written by Wallflex.

use std::path::PathBuf;

use crate::player::is_address;

/// Help text for usage errors.
pub const USAGE: &str = "\
Usage: wallflex-player --parent <HWND> --data <FOLDER> [--icons <HWND>]
       wallflex-player --window <URL> --data <FOLDER>

Shows a video behind the desktop icons, or a website in a window for
signing in. Wallflex starts it; it isn't meant to be run by hand.";

/// What to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Options {
    /// Show videos on the desktop.
    Desktop(Desktop),
    /// Open a website in an ordinary window.
    Window {
        /// Its address.
        url: String,
        /// Where `WebView2` keeps its data.
        data: PathBuf,
    },
}

/// Options for showing videos on the desktop.
#[derive(Debug, PartialEq, Eq)]
pub struct Desktop {
    /// The desktop window to go inside, as a number.
    pub parent: usize,
    /// The desktop icons' window, to stay below, if it shares `parent`.
    pub icons: Option<usize>,
    /// Where `WebView2` keeps its data.
    pub data: PathBuf,
}

/// Parses the arguments after the program name.
///
/// # Errors
///
/// A message saying which argument is wrong or missing.
pub fn parse<I: IntoIterator<Item = String>>(
    args: I,
) -> Result<Options, String> {
    let (mut parent, mut icons, mut data) = (None, None, None);
    let mut url = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value =
            || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--parent" => parent = Some(window(&value()?)?),
            "--icons" => icons = Some(window(&value()?)?),
            "--data" => data = Some(PathBuf::from(value()?)),
            "--window" => url = Some(value()?),
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }
    let data = data.ok_or("--data is missing")?;
    if let Some(url) = url {
        return if is_address(&url) {
            Ok(Options::Window { url, data })
        } else {
            Err(format!("'{url}' isn't a web address"))
        };
    }
    Ok(Options::Desktop(Desktop {
        parent: parent.ok_or("--parent is missing")?,
        icons,
        data,
    }))
}

/// A window handle written as a number.
fn window(text: &str) -> Result<usize, String> {
    text.parse()
        .ok()
        .filter(|&handle| handle != 0)
        .ok_or_else(|| format!("'{text}' isn't a window"))
}

#[cfg(test)]
mod tests {
    use super::{Desktop, Options, parse};

    /// Parses `args`.
    fn run(args: &[&str]) -> Result<Options, String> {
        parse(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn reads_options() {
        assert_eq!(
            run(&["--parent", "12", "--icons", "34", "--data", "x"]),
            Ok(Options::Desktop(Desktop {
                parent: 12,
                icons: Some(34),
                data: "x".into()
            }))
        );
        assert!(run(&["--parent", "12", "--data", "x"]).is_ok());
        let window = |url| run(&["--window", url, "--data", "x"]);
        assert!(window("https://tv.youtube.com/").is_ok());
        assert!(window("file:///c:/x").is_err());
    }

    #[test]
    fn refuses_bad_options() {
        for args in [
            &[][..],
            &["--parent", "12"],
            &["--parent", "0", "--data", "x"],
            &["--parent"],
            &["--bogus"],
        ] {
            assert!(run(args).is_err(), "{args:?}");
        }
    }
}
