# The Win32 layer

- `desktop.rs`: finds where to draw. Explorer's split desktop has two
  shapes: **Raised** (Windows 11 24H2+: surfaces are layered children
  of `Progman`, directly below `SHELLDLL_DefView`) and **Classic**
  (surfaces inside the wallpaper `WorkerW`). Undocumented; message
  `0x052C` with wParam `0xD` asks Explorer to split.
- `app.rs`: hidden controller window and message loop (`app/tvs.rs` works
  the TVs, `app/looks.rs` loads pictures and `app/pace.rs` runs the
  timers). A sensor
  tick every 0.5 s: the CPU and network every tick (repainting only
  their blocks), the GPUs, RAM, SSDs and a config-file change check
  every other tick. The CPU and GPU counters are separate PDH
  queries because the GPU engine counter (one instance per process
  per engine) is the expensive one. Health check every 5 s; rebuilds
  on config change, Explorer restart (`TaskbarCreated`), display change
  and resume. A work-area change (`SPI_SETWORKAREA`: an app bar or the
  taskbar) just moves the widgets, 300 ms later. The pinned reader's strip
  is given back (`monitors::list`): it covers widgets, not moves them. A bad config is logged and the old settings kept.
- Layered backdrops (transparent or a picture) don't draw the
  widgets into the surface. `layer.rs`: each widget gets its own
  per-pixel-alpha window (`UpdateLayeredWindowIndirect`, from the
  widget's DIB, only the changed rectangle), inside a widget-sized
  colour-keyed *frame* that's a child of the desktop host. The canvas
  keeps premultiplied alpha (`Canvas::clear`), and `paint.rs` draws
  labels white on black into a small mask (greyscale font quality)
  and blends them in. The surface is then alpha 0 (transparent) or
  the colour, painted once; a picture gets its own window
  (`PictureWindow`), sized to where the picture goes and painted once
  after it's shown, by `wallpaper.rs` (WIC, scaled and drawn in 1 MB
  bands, so no monitor-sized copy is ever held). Z-order: icons,
  widget frames, picture, surface. What was learned the hard way
  (24H2, Raised): per-pixel-alpha children of `Progman` never show
  (the call succeeds) but do inside a colour-keyed child; Windows
  only takes per-pixel pixels from a buffer the size of the whole
  window; a colour-keyed window costs a copy of its pixels in our
  working set (66 MB for both monitors), so never key a monitor-sized
  one; a parent at alpha 0 hides its children; a layered window only
  keeps GDI painting done while it's visible.
- `surface.rs`: one window per monitor. `paint.rs`: GDI background
  plus the layout's widgets, each with its own persistent DIB section:
  the canvas draws straight into it, GDI adds the text (Bahnschrift,
  built into Windows; the wallpaper's own font isn't ours to ship) and
  BitBlts it in. Only the widgets' areas are repainted each second,
  and `WM_PAINT` redraws just the rectangles in the window's update
  region (clipped canvas + clipped text), so glide frames redraw only
  the moving parts. `app.rs` runs a 33 ms frame timer only while a
  glide is under way.
  Scale = monitor height / 1000 (at least 1 px per unit) x layout size
  x the widget's own `size` (`Painter::scale_of`; offsets use the
  layout's scale alone).
- `monitors.rs`: each monitor's rectangle, work area, name, size in
  mm (EDID from the registry, via `EnumDisplayDevicesW` with
  `EDD_GET_DEVICE_INTERFACE_NAME`) and primary
  flag.
- `discord/`: the session thread plus a pipe-reader thread
  (overlapped I/O on `\\.\pipe\discord-ipc-N`), the bot thread plus a
  websocket-reader thread (`gateway.rs`), and `focus.rs` (raise
  Discord's window after opening a `discord://` link).
- `audio.rs`: WASAPI loopback capture of the default speakers on its
  own thread (event-driven, so it sleeps in silence), reopened when
  the default device changes. It posts `WM_AUDIO` when sound starts;
  `app.rs` then runs a 33 ms visualizer timer until the sound stops
  and the bars are down, and rests it while
  `SHQueryUserNotificationState` reports a full-screen app. Capture
  only runs while a layout has a visualizer.
- `media.rs` (+ safe `src/media.rs`): now playing. A thread polls
  Windows' media sessions (WinRT `GlobalSystemMediaTransportControls`)
  every 2 s, picks one (playing > paused; music apps > browsers >
  others), and on a new song decodes its thumbnail (WIC via
  `CreateStreamOverRandomAccessStream`, cropped square). It posts
  `WM_MEDIA`; the visualizer shows art left of the bars and the title
  (scrolling in a clipped box when long) and artist underneath. The
  thread also has the music app do what the players' buttons say
  (`AppCommand`; the thread wakes for one at once) and reports whether it
  plays and how far along it is (`take_app`), which repaints nothing by
  itself. Our own player's session has the app id `msedgewebview2.exe`,
  as any other WebView2 app's would: it's shown, but never worked as an
  app. Never log titles or artists. Apps say where they are late: up to
  5 s after a seek, and not at all while paused, so `Watch::sent` keeps
  where they were sent until they do. Apple Music's app can't seek (its
  rewind and fast forward change song) and gives "artist — album" as the
  artist. Test with `cargo test works_an_app -- --ignored`, which plays
  silence (`tools\silent-session.ps1`) and leaves other apps alone.
- Covered widgets (`cover.rs`, `check_cover` in `app.rs`): at any
  level, a widget whose middle shows an app window covering all of it
  (`WindowFromPoint`; layered windows don't count) isn't drawn and its
  buffers are freed (`Painter::hide_covered`), until it shows again.
  Checked with each full reading and when a window event arrives
  (`Watch`, `WM_WINDOWS`). A covered TV gets `Command::Hide`: the
  browser is made invisible, with a low memory target, and the sound
  plays on. With every widget covered for 10 s (at once in a game) the
  app sleeps: sensor, frame and visualizer timers stop, the audio and
  media threads end, the working set is trimmed, and a 1 s wake timer
  checks for a widget to show again.
- Games (`check_game`): a window in front filling its monitor for
  1.5 s that isn't a known viewer means Light, no audio or media
  threads, no mouse hook, and `usage::give_way` (lower priority, power
  throttling), until it's left.
- The visualizer rests while nothing that moves with the sound can be
  seen (`Surface::shows_sound`), or in a game.
- `paint.rs` keeps drawn text (`DrawnText`), so a frame only blends it.
- `[panel]` (`Parts`): which parts the panel, `gpus` and `info` widgets
  show; `Dashboard::panel_layout` reflows them. `[network] max_mbps`
  plus the adapter's link speed set where the graph's colours (the
  visualizer's green-to-red scale) reach red.
- `http.rs`: WinHTTP requests and websockets (no TLS library).
  `images.rs`: download + WIC decode on a thread, with retries.
- `tray.rs`: the notification-area icon (the exe's icon resource at
  the small-icon size) and its menu ("Open settings" starts
  `wallflex-settings.exe` if installed); `app.rs` handles the choices and
  re-adds the icon when Explorer restarts. `startup.rs`: "Start with
  Windows" as an HKCU `Run` value.
- `update.rs` (+ safe `src/update.rs`): asks GitHub for the latest release
  a minute after starting, then daily (hourly after a failure), on a
  thread that ends with the answer. Driven by the full sensor tick, so it
  rests during games and while asleep. Links are built from
  the version numbers, never taken from the answer. `install` (the tray
  item, or `--update` for the settings app) downloads the setup to
  `%TEMP%\wallflex-update` in pieces (never whole in memory), compares its
  SHA-256 (`hash.rs`, BCrypt) with GitHub's `digest` and runs it with
  `/SILENT /RELAUNCH=1`; `DeinitializeSetup` in `wallflex.iss` starts
  Wallflex again even if it failed. `/MERGETASKS=!startup`, or the setup's
  remembered choice would turn "Start with Windows" back on. Only where
  `unins000.exe` is next to the exe: a zip copy would get a second one.
  Run the setup through the shell: a child would inherit the settings
  app's pipe, which it waits on. And with `SEE_MASK_NOASYNC`: without it
  `--update` exited before the setup had started, and nothing happened. Ask for real with
  `cargo test asks_github -- --ignored`.
- `mouse.rs`: the WH_MOUSE_LL hook runs on its own thread that only
  pumps messages. Windows waits for low-level hooks before moving the
  cursor, so a hook on the painting thread lagged the mouse badly
  whenever frames were busy (seen with full-screen YouTube and the
  visualizer at ~60 fps). Never move it back to the UI thread.
- Clicks: a WH_MOUSE_LL hook (only while Discord is set up) notes a
  press and release at the same spot, and only acts when the desktop
  itself is under the pointer. It swallows only presses on a TV's
  dial. Pointer moves only matter inside the Discord widget's rectangles (cached
  after each paint): there, one `WM_DESKTOP_HOVER` at a time carries
  the position, and the widget repaints only when the hovered control
  changes (notes, the view toggle, SERVER buttons and list).
- Discord text goes through `model::clean_text` (via `fit`): GDI draws
  invisible characters such as Discord's direction isolates as boxes,
  and has no colour emoji (they draw in one colour).
- `sensors/`: raw readings, all from built-in Windows sources with no
  admin: `pdh.rs` (CPU per core and clock, GPU engine use, VRAM in
  use), `gpu.rs` (D3DKMT: temperature, fan, power, VRAM size),
  `net.rs` (interface byte counters), `disk.rs` (SSD temperature
  query; hard drives skipped so they never spin up). Ported from the
  user's own `windows_sensors.py`.
