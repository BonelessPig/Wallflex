//! Command-line options.

use std::fmt;

use crate::color::Rgb;

/// Help text shown by `--help` and after a usage error.
pub const USAGE: &str = "\
Usage: wallflex [options]

Draws CPU, network and GPU widgets on a solid background behind the
desktop icons, laid out by %APPDATA%\\Wallflex\\config.toml.

Options:
  --color <RRGGBB>  background colour, overriding the config file
  --config <FILE>   use this settings file instead
  --base <DIR>      find that file's pictures and TVs from this folder
  --sensors         print one sensor reading, then exit
  --preview <HEIGHT> <FILE>
                    save the widgets as a BMP, as they'd look on a
                    monitor HEIGHT pixels tall, then exit
  --widget <KIND>   the widget --preview draws: panel (default), cpu,
                    network, gpus, info, guides, settings, clock, camera,
                    lamp, mug, books, phone, youtube, or with sample data
                    weather, visualizer, discord, discord-avatars or
                    discord-inbox; or all, with FILE a folder to save
                    each widget in as <kind>.bmp
  --check           check the settings file, print what's wrong, exit
  --info            print the version, monitors, GPUs and TVs as JSON,
                    then exit
  --check-update    ask GitHub for a newer version, print it as JSON, exit
  --open-site <LINK>
                    open a channel's website in a window, to sign in
  --update          download and install the newer version, if there is
                    one and this copy is from the setup, then exit
  --diagnose        print how the desktop windows are laid out, then exit
  --quit            stop the running copy of Wallflex
  -h, --help        show this help";

/// What the program was asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Draw until told to quit.
    Run,
    /// Ask a running copy to quit.
    Quit,
    /// Print the desktop window layout.
    Diagnose,
    /// Print one sensor reading.
    Sensors,
    /// Save the widgets as a BMP.
    Preview {
        /// Monitor height to render for, in pixels.
        height: u32,
        /// Where to save the BMP.
        path: String,
    },
    /// Check the settings file and say what's wrong with it.
    Check,
    /// Print the version, monitors, GPUs and TVs as JSON, for the
    /// settings app.
    Info,
    /// Print as JSON whether there's a newer version, for the settings app.
    CheckUpdate,
    /// Install the newer version, for the settings app.
    Update,
    /// Open a channel's website in a window, to sign in.
    OpenSite(String),
    /// Print the help text.
    Help,
}

/// Everything parsed from the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// What to do.
    pub command: Command,
    /// Background colour from `--color`, overriding the config file.
    pub background: Option<Rgb>,
    /// Settings file from `--config`, instead of the default one.
    pub config: Option<String>,
    /// Folder from `--base` that the settings' relative paths are in,
    /// instead of the settings file's own.
    pub base: Option<String>,
    /// The widget `--preview` draws, from `--widget`.
    pub widget: PreviewWidget,
}

/// What `--preview` draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewWidget {
    /// The full panel.
    #[default]
    Panel,
    /// CPU threads.
    Cpu,
    /// Network graph.
    Network,
    /// GPU rings.
    Gpus,
    /// RAM and SSD line.
    Info,
    /// Discord, in a sample call.
    Discord,
    /// Discord, in a sample call, avatars only.
    DiscordAvatars,
    /// Discord's INBOX page with sample notifications.
    DiscordInbox,
    /// The music visualizer with sample bars.
    Visualizer,
    /// The guides book icon.
    Guides,
    /// The wall clock.
    Clock,
    /// The settings gear.
    Settings,
    /// The security camera.
    Camera,
    /// Something for the desk or shelf, as it comes without a style.
    Prop(crate::widgets::Prop),
    /// The newspaper with the weather, with sample weather.
    Weather,
    /// The `YouTube` widget, not playing.
    Youtube,
    /// Every widget, each to its own file in a folder.
    All,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            command: Command::Run,
            background: None,
            config: None,
            base: None,
            widget: PreviewWidget::Panel,
        }
    }
}

/// Why the command line could not be parsed.
#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    /// An argument that isn't an option Wallflex knows.
    Unknown(String),
    /// An option that needs a value was last on the line.
    MissingValue(&'static str),
    /// An option's value isn't valid.
    BadValue {
        /// The option.
        option: &'static str,
        /// The value given.
        value: String,
    },
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(arg) => write!(f, "unknown argument '{arg}'"),
            Self::MissingValue(option) => {
                write!(f, "{option} needs a value")
            }
            Self::BadValue { option, value } => {
                write!(f, "'{value}' is not a valid value for {option}")
            }
        }
    }
}

impl std::error::Error for ArgError {}

/// Parses the arguments that follow the program name.
///
/// # Errors
///
/// Returns an [`ArgError`] for an unknown option, a missing value or a
/// value that doesn't parse.
pub fn parse<I>(args: I) -> Result<Options, ArgError>
where
    I: IntoIterator<Item = String>,
{
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--color" => {
                let value =
                    args.next().ok_or(ArgError::MissingValue("--color"))?;
                let color =
                    Rgb::from_hex(&value).ok_or(ArgError::BadValue {
                        option: "--color",
                        value,
                    })?;
                options.background = Some(color);
            }
            "--config" => {
                let value =
                    args.next().ok_or(ArgError::MissingValue("--config"))?;
                options.config = Some(value);
            }
            "--base" => {
                let value =
                    args.next().ok_or(ArgError::MissingValue("--base"))?;
                options.base = Some(value);
            }
            "--sensors" => options.command = Command::Sensors,
            "--preview" => {
                let height =
                    args.next().ok_or(ArgError::MissingValue("--preview"))?;
                let path =
                    args.next().ok_or(ArgError::MissingValue("--preview"))?;
                let height =
                    height.parse::<u32>().ok().filter(|h| *h > 0).ok_or(
                        ArgError::BadValue {
                            option: "--preview",
                            value: height,
                        },
                    )?;
                options.command = Command::Preview { height, path };
            }
            "--widget" => {
                let value =
                    args.next().ok_or(ArgError::MissingValue("--widget"))?;
                options.widget = match value.as_str() {
                    "panel" => PreviewWidget::Panel,
                    "cpu" => PreviewWidget::Cpu,
                    "network" => PreviewWidget::Network,
                    "gpus" => PreviewWidget::Gpus,
                    "info" => PreviewWidget::Info,
                    "discord" => PreviewWidget::Discord,
                    "discord-avatars" => PreviewWidget::DiscordAvatars,
                    "discord-inbox" => PreviewWidget::DiscordInbox,
                    "visualizer" => PreviewWidget::Visualizer,
                    "guides" => PreviewWidget::Guides,
                    "camera" => PreviewWidget::Camera,
                    "weather" => PreviewWidget::Weather,
                    "clock" => PreviewWidget::Clock,
                    "settings" => PreviewWidget::Settings,
                    "youtube" => PreviewWidget::Youtube,
                    "all" => PreviewWidget::All,
                    kind => match crate::widgets::Prop::named(kind, None) {
                        Some(Ok(prop)) => PreviewWidget::Prop(prop),
                        _ => {
                            return Err(ArgError::BadValue {
                                option: "--widget",
                                value,
                            });
                        }
                    },
                };
            }
            "--open-site" => {
                let link =
                    args.next().ok_or(ArgError::MissingValue("--open-site"))?;
                options.command = Command::OpenSite(link);
            }
            "--diagnose" => options.command = Command::Diagnose,
            "--quit" => options.command = Command::Quit,
            "--check" => options.command = Command::Check,
            "--info" => options.command = Command::Info,
            "--update" => options.command = Command::Update,
            "--check-update" => options.command = Command::CheckUpdate,
            "-h" | "--help" => options.command = Command::Help,
            _ => return Err(ArgError::Unknown(arg)),
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::{ArgError, Command, Options, parse};
    use crate::color::Rgb;

    fn run(args: &[&str]) -> Result<Options, ArgError> {
        parse(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn no_arguments_gives_defaults() {
        assert_eq!(run(&[]), Ok(Options::default()));
    }

    #[test]
    fn reads_color() {
        assert_eq!(
            run(&["--color", "#ff0000"]),
            Ok(Options {
                command: Command::Run,
                background: Some(Rgb { r: 255, g: 0, b: 0 }),
                config: None,
                base: None,
                widget: super::PreviewWidget::Panel,
            })
        );
    }

    #[test]
    fn reads_commands() {
        let command = |args| run(args).map(|o| o.command);
        assert_eq!(command(&["--quit"]), Ok(Command::Quit));
        assert_eq!(command(&["--diagnose"]), Ok(Command::Diagnose));
        assert_eq!(command(&["--sensors"]), Ok(Command::Sensors));
        assert_eq!(command(&["--check"]), Ok(Command::Check));
        assert_eq!(command(&["--info"]), Ok(Command::Info));
        assert_eq!(command(&["--update"]), Ok(Command::Update));
        assert_eq!(command(&["--check-update"]), Ok(Command::CheckUpdate));
        assert_eq!(
            command(&["--open-site", "x"]),
            Ok(Command::OpenSite("x".to_owned()))
        );
        assert!(command(&["--open-site"]).is_err());
        assert_eq!(
            command(&["--preview", "2160", "a.bmp"]),
            Ok(Command::Preview {
                height: 2160,
                path: "a.bmp".to_owned()
            })
        );
        assert!(command(&["--preview", "0", "a.bmp"]).is_err());
        assert!(command(&["--preview", "1080"]).is_err());
        assert_eq!(command(&["-h"]), Ok(Command::Help));
    }

    #[test]
    fn reports_errors() {
        assert_eq!(
            run(&["--bogus"]),
            Err(ArgError::Unknown("--bogus".to_owned()))
        );
        assert_eq!(run(&["--color"]), Err(ArgError::MissingValue("--color")));
        assert_eq!(
            run(&["--color", "red"]),
            Err(ArgError::BadValue {
                option: "--color",
                value: "red".to_owned(),
            })
        );
    }
}
