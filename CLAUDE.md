# CLAUDE.md

Guidance for Claude Code when working in this repository.

## What this is

Wallflex: lightweight desktop widgets for Windows, drawn by one native
Rust process between the wallpaper and the desktop icons. It replaces
DiscordBridge, the PerformanceMonitor fork, the private ui-particles
wallpaper and Wallpaper Engine. Plan:
https://claude.ai/artifact/5PTjEbTctywWvkTJDFbAuy

**Lightweight comes first.** Budget: under 15 MB RAM, under 0.5% CPU, no
GPU use between repaints. Measure changes with `tools\measure.ps1`.

License: MIT OR Apache-2.0. Only the user's own code may come in from the
old repos (DiscordBridge, `windows_sensors.py`, their widget JS); the
fork's core and the Workshop authors' files are not licensed to copy.

## Standards (all enforced; a warning fails the build)

- `cargo fmt` (max width 80, from `rustfmt.toml`).
- `cargo clippy --all-targets -- -D warnings`, with `pedantic` plus the
  MISRA-style lints in `Cargo.toml` (no unwrap/expect/panic, no unchecked
  indexing, overflow or `as` casts).
- `unsafe` is denied everywhere except `src/win32/`, the reader's
  `src/bin/wallflex-reader/win32/` and the player's
  `src/bin/wallflex-player/win32/`, which opt in. Every
  `unsafe` block needs a `// SAFETY:` comment saying why it is sound.
- Every item, private ones included, has a doc comment.
- `clippy.toml` lets tests unwrap, expect, panic and index: a panic is
  how a test fails. Plain arithmetic is still linted in tests.
- Check every fallible result. Ignore one only with `let _ =` and a
  comment saying why that's fine.
- No magic numbers: named constants.
- Lines: aim for 80 characters, never over 100.

`cargo test` doesn't rebuild `target\debug\wallflex.exe`: `cargo build`
before trying anything with it.

Run before calling work done:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Rust lives in `%USERPROFILE%\.cargo\bin`; in Git Bash prepend it to
`PATH` if `cargo` isn't found.

## Where things are

The details are in files next to the code. **Read the one for the area
before changing it**; they hold what was learned the hard way. When you
learn something new, add it there, not here: this file is read every
session, so keep it short.

| Area | Code | Details |
| --- | --- | --- |
| Entry point, options | `src/main.rs`, `src/args.rs` | |
| Drawing, pace, backdrops, config, sound maths, Discord protocol | `src/*.rs`, `src/discord/` | `docs/ARCHITECTURE.md` |
| Widgets, TVs, players, monitors, props, weather | `src/widgets.rs`, `src/widgets/`, `src/tv.rs`, `src/deck.rs`, `src/crt.rs`, `src/skin.rs` | `src/widgets/CLAUDE.md` |
| Windows: surfaces, timers, mouse, sensors, audio | `src/win32/` | `src/win32/CLAUDE.md` |
| Settings app | `src/bin/wallflex-settings/` | its `CLAUDE.md` |
| Guides reader | `src/bin/wallflex-reader/` | its `CLAUDE.md` |
| Video player | `src/bin/wallflex-player/` | its `CLAUDE.md` |
| What was measured | | `docs/MEASUREMENTS.md` |

Rules that cut across all of it:

- Drawing is by our own `Canvas` in software, plus GDI for text. No
  Direct2D or other graphics library: they cost far more memory.
- Redraw only what changed (`*_areas` in `Dashboard`, `*_rects` in
  `paint.rs`). The cost is pixels blended, not the number of paints.
- The mouse hook runs on its own thread; never move it to the UI thread.
- Layouts are in design units: 1 unit = 0.1% of the monitor's height.
- A look for every widget is a `Gel` (`src/widgets/gel.rs`); lists of looks
  are built from it, so never write one out. Styles people make are data
  (`src/widgets/own.rs`, `docs/STYLES.md`).
- A new widget kind touches `Widget` in `src/widgets.rs`, `parse_widget`
  in `src/config.rs`, `preview_all` in `src/main.rs`, and `KINDS`,
  `GUESS` and `LOOKS` in `ui.html`; the compiler finds the rest.
- Never print, log or commit Discord secrets, or where the PC is. The
  webcam is off until it's clicked; test it with a fake device only.
- Before 1.0: note user-visible changes in `CHANGELOG.md`, and keep
  `docs/SETUP.md` and `config.default.toml` in step.

## Running and checking

- `wallflex --preview <height> <file.bmp>` renders the widgets with live
  data as they'd look on a monitor that tall: the way to check a
  change at 1080, 1440 and 2160 without anything on screen.
- `cargo run -- --color FF00FF` makes the surfaces obvious.
  `target\debug\wallflex.exe --diagnose` lists `Progman`'s children
  front to back; the surfaces must sit between `SHELLDLL_DefView` and
  `WorkerW`.
- Stop a running copy with `wallflex --quit`. Only one copy runs at a
  time.
- `--preview <h> <file> --widget discord` (or `discord-inbox`) draws
  the Discord widget with sample data and real downloaded avatars.
  `--widget all` treats `<file>` as a folder and saves every widget and
  look, see-through (BMPs with alpha: `panel.bmp`, ..., `gpu1.bmp`,
  `youtube-vintage.bmp`, `cpu-hologram.bmp`; Discord without avatars).
- Discord credentials and the bot token live in `[discord]` in the
  config; the OAuth token is `discord-token.json` next to it. Never
  print or commit them.
- `docs/screenshot.png` (in the README) is the settings app's drawing of a
  monitor with our own office wallpaper and `--preview`'s sample data (no
  real Discord data), taken headless. Never use a capture of the user's
  desktop; it shows their friends, servers and media.
- Versioning: SemVer, tags `vX.Y.Z`; before 1.0, minor = features or
  config changes, patch = fixes. Note user-visible changes under
  `## [Unreleased]` in `CHANGELOG.md` as they're made. `tools\release.ps1`
  publishes the version in `Cargo.toml` (checks, package, tag, GitHub
  release with the changelog's notes).
- `tools\package.ps1` also runs `node --check` on the `<script>` of
  `shell.html` and `ui.html` (warns and skips without Node).
- `tools\package.ps1` builds `dist\wallflex-<version>.zip` (exe,
  `docs/SETUP.md`, the default config, licences) and the installer
  `dist\wallflex-<version>-setup.exe` from `installer\wallflex.iss`
  (Inno Setup 6, per user, no admin, into `%LOCALAPPDATA%\Wallflex`;
  ISCC is in `%LOCALAPPDATA%\Programs\Inno Setup 6`). Never change its
  `AppId`. Test it with `/VERYSILENT /DIR=<scratch>`: its install and
  uninstall run `--quit`, which closes the user's running copy, and the
  startup task rewrites their `Run` value, so save and restore both.
  `docs/SETUP.md` is the friend-facing guide: keep it in step with the
  config, menu and installer.
- Test layouts with `--config <file>` instead of editing the user's
  real `%APPDATA%\Wallflex\config.toml`; the log goes next to that
  file.
- The user's own copy is installed by the setup into
  `%LOCALAPPDATA%\Wallflex` (started at sign-in via the HKCU Run key);
  update it by running a newer `dist\wallflex-<version>-setup.exe`,
  which quits the running copy first. The old setup (DiscordBridge
  task, PerformanceMonitor and Wallpaper Engine services, WEAdapterFix)
  is disabled; its backups have been deleted.
- Don't restart Explorer or put the PC to sleep to test without asking
  the user first: restarting Explorer closes their File Explorer windows.
