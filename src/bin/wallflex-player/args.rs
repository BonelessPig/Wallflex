//! The player's command line, written by Wallflex.

use std::path::PathBuf;

/// Help text for usage errors.
pub const USAGE: &str = "\
Usage: wallflex-player --parent <HWND> --data <FOLDER> [--icons <HWND>]

Shows a YouTube video behind the desktop icons. Wallflex's \"youtube\"
widget starts it; it isn't meant to be run by hand.";

/// Command-line options.
#[derive(Debug, PartialEq, Eq)]
pub struct Options {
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
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value =
            || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--parent" => parent = Some(window(&value()?)?),
            "--icons" => icons = Some(window(&value()?)?),
            "--data" => data = Some(PathBuf::from(value()?)),
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }
    Ok(Options {
        parent: parent.ok_or("--parent is missing")?,
        icons,
        data: data.ok_or("--data is missing")?,
    })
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
    use super::{Options, parse};

    /// Parses `args`.
    fn run(args: &[&str]) -> Result<Options, String> {
        parse(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn reads_options() {
        assert_eq!(
            run(&["--parent", "12", "--icons", "34", "--data", "x"]),
            Ok(Options {
                parent: 12,
                icons: Some(34),
                data: "x".into()
            })
        );
        assert!(run(&["--parent", "12", "--data", "x"]).is_ok());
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
