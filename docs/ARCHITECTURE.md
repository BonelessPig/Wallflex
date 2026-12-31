# How the shared parts work

The parts of `src/` that aren't widgets, Win32 or one of the other
programs; those have a `CLAUDE.md` of their own.

- `src/main.rs`: entry point, dispatches on the command.
- `src/args.rs`, `src/color.rs`, `src/geometry.rs`: safe, unit-tested
  logic.
- `src/sensors.rs`: the `Snapshot` types and the pure sensor maths
  (rates, GPU usage by Task Manager's method, storage descriptor
  parsing). `src/text.rs`: snapshot to text lines for `--sensors`.
- `src/pace.rs`: performance. The config's `performance` ("smooth"
  default, or "light") caps a `Level` (Smooth: 0.4 s glides and
  visualizer at ~32 fps; Normal: 0.3 s / ~32 fps; Light: no glides,
  sensors once a second, visualizer ~16 fps; only the TV's dials and
  power use 64 fps, `frame_ms`). Each frame also makes Windows compose
  the desktop again on the GPU. `is_game` (by exe name, `NOT_GAMES`) and
  `set_game` hold it at Light during a game. The `Governor`
  throttles nothing until the PC's CPU or RAM is 90% used, then drops
  straight to Light, and climbs back one level per 10 calm seconds.
  Wallflex's own CPU (`win32/usage.rs`, by cycle count, not the
  tick-sampled process times) is only logged. Timer intervals sit
  just under whole 15.625 ms system ticks (15, 31, 62 ms), since a
  timer fires on the first tick after it's due. Over 120 MB private,
  pictures are dropped and the working set trimmed (health tick).
- `src/canvas.rs`: a small anti-aliased software rasteriser (rects,
  ring arcs, polylines, area fill) over a borrowed pixel slice, with an
  optional clip rectangle. No
  graphics library: Direct2D and GDI+ cost far more memory.
- `src/bmp.rs`: BMP writer for `--preview`.
- `src/backdrop.rs`: what's behind the widgets: `Background` (a colour
  or `Transparent`), an optional picture (`Wallpaper`: path, `Fit`
  (fill, fit, stretch, center, span), zoom, offset), and the placing:
  `views` gives each monitor a `View` (the picture fitted to a canvas:
  the monitor, or for span the box around every monitor sharing the
  picture; then zoomed about an anchor and shifted), and `map` turns a
  view into a `Mapping` (scaled size, source and dest rectangles).
  Span anchors are the middle of the edges a monitor shares with the
  others, so zoom keeps the seam lined up; the default span zoom is
  coarsest pitch / own pitch, so the picture is the same physical size
  everywhere. `ui.html` mirrors all of this in JS (`pictureViews`,
  `placePicture`); keep them in step. `Backdrop::layered` is true
  unless it's a plain colour.
- `src/edid.rs`: a monitor's size in mm from its EDID (first detailed
  timing, else the basic cm size) and the registry key it's under.
- `src/config.rs`: parses and validates `config.toml` (serde + toml)
  into `Settings`: background (`"#RRGGBB"` or `"transparent"`),
  `image` / `image_fit` (each layout may override all three;
  `image = ""` turns the picture off; `backdrop_for` resolves them;
  relative picture paths are made relative to the config's folder by
  `with_base_dir`), and layouts matched to monitors by
  `*` / `primary` / resolution / `DISPLAYn` (first match wins), each
  placing widgets by `Anchor` + offset in design units. `Anchor::place`
  positions within the work area and clamps to the monitor.
  `config.default.toml` is the commented default, written on first run
  and checked by a test to equal `Settings::default()`.
- `src/log.rs`: `log!` writes to stderr and `wallflex.log` next to the
  config. Use it instead of `eprintln!` in the running app.
- `src/discord/`: safe Discord code, ported from the user's
  DiscordBridge. `rpc.rs` frames the local pipe protocol over a
  `Transport` that also delivers UI commands (one blocking wait, no
  polling). `session.rs` signs in (OAuth token refresh), follows your
  call, speaking, notifications and the SERVER page's channels.
  `bot.rs` is the gateway protocol and member/presence cache for the
  optional bot. `model.rs` is the view types. All unit-tested with
  fake transports.
- `src/image.rs`: decoded pictures (premultiplied BGRA).
- `src/audio.rs`: sound to bars: sample formats to mono, the latest
  4096 samples, and an iterative FFT into 32 log-spaced bands (20 Hz
  to 20 kHz, with a 3 dB/octave tilt; 4096 so the bass bands get
  ~12 Hz bins). Bars are shaded green (quiet, bottom) through yellow
  and orange to red (loud, top), with frequency labels underneath. `src/widgets/visualizer.rs`
  draws them like the wallpaper's (0.7vh bars, 1.104vh apart, 7vh
  tall), rising fast and falling 5% a frame.
- `wallflex.manifest`: per-monitor DPI v2 and Windows 8+ support (needed
  for layered child windows); embedded by `build.rs`.
- `wallflex.ico`: the app icon (exe, tray, installer), drawn by
  `src/icon.rs` (test-only) at 16 to 128 px. A test fails if it no
  longer matches the drawing; `WALLFLEX_WRITE_ICON=1 cargo test icon`
  rewrites it. `build.rs` packs it into a `.res` file (resource id 1)
  for the linker, so no resource compiler is needed.
