# Wallflex

[![CI](https://github.com/BonelessPig/Wallflex/actions/workflows/ci.yml/badge.svg)](https://github.com/BonelessPig/Wallflex/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/BonelessPig/Wallflex)](https://github.com/BonelessPig/Wallflex/releases/latest)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6)](docs/SETUP.md)

Lightweight desktop widgets for Windows, drawn behind the desktop icons.
No Wallpaper Engine, no browser engine, no admin rights. It keeps itself
under 120 MB of memory (typically 20 to 40 MB) and eases off when your
PC is nearly full.

![An office wallpaper with Wallflex's widgets on it: a computer monitor with
the PC's readings, a Discord call on a chalkboard, music players, clocks, a
lamp, books, a mug and a TV](docs/screenshot.png)

**[Download the latest release](https://github.com/BonelessPig/Wallflex/releases/latest)**
and see [docs/SETUP.md](docs/SETUP.md) to get started. To make a look of
your own, see [docs/STYLES.md](docs/STYLES.md).

Wallflex draws between the wallpaper and the icons on every monitor: a
solid colour, a picture of your own, or nothing (so your Windows
wallpaper shows through), with widgets placed by a layout per monitor:

- **CPU threads:** a column per thread, grouped by real core, with the
  clock.
- **Network:** the last 30 seconds (or as long as you like) of
  download and upload, shaded green to red as it nears your
  connection's speed.
- **GPU rings:** per GPU, load, VRAM, temperature, power and fan.
- **RAM and SSDs:** RAM use with a bar per memory stick, SSD
  temperatures. The whole panel can sit on an old CRT computer monitor,
  whose PAGE button turns it to the weather.
- **Discord** (optional): your call (who's talking, muted, deafened, on
  camera, sharing), recent notifications (click one to open it), a
  server's voice channels, and which friends are online.
- **Music visualizer** (optional): 32 bands from 20 Hz to 20 kHz for
  whatever your speakers play, with the song's art, title and artist.
  Plain, or as a record player, pocket cassette player, cassette deck,
  8-track player, portable CD player or pocket music player, whose buttons
  work what's playing: **Spotify, Apple Music, SoundCloud** in a browser
  and other music apps, or the TV. There's nothing to sign in to.
- **TV** (optional): YouTube, Twitch, Kick, Spotify, Apple Music,
  SoundCloud and other sites, playing behind your icons on a vintage TV
  (or your own, or none) whose dials
  change the channel and the volume. The player is a separate program that uses
  Windows' own WebView2 (about 300 MB), only while a video is open.
- **Weather:** your area or a place you pick, as a newspaper, on a
  screen or as a TV channel.
- **Clocks:** wall clocks, a flip clock, futuristic ones and a speaker dock
  with a music player in it.
- **Guides** (optional): a book that opens your notes, PDFs and web pages
  in a reader beside your work.
- **For the desk and shelf:** lamps that switch on and off, a mug to sip
  from, a telephone, and books that each hold a note.

Most have a vintage and a futuristic look, two from the 2000s (see-through
candy plastic, and lime and black), an Art Deco one, a pirate one, a Wild
West one and one for the beach. A **theme** puts one of those on
everything, with a choice of wallpapers, and **scenes** switch between
whole setups in a click. You can pick the colour of the plastic or the
kind of wood they're made of, or **make a style of your own** from a few
colours and share it as a folder.

Everything glides smoothly while your PC has room and eases off when
it's busy (or set `performance = "light"`). Sizes follow the monitor's
height, so the widgets look the same at any resolution.

## Tray icon

Wallflex puts an icon in the notification area (Windows 11 hides it
under **^** at first). Its menu says when a newer version is out
(asked of GitHub once a day, unless `check_for_updates = false`), opens
the settings or the log, turns
**Start with Windows** on or off (a value under the current user's
`Run` key, no admin), and quits.

## Discord

Discord needs your own application from
<https://discord.com/developers/applications>: copy its client id and
secret from the OAuth2 page and add the redirect `http://localhost`
there, then fill in `[discord]` in the config and add a widget with
`kind = "discord"`. The first time, Discord asks you to approve
Wallflex.

For who's online and the FRIENDS page, also set `bot_token` (the
application's bot, with the Presence and Server Members intents turned
on, added to your servers) and `friends` (user ids: Discord settings >
Advanced > Developer Mode, then right-click a name > Copy User ID).

Discord only allows its local connection for an application's owner and
up to 50 testers, so each friend makes their own application.

## Settings

On first run Wallflex writes `%APPDATA%\Wallflex\config.toml`, with
comments explaining every option. Changes apply about a second after you
save.

The optional settings app, `wallflex-settings.exe`, edits the same
file in a window. It shows the monitors with live previews of the
widgets, which you drag into place, and has forms for everything else.
It serves one page on `127.0.0.1` (guarded by a random token) and
opens it in the guides reader's window, in the same theme, or in an Edge
app window if the reader isn't installed. It asks `wallflex.exe` to check,
preview and list monitors (`--check`, `--preview ... --widget all`,
`--info`), so the two always agree. It runs only while its window is
open; the installer lets you leave it out.

The file sets:

- the background: a colour, transparent, or a picture (fill, fit,
  stretch, centre, or one spanned across monitors at the same physical
  size), for all monitors or per layout;
- a layout per monitor (all monitors, the primary one, a resolution such
  as `3440x1440`, or a name such as `DISPLAY2`);
- each widget's corner or edge and its distance from it, measured from
  the area the taskbar leaves free, plus an overall size per layout.

Wallflex goes online only for what you add: Discord, the TV, pictures for
them, and the weather (from [Open-Meteo](https://open-meteo.com/), which
gets a position rounded to about a kilometre).

`performance = "smooth"` (the default) animates at about 30 frames a
second until the PC's CPU or RAM is 90% used, then drops to light;
`performance = "light"` turns the glides off and reads sensors once a
second. Either way Wallflex holds itself under 120 MB. Widgets that
other windows cover aren't drawn, and with every widget covered Wallflex
sleeps until one shows again. While a game fills the screen it gives
way: light mode, no visualizer, and a lower priority.

If the file has a mistake, Wallflex keeps the previous settings and
explains the problem in `%APPDATA%\Wallflex\wallflex.log`.

## Build

Needs Rust (stable, 1.88 or later) with the MSVC toolchain.

```
cargo build --release
```

The exe is `target\release\wallflex.exe`.

## Run

```
wallflex                      black background and sensor panel
wallflex --color 203040       background colour, overriding the config
wallflex --config my.toml     use another settings file
wallflex --sensors            print one sensor reading and exit
wallflex --preview 2160 a.bmp save the widgets as they'd look on a 2160p monitor
wallflex --preview 1440 a.bmp --widget discord   ... the Discord widget, sample data
wallflex --check              check the settings file and say what's wrong
wallflex --info               print the monitors and GPUs as JSON
wallflex-settings             open the settings app (--window: a window of its own,
                              --browser: default browser)
wallflex --quit               stop the running copy
wallflex --diagnose           show how Explorer's desktop windows are laid out
```

Release builds have no console window; stop them from the tray menu
or with `--quit`. Debug
builds (`cargo run`) keep a console, and Ctrl+C stops them.

## Measuring

`tools\measure.ps1` runs the release build and reports RAM, CPU, threads
and whether a GPU driver was loaded:

```
powershell -ExecutionPolicy Bypass -File tools\measure.ps1 -Seconds 30
```

## Packaging

`tools\package.ps1` runs the checks, builds the release and writes
`dist\wallflex-<version>.zip` with the exe, the setup guide, the
default settings and the licences, and the installer
`dist\wallflex-<version>-setup.exe` from `installer\wallflex.iss`. The
installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install JRSoftware.InnoSetup`); `-NoInstaller` makes only the
zip:

```
powershell -ExecutionPolicy Bypass -File tools\package.ps1
```

## Releases

Versions follow [Semantic Versioning](https://semver.org/), tagged
`vX.Y.Z`; before 1.0 the minor number goes up for new features or
changed settings and the patch number for fixes. Changes are listed in
[CHANGELOG.md](CHANGELOG.md). To release: set the version in
`Cargo.toml`, move the changelog's Unreleased notes under it, commit and
push, then run `tools\release.ps1` (it packages, tags and publishes the
GitHub release with the installer and the zip).

## Finding your way round the code

[CLAUDE.md](CLAUDE.md) has the map; each area's details are in a
`CLAUDE.md` next to its code and in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and what was measured is in
[docs/MEASUREMENTS.md](docs/MEASUREMENTS.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
