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

Run before calling work done:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Rust lives in `%USERPROFILE%\.cargo\bin`; in Git Bash prepend it to
`PATH` if `cargo` isn't found.

## Structure

- `src/main.rs`: entry point, dispatches on the command.
- `src/args.rs`, `src/color.rs`, `src/geometry.rs`: safe, unit-tested
  logic.
- CPU columns follow the real core layout (`GetLogicalProcessorInformationEx`,
  read once), and per-thread loads are kept by processor number, so a
  PDH reading that skips an instance can't shift or regroup the
  columns (it used to show 5 cores or 11 single threads).
- `src/sensors.rs`: the `Snapshot` types and the pure sensor maths
  (rates, GPU usage by Task Manager's method, storage descriptor
  parsing). `src/text.rs`: snapshot to text lines for `--sensors`.
- `src/widgets.rs`: the widgets, redrawn from the user's wallpaper
  designs (`cpu-cores.js`, `net-graph.js`, `gpu-rings.js` + CSS in
  `PerformanceMonitor\wallpaper`). Sizes are design units: 1 unit = 0.1%
  of the monitor height (the wallpaper's 0.1vh), also the line weight.
  `Dashboard` holds the latest reading and the network history
  (`[network] seconds`, 30 by default; drawn as rounded, filled
  curves), draws shapes to a `Canvas` and returns text as `Label`s.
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
- `src/widgets/motion.rs`: the glide. After each reading the CPU
  columns, GPU rings and RAM bar ease to the new values over 0.3 s
  (text changes at once); `Dashboard::moving_areas` says which parts
  move. Previews call `settle()`.
- `src/canvas.rs`: a small anti-aliased software rasteriser (rects,
  ring arcs, polylines, area fill) over a borrowed pixel slice, with an
  optional clip rectangle. No
  graphics library: Direct2D and GDI+ cost far more memory.
- `src/bmp.rs`: BMP writer for `--preview`.
- `src/bin/wallflex-settings/`: the optional settings app, a second
  binary using only std + serde_json + toml (no `unsafe`, no Win32).
  `server.rs` serves `ui.html` on `127.0.0.1:<random port>`; API calls
  need the token from the page's address (`X-Wallflex-Token`) and a
  matching `Host`. It never validates or renders itself: it runs
  `wallflex.exe --check`, `--info` and `--preview 1000 <dir> --widget
  all --config <draft>` next to it, so it can't disagree with the
  app. Saving checks first, refuses if the file's stamp changed since
  loading (409), keeps `config.toml.bak` and swaps the file in by
  rename. The page heartbeats; the app exits ~4 s after the window
  closes (5 min of silence otherwise). The page never says "layout" or
  "unit": it's organised by monitor (`selMon`; `sharedNote` splits or
  copies a setup, `spareLayouts` are ones no monitor uses), and a
  widget's options, `[panel]` and `[network]` included, are in its own
  editor (`widgetEditor`). Undo is JSON snapshots of `model`
  (`record`, `step`), so everything edited must go through `changed()`.
  `renderPane` rebuilds the whole tab but waits while the mouse is
  down on it and keeps the focus. Previews are see-through and cover
  every look (`visualizer-<style>`, `youtube-<tv>`, `panel-<style>`),
  so choosing one draws nothing new. `ui.html` mirrors
  `Anchor::place` and monitor matching in JS; drags re-pick the anchor
  by which third the widget's centre is in. It writes TOML itself
  (the user's comments are not kept). `POST /api/picture` (body: the
  path) returns a picture file so the page can draw it on the
  monitors; only picture extensions, up to 128 MB. `library.rs` is the
  picture library, `Pictures\` next to the config (settings store the
  relative `Pictures\<name>`, which wallflex already resolves). The
  page's "Browse..." gallery lists it (`GET /api/library`), loads
  thumbnails (`GET /api/library/file?t=&n=`: token in the address,
  since `<img>` can't send headers), imports by upload (`POST
  /api/library/import`, name percent-encoded in `X-Wallflex-Name`; the
  only route allowed a body over 1 MB, and only with the token) and
  deletes. `library::resolve` checks every name (plain parts, at most
  4 folders deep, a picture extension) so nothing outside is touched;
  a taken name gets ` (2)`, an identical file is reused. `scenes.rs`
  keeps the **Scenes** tab's saved setups in `scenes.json` next to the
  config (`GET`/`POST /api/scenes`, with a stamp like the config's):
  each is a name and TOML of the layouts, backgrounds, `[panel]`, TV
  look and graph seconds. It refuses a `[discord]` table, so secrets
  never get in. `withScene` in the page lays one over the current
  `model`, keeping everything else, and switching saves at once. "Real size" draws
  each monitor shrunk by its pitch about its shared edges (from
  `--info`'s `mm`), so a span lines up there as on the desk. `window.rs` opens Edge with
  `--app=`, else the default browser. The tray's "Open settings"
  starts it with `--config` when it sits next to `wallflex.exe`, else
  opens the file. Test with `--no-open --config <scratch file>` and
  curl (copy the token from its output).
- `src/bin/wallflex-reader/`: the optional guides reader, a third
  binary, started by the `guides` widget (`src/widgets/guides.rs`, with
  `style = "book"` a leather book for a wallpaper's desk, else a
  book icon; `Action::OpenGuides` makes `app.rs` run
  `wallflex-reader.exe --at X,Y --config <path>`; the mouse hook runs
  while Discord or a guides widget is set up). It shows Markdown,
  HTML, PDF and text files from `Guides\` next to the config in a
  borderless WebView2 window (`webview2-com`, static loader, so no DLL
  to ship). Only its `win32/` uses `unsafe`. One copy: a second start
  sends its point by `WM_COPYDATA` and the first closes (`claim` in
  `win32/mod.rs`; a copy that's ending answers 0, and the new one waits
  for its lock to go, then opens).
  `guides.rs` checks names (as `library::resolve`) and renders Markdown
  (pulldown-cmark; raw HTML escaped, links rebased, heading ids) and
  text into reading pages shown in a sandboxed `srcdoc` frame without
  scripts; HTML and PDF load from the virtual host `guides.wallflex`.
  `messages.rs` is the page protocol and `judge`, which decides every
  navigation (guides through the app, web links to the browser).
  `convert.rs`: the list's "-> MD" button (HTML and `.tex` guides, shown
  as text) runs `pandoc --sandbox -f html|latex -t gfm-raw_html` (found
  on absolute `PATH` entries, then `%LOCALAPPDATA%\Pandoc` and
  `%ProgramFiles%\Pandoc`, since a process's `PATH` is fixed when it
  starts and Explorer's predates a new install; 20 s limit). It runs on
  its own thread (one at a time), which queues the answer and posts
  `WM_CONVERTED`; the UI thread then hands it to the page, since
  WebView2 is single-threaded)
  into a sibling `.md` that is never overwritten. Pandoc isn't shipped
  (about 150 MB) and can't read PDFs.
  `web.rs`: reader mode for web pages. Typing an address in the list's
  box sends `web`; a thread runs `%SystemRoot%\System32\curl.exe`
  (http/https only, 20 s, 8 MB, 5 redirects; credentials, localhost and
  private addresses refused, also for the final address) and the answer
  rides the same `ANSWERS`/`WM_CONVERTED` path as conversions. The page
  (`shell.html`, `readable`) parses the HTML in an inert `DOMParser`
  document, picks the article (MediaWiki, `article`, `main`, else the
  densest paragraphs), and rebuilds it from a tag/attribute whitelist
  into `guides::web_template` (no scripts; images may come from any
  https address). Links become `https://read.wallflex/?u=<address>`,
  which `judge` turns into `Navigation::Read`; `?back` goes back
  through the page's own stack.
  `?save` makes the page turn its cleaned DOM into Markdown (`toMarkdown`)
  and send `save`; `web::save_guide` writes `Title.md` (or `Title (2).md`)
  with `create_new`, never overwriting. The Contents spoke pins or
  unpins (`setTocPinned`; `contents` in `reader.json`,
  `Request::Contents`) the list of the page's h1-h4 (any reader-drawn
  `srcdoc` frame): `#rail`, a column that pushes the frame right (hidden
  under 520 px; `#rail-grip` resizes it, `rail` in `reader.json`); `markCurrent` follows the frame's scroll; `showTip`
  grows a cut-off title in place (a same-size copy of the row, stretched
  to one full line).
  `fillRail` builds it with fold arrows (`folded` keys, `applyFolds`).
  Hovering the spoke opens `#sun` (`renderSun`): the headings as a tree
  (`headingTree`), each level an arc of pills. Pills are wide, so rows
  are spaced by height (`fitRows`; an ellipse around the dot for the
  first ring, `firstRing`; a gentle bulge off the opening pill's tip for
  later ones, `nextRing`), never by angle. Too many for the window end
  in a "+N more" pill that pins the list. The open tier and its
  parent's tier show in full; tiers above keep only the section leading
  on. Every tier has one width from the page's depth (`sunLevels`), so
  nothing shifts under the pointer when a deeper tier opens.
  `claude.rs` + the page's Claude entry: a second WebView2 controller
  (`Site` in `win32/webview.rs`, made on first use, closed on leaving)
  laid over `#claude-slot`, inside its own `STATIC` child window raised
  to `HWND_TOP` (two controllers side by side in one parent don't keep
  their order: the page's covered Claude's, which loaded but showed
  blank). It's made asynchronously (`begin_site`, `WM_SITE_READY`):
  waiting for it inside a page request blocked every other event.
  The page's `claudeStyle` turns the reading style into CSS for Claude's
  design-system variables (`--cds-surface-*`, `--cds-text-primary`,
  `--font-claude-response`, `--cds-font-size-prose`, ...; set on
  `html, html *` with `!important`, since Claude sets them on many
  elements and some inline) and a light/dark mode; `claude::style_script`
  inserts it as a `<style>`'s text and holds `<html data-mode>` with a
  MutationObserver on every element that has one (Claude's sidebar and
  other parts carry their own, from the account's setting); `Site`
  reruns it on each `DOMContentLoaded`. Secondary/muted text is the
  theme's ink faded toward the page; code blocks are resized and, on
  light themes, darkened by a filter (their token colours follow the
  account's mode). These
  names come from claude.ai's live CSS (Nov 2026) and may change.
  Claude's interface text (`--cds-font-size-body`, `-caption`,
  `--cmp-font-size` for the reply box, ...) is fixed in rem, so
  `CLAUDE_TEXT_PX` scales each from the reading size in Claude's own
  proportion to its 16px messages, and its root size (rem: padding,
  gaps, control heights) is the reading size. Its sidebar sizes rows in
  px (`--df-row-font`, `--df-row-h`, ...), scaled the same way
  (`CLAUDE_SIDEBAR_PX`). Icons are sized by `width`/`height`
  attributes in px, so the usual square sizes are restated in rem
  (`CLAUDE_ICON_PX`). `style_script` also holds `data-density` at
  Claude's own `compact`. Claude marks a few parts with the opposite of
  the account's mode (the incognito frame, drawn in the text colour,
  and its buttons); `style_script` keeps that relation (it remembers
  the value Claude wrote, `wallflexWas`), and the style gives
  `[data-mode=<opposite>]` the page and ink swapped. Its interface font (`--font-ui`, `--font-sans`, `--font-anthropic-sans`)
  is the reading font too. The page reports the slot's
  rectangle and `holes` (`syncClaude`, `claudeHoles`): rounded
  rectangles where its fan's buttons, caption, list, Aa panel, rings
  and tip are; `cut_holes` cuts them out of the host window with a
  window region, so those show and take clicks over Claude. A hole only
  shows the page's own background, so the fan's fading backdrop is
  drawn in Claude as an `html::after` rule appended to the style
  (`claudeShade`, the disc's computed gradient; both views share the
  zoom, so page pixels carry over). Size the region
  to the window: GDI refuses an `i32::MAX` one (that silently cut
  nothing). To inspect claude.ai live, start the reader with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<n>
  --remote-debugging-address=127.0.0.1` and use the DevTools protocol;
  restart it without afterwards (the port reaches the signed-in
  session). Requests name a fixed `Section` address only (`last`
  opens the saved `claude` address if it's still a Claude host); links
  outside Claude's hosts open in the browser. The rail lists the
  sidebar sections instead of headings, shown while Contents is pinned
  (the only way to unpin is the Contents spoke; there's no Unpin
  button). Unpinned, the view is wide enough for Claude's own sidebar.
  `place.rs`: floating in the work area's corner nearest the click,
  or pinned as an app bar (`SHAppBarMessage`) on the nearer side;
  sizes scale by the larger of DPI and monitor height / 1080, and the
  page is zoomed to match. Resizing: the browser is inset by a thin
  strip (painted the style's background) on the sides that resize, all
  of them floating, the inner one pinned; `WM_NCHITTEST` answers there
  (`place::grab`), and `WM_EXITSIZEMOVE` saves the size in 1080p units
  (`panel`, `pane`) and places the window again. Dragging the menu dot
  (floating only) sends `move` with the press point; the app posts
  `WM_NCLBUTTONDOWN`/`HTCAPTION` from there, so the dot stays under the
  pointer, and saves the top-left as `spot` (used while the book icon
  is on the same monitor; `place::at_spot` keeps it in the work area).
  Closing ends the process (`Reader::quit`: hide, save, then
  `WM_FINISH` destroys the window); WebView2 isn't kept warm, a reopen
  costs about a second. It closes on focus loss too (unless pinned),
  checking `GetForegroundWindow` when the posted note arrives, since
  showing it bounces the focus; then it lingers 800 ms
  (`CLOSE_GRACE_MS`), since a click on the book icon takes the focus
  before its second copy arrives, and that copy's point is swallowed.
  `reader.json` next to the config keeps pinned, last guide, zoom,
  where it closed (`scroll` in 10000ths, from the page's `place`
  request a moment after scrolling stops; `web`; `claude`, read with
  `Site::source` on closing), restored from the first `list`'s
  `resume`, and the reading style (`style.rs`: theme, font, size, spacing, checked
  against known names; the "Aa" panel in `shell.html` owns how each
  looks, as CSS variables and `data-theme` on the reading page's
  `<html>`, set before it loads and live after). HTML and PDF guides
  aren't restyled. WebView2 data is in
  `%LOCALAPPDATA%\Wallflex\WebView2`. Debug builds use their own
  window class and lock (`WallflexReaderDev`), so testing never
  toggles the installed reader.
- `src/bin/wallflex-player/`: the optional video player, a fourth
  binary, for the `youtube` widget (the TV; `src/widgets/youtube.rs`: the still
  picture, play mark and button row; `Dashboard::youtube` holds its
  state). `src/win32/player.rs` starts it on a click and sends one
  command per line on its stdin (`src/player.rs`, which both programs
  include, the player by `#[path]`). Closing that pipe ends it, so it
  can't outlive Wallflex; its stdout goes to the log, and its end posts
  `WM_PLAYER` with its process id. It also writes `Report`s there
  (`src/player.rs`; `WM_PLAYER_REPORT`): `link <address>` for a link that
  wants a new window (`Source::follow` decides: on the TV, or in the
  browser), `at <address>` whenever a website moves, and `search` when
  YouTube's search box is clicked. Searching: nothing can be typed behind
  the icons, so `win32/search.rs` is a small topmost window over the TV;
  the results are YouTube's own page (`source::search_url`, laid out
  760 page pixels wide). `Place::of` tells its videos from its shelves
  (results, front page): on a shelf `media.js` leaves previews alone; a
  video picked there becomes the TV's source (`YoutubeUi::arrive`) while
  the page keeps playing it, and `back` returns to the shelf. The box
  closes when it loses the focus, so tests of it fail while someone is
  clicking elsewhere. It puts a layered child window with
  a WebView2 control in the desktop host, just below the icons, over
  only the video (the button row is Wallflex's, so nothing covers
  YouTube's player); `check` in `app.rs` expects it in front of the
  widgets, and `restore_order` sends `raise`. The icons cover it, so the
  mouse hook's clicks and moves are passed on as DevTools
  `Input.dispatchMouseEvent` calls: posted window messages click, but
  Chromium drops the hover when Windows says the pointer is over
  another window. Drags aren't passed on. The control must be made
  hidden and shown after the window is placed, or it never draws. The
  page is served from memory at `https://player.wallflex/`, since
  YouTube refuses embeds without a `Referer`. `src/source.rs` reads
  links into a `Source`: `YouTube` (`src/youtube.rs`), Twitch and Kick
  use their embedded players (ids and names are checked, and only they
  reach an address); any other `https` address (`player::is_address`) is
  opened as a page of its own, zoomed out to 1280 page pixels (mouse
  events must be divided by that zoom). `media.js` runs in every page
  and frame: it holds the
  volume (sites set their own again with later videos and adverts; only a
  click on a site's own volume control counts, and the dial follows it,
  `Report::Volume`), starts
  a page's main video if the site doesn't, and has the player make it
  full screen (that needs a "click", which only
  `Runtime.evaluate` with `userGesture` gives). `Lineup` is the config's
  `[youtube] link` and `[[channel]]`s; `youtube.json` keeps what the TV
  was set to and the volume, and a changed `[youtube] link` beats it.
  The dials are `Action::YoutubeTurn`, by click or by wheel (the mouse
  hook adds up notches over widgets, `WM_DESKTOP_WHEEL`), or by dragging
  (`src/widgets/youtube/tuning.rs`): the hook keeps a press on a dial from
  Windows, or the desktop would start selecting icons, and the moves come
  as `WM_DESKTOP_HOVER` (`mouse::dragged_from`), then `WM_DIAL_RELEASE`.
  The volume follows in steps; a channel only changes on letting go, as
  each is a page to load. Pointers glide and a new channel's logo
  (`src/logo.rs`, polygons shared with the player) shows on
  `TUNING_TIMER` frames, which repaint only the dials and, for the logo,
  the still screen. While something plays, `card` goes to the player
  just before `play`: `media.js` covers the old page with it, and the new
  page asks for it (`WaitingCard`) and fades it out. It's SVG elements in
  a popover: sites' CSP can refuse pictures, and only the top layer is
  above full screen. `Source::is_youtube` (the front page) as a channel
  also stands for every video that isn't a channel of its own. `--window
  <URL>` (`win32/window.rs`; `wallflex --open-site <LINK>`, used by the
  settings app) is an ordinary window sharing the same profile, for
  signing in, since nothing can be typed behind the icons; both must
  start WebView2 with the same options. WebView2 data is in
  `%LOCALAPPDATA%\Wallflex\WebView2Player`.
  About 320 MB private and 1.2-1.4% CPU while playing (30 Dec 2026).
- `src/tv.rs`: the TV round the `YouTube` video (`[youtube] tv`,
  "vintage" by default, or "hologram"; "none" for off). A TV is data: a PNG,
  see-through where the screen is, plus a TOML (`screen`, `controls`,
  `corner`, `bulge`, `channel_dial`, `volume_dial`, `power`, `bars`,
  `folds_into`, in PNG pixels; `backing`, `pointer`, `bars_color`, `bars_lamps`
  (bars as stacks of lamps, the vintage meter), `buttons` (`icons.rs`
  draws the icons: ivory, glow or plain); the
  widget draws the dials' pointers, the power sign and the bars). Built-in ones are in `assets/tvs/`
  and listed in `BUILT_IN`; the user's are in `TVs\` next to the config
  (`--base` tells `--check`, `--info` and `--preview` where that is when
  the config is a settings-app draft). To add one: draw
  `assets/tvs/<name>.svg` (our own artwork only), run
  `tools\render-tv.ps1 <name>` (headless Edge), write the TOML, add it
  to `BUILT_IN`. `load_tv` (`win32/images.rs`) decodes the PNG at the
  size it's shown, so `Canvas::image_area` can copy its pixels. The
  player gets the screen's `Shape` with each `place`: `outline.rs` works
  out the curve, `SetWindowRgn` cuts the window a pixel outside it, and
  a CSS `clip-path` smooths the video's edge against black. Readings
  don't repaint this widget (`invalidate_data`), and hovering repaints
  only its buttons. Only straight-on screens work.
  `src/widgets/tvs.rs` (`Dashboard::tvs`) holds one `YoutubeUi` per TV,
  each with its own channel, volume and power. `config::Numbered` numbers
  the TVs and players when the surfaces are made (`Widget::Youtube(width,
  n)`, `Widget::Visualizer(n)`), so go by `Surface::widgets()` for them:
  in `settings.layouts` every TV is number 0. A TV is kept by its place
  ("DISPLAY5", "DISPLAY5 2") in `youtube.json` (`source::Tunings`) and
  while its monitor is away. `State::players` has at most one player per
  TV; `sync_players` in `app.rs` brings them in line with what the TVs
  are set to, and is called after anything that could change that.
  Power (`src/widgets/youtube/power.rs`; `switch_power` in `app.rs`): off
  drops the TV's player, and the animation (0.7 s, its own timer; none in
  Light) starts at `WM_PLAYER`, since the player's window covers the
  screen until then. On resumes what was playing (`play_waiting`). A TV
  with `folds_into` (the hologram) squashes the PNG's rows above it into
  it; others collapse like a picture tube. Bars use the visualizer's
  levels: `Dashboard::visualizer_areas` says what moves with the sound,
  and the capture runs only while that's something (`set_audio`).
  The middle of each dial (`CAP`) is a button, pushed after the halves so
  it's on top: `YoutubeMute` (`YoutubeUi::unmuted` keeps the volume while
  `volume` is 0) and `YoutubeGuide`, the channel guide.
  `src/widgets/youtube/guide.rs` lays it out and draws it (paper from
  `assets/guide/paper.svg`, rendered with `render-tv.ps1 paper guide`;
  `skin.svg` beside it says which pixels `[youtube] hand` recolours; or
  a `pane` for TVs with `glow` buttons), in units of which the video is
  960 wide; `win32/guide.rs` is its window, topmost and per-pixel alpha
  like `search.rs`'s box, so the player is never touched. A picked
  channel comes back as `WM_GUIDE` and does what turning the dial does.
  YouTube TV (`tv.youtube.com`) is a channel whose pages, but `/watch/`,
  are for choosing: `Place::Streams`/`Stream`, `isStreams` in `media.js`,
  which mutes and pauses what the site starts there. The channel stays
  the source; only mirrors go to the stream's own address.
  Mirroring is a channel, `Source::Mirror` (offered with more than one
  TV; the button tunes the others to it). `Tvs::leader` picks what it
  shows, `Tvs::acts_on` where its clicks and buttons go. The leader's
  `media.js` sends a `Beat` (position, speed, playing) each second and on
  changes, and the others (`Role::Follow`), muted by WebView2 itself,
  `follow` it (small gaps by speed, big ones by a jump). Clicks go to the
  leader at the same place (`player_at`), except during adverts. Turning
  the leader off hands over to a mirror (`Tvs::hand_over`).
  The webcam is `Source::Camera`, shown by the player's own page
  (`camera.html`, at `player::CAMERA`). `src/widgets/camera.rs` is its
  switch: off at every start and never saved. The player grants the
  camera to that page alone, only while it's open (`answer` in
  `webview.rs`), no link can open it (`Source::parse`), and the page
  stops the camera while it's covered. Keep all of that. Test with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--use-fake-device-for-media-stream`,
  never the user's real webcam.
- `src/skin.rs`: what every look shares (a PNG plus a TOML, built in or
  from a folder next to the config): `Kind`, `Choice`, loading, listing
  and checking places. A monitor with `power` can be turned off
  (`src/widgets/screens.rs`, per panel: `Widget::Panel(n)`, numbered as
  the TVs are; `panels.json`; same frames as the TVs' power). An off
  panel's readings repaint nothing (`Dashboard::shows_data`).
  `src/tv.rs` is the TVs; `src/deck.rs` the
  visualizer's players (each widget's `style`, `[visualizer] style` for
  those without; `Widget::Visualizer(n)` is `Settings::players[n - 1]`
  in the settings, but one of its own per widget once numbered, paired
  with the TV on its monitor (`Dashboard::tv_for`); 0 plain; `assets/players/`,
  `Players\`); `src/crt.rs` the panel's monitors (`[panel] style`,
  `assets/monitors/`, `Monitors\`). Draw one with `tools\render-tv.ps1
  <name> <tvs|players|monitors>`; the settings app lists them from
  `--info` (`LOOKS` in `ui.html`). `src/widgets/turning.rs` moves a
  player's record label, reels, arm and lamps, only while sound plays
  (then the arm swings back and the frames stop). The arm moves in from
  `arm_angles` to `arm_end` as the TV's track plays: `media.js` reports
  it (`Report::Track`, thousandths; none for live streams, and held
  during YouTube's adverts), `YoutubeUi::track` keeps it, and while it
  says playing, silence doesn't lift the arm;
  Buttons (`play`, `stop`, `play_stop`; `Action::PlayerButton`) work the
  TV: `YoutubeUi::press` decides what one does now, `press_button` in
  `app.rs` does it (`Command::Resume` plays on a paused video), and
  `Canvas::pressed_key` draws it going in, on `TUNING_TIMER` frames.
  `visualizer::Running` (from `YoutubeUi::running`) holds play in while
  the TV plays, stop while it doesn't, or the key it winds with; none
  while ejected.
  Rewind and fast forward do what `[visualizer] wind` says
  (`deck::Wind`; `stop` likewise, `deck::Stop`). `media.js`
  does the player's `CONTROLS`; "fast" back is repeated seeks, as
  browsers don't play backwards. Ejecting (`src/widgets/loading.rs`)
  slides the `tape` or lifts the `disc` out; once out, `moving_areas` is
  empty, so the capture can stop (`set_audio`). Scratching
  (`Action::Record`, `Hold::Record`): the hook keeps the press, as for a
  dial; the TV is paused (`Grab`) and seeks by how far it was turned
  (`LetGo`), and `win32/scratch.rs` plays the captured last two seconds
  through `src/scratch.rs`'s `Needle` meanwhile. The capture keeps that
  much only when a look has a `disc`.
  `src/widgets/meter.rs` draws the bars and lamp stacks for players and
  TVs. A monitor's `grows` rows are repeated to fit the panel's height
  (`Canvas::image_grown`), and its picture is decoded once per width
  shown, so glide frames only copy pixels.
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
- `src/widgets/discord.rs` (+ `discord/server.rs`, `discord/friends.rs`):
  the Discord widget redrawn from the wallpaper's `discord.js`: tabs,
  VOICE (same name-row rules), SERVER, FRIENDS, INBOX, summary line,
  offline icon. It records hit areas while drawing. The VOICE page has
  a names / avatars-only toggle (icon at the end of the channel line).
  The widget is drawn `BLEED` units in from each side so rings and
  badges at its edges aren't cut off.
- `src/widgets/book.rs`: what the guides and settings widgets share (the
  leather book, the icon's hover). `src/widgets/settings.rs` opens the
  settings app, or raises its window (`focus_settings`).
  `src/widgets/projector.rs` is their futuristic look (`Look::Hologram`):
  the same icon functions, drawn as light above a small projector.
- `src/widgets/pane.rs`: the futuristic look of the widgets without art
  (CPU, network, GPUs, info, Discord): `Widget::Pane(Content)` is one of
  them on a pane of glass, all vector. `Widget::bare()` is the widget
  itself; compare with that where a pane doesn't matter (hovering,
  repainting Discord). Sizes, areas and drawing are shifted by `PAD` in
  `Dashboard`, so nothing else knows about it. `PANE_ROOM` in `ui.html`
  is twice `PAD`.
- `src/widgets/clock.rs`: the clocks (`Look`; drawn in `clock/`, all
  vector). Each sensor tick sets the time
  (`win32/clock.rs`) and repaints only the clocks, when the second
  changes.
- `src/image.rs`: decoded pictures (premultiplied BGRA).
- `src/audio.rs`: sound to bars: sample formats to mono, the latest
  4096 samples, and an iterative FFT into 32 log-spaced bands (20 Hz
  to 20 kHz, with a 3 dB/octave tilt; 4096 so the bass bands get
  ~12 Hz bins). Bars are shaded green (quiet, bottom) through yellow
  and orange to red (loud, top), with frequency labels underneath. `src/widgets/visualizer.rs`
  draws them like the wallpaper's (0.7vh bars, 1.104vh apart, 7vh
  tall), rising fast and falling 5% a frame.
- `src/win32/`: the Win32 layer.
  - `desktop.rs`: finds where to draw. Explorer's split desktop has two
    shapes: **Raised** (Windows 11 24H2+: surfaces are layered children
    of `Progman`, directly below `SHELLDLL_DefView`) and **Classic**
    (surfaces inside the wallpaper `WorkerW`). Undocumented; message
    `0x052C` with wParam `0xD` asks Explorer to split.
  - `app.rs`: hidden controller window and message loop. A sensor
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
    (scrolling in a clipped box when long) and artist underneath.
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
- `wallflex.manifest`: per-monitor DPI v2 and Windows 8+ support (needed
  for layered child windows); embedded by `build.rs`.
- `wallflex.ico`: the app icon (exe, tray, installer), drawn by
  `src/icon.rs` (test-only) at 16 to 128 px. A test fails if it no
  longer matches the drawing; `WALLFLEX_WRITE_ICON=1 cargo test icon`
  rewrites it. `build.rs` packs it into a `.res` file (resource id 1)
  for the linker, so no resource compiler is needed.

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
- `docs/screenshot.png` (in the README) is composed from `--preview 1440`
  renders of `panel`, `discord` and `visualizer` (sample people and
  song, so no real Discord data): panel and Discord on top, visualizer
  centred below, black, 48 px margins. Never use a capture of the
  user's desktop; it shows their friends, servers and media.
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

## Findings so far

Milestone 1 (23 Oct 2026, release build, both monitors):

| Render mode | Working set | Private | CPU | Threads |
| --- | --- | --- | --- | --- |
| GDI | 6.9 MB | 1.1 MB | 0% | 1 |
| Direct2D, CPU | 115.5 MB | 106 MB | 0% | 15 |
| Direct2D, GPU | 34.7 MB | 107 MB | 0% | 34 |

Direct2D keeps a buffer the size of each monitor, so it must not be used
for full-monitor windows. Paint backgrounds with GDI; draw widgets in
windows (or buffers) sized to the widget. The Direct2D modes were removed
in milestone 2.

Milestone 2 (23 Oct 2026, release build, 60 s, sensors every second):
13.5 MB working set, 6.4 MB private, 0.07% of the CPU (0.86% of one
core), 3 threads, no GPU driver. The PDH libraries account for most of
the growth from milestone 1. Readings match the old PerformanceMonitor
service (GPU, SSD, RAM, network exactly; CPU within a few points, since
the two can't sample the same instant).

Milestone 3 (23 Oct 2026, release build, 60 s, widgets on both
monitors): 15.8 MB working set (just over the 15 MB target), 8.5 MB
private, 0.07% CPU (0.81% of one core), 3 threads, no GPU driver. The
widget buffers are ~3 MB (2 MB at 4K); most of the rest is the PDH
libraries. The first version cost 0.25% CPU until polylines only
visited pixels near each segment and arcs only their band.

Milestone 4 (23 Oct 2026, release build, 60 s, default config): 16.0 MB
working set, 8.8 MB private, 0.08% CPU, exe 417 KB (was 240 KB; serde +
toml). Anchors, live reload and error reporting were tested on the
upper monitor with a test config; plugging monitors in and out hasn't
been tested on real hardware yet (it goes through the same
WM_DISPLAYCHANGE rebuild).

Milestone 5 (23 Oct 2026, release build, 60 s, Discord + bot in 9
servers following 34 friends): 17.6 MB working set, 8.9 MB private,
0.1% CPU, exe 760 KB. Tested live: sign-in with a stored token, tabs and
clicks, the server list and a server's channels, FRIENDS with real
presences and avatars. Not yet tested live: being in a call (speaking
rings, camera badges) and opening a notification, since that needs a
call or a message to arrive.

Milestone 6 (23 Oct 2026, release build): the tray icon adds about
1.2 MB working set and 0.4-0.8 MB private (shell32's notification-area
DLLs). Default config: 18.7 MB working set, 9.6 MB private, 0.07% CPU.
With Discord + bot while in a call: 28.1 MB working set, 12.8 MB
private, 0.12% CPU; the milestone 5 build measured 27 MB / 12 MB under
the same conditions, so the call, not the tray, is most of that (to
look into). Exe 768 KB, release zip 397 KB. Tested live: tray menu,
Start with Windows on and off (Run value written and removed), Quit.

After milestone 6 (23 Oct 2026, release build, 60 s, panel on both
monitors, no Discord): repainting everything 30 times a second cost
0.79% CPU (60: 1.7%) against 0.17% at once a second, with no RAM
change. With the 0.3 s glide (about 9 frames per reading) and
update-region repaints: 0.28% CPU, 18.7 MB working set. The RAM bar
has a section per stick, counted from SMBIOS type 17 entries.

CPU and network twice a second (23 Oct 2026, same setup): 0.31% CPU
against 0.20% for everything once a second, measured back to back.
Reading everything twice a second cost 0.82%.

Visualizer (24 Oct 2026, release build, 45 s runs, PC locked so the
numbers are noisy): panel only 0.43-0.49% CPU; panel + visualizer in
silence 0.40% (no frames, audio thread asleep); panel + a test build
feeding fake music every frame 0.34-0.58%, so the bars cost about 0.1%
or less. Memory +3.5 MB working set, +1 MB private (Windows audio DLLs,
3 more threads). Not yet watched live with real music.

Where animation time goes (24 Oct 2026, release build, 4K at size
0.9, panel + visualizer + Discord, music playing): 130-250 ms of
main-thread time a second, almost all of it `WM_PAINT`. A shared
timer for the glide and visualizer was tried and dropped: it halved
the paints (~125 to ~68 a second) but not the time, measured back to
back, since the cost is pixels drawn, not paints. Per part of a glide
frame (`cargo test --release bench_glide -- --ignored --nocapture`):
CPU columns 315 us, network graph 113, each GPU's rings ~200, RAM
bar 72; an empty-clip draw is 2 us, so it's pixel work, ~7 ns a
pixel. Skipping panel blocks outside the clip (`Pen::reaches`) gave
9%, and writing opaque fully-covered pixels straight in
(`Canvas::fill_rect`) took the CPU columns to 236 us: 965 to 820 us a
frame overall. Then rectangles were snapped to whole pixels
(`snap_area`; line weights rounded to whole pixels) so they have no
partly covered pixels, and `fill_rect` reuses its last blend when the
pixel underneath and the strength repeat (translucent outlines over
the background): CPU columns 57 us, RAM bar 11, 572 us a frame. Edges
round independently, so at 1080 columns and gaps can differ by a
pixel. What's left: the rings' arcs (~200 us per GPU, smoothed by
nature, ~16 fps) and the network graph (~100 us, ~32 fps).

CPU spikes that weren't (24 Oct 2026): Task Manager and the governor
showed Wallflex jumping to 3-5% every few minutes, and the governor
kept stepping down to normal for 10-20 s. Per-thread times said the
main thread, but no message handler, sent or posted, was busy then.
`GetProcessTimes`/`GetThreadTimes` (and Task Manager) charge a whole
15.6 ms clock tick to the thread running when it lands, and the frame
timers wake Wallflex right on the ticks. Side by side with
`QueryThreadCycleTime`: busy seconds read 270-390 ms sampled against
92-102 ms of cycles. `CpuMeter` now divides `QueryProcessCycleTime` by
the timestamp counter (`_rdtsc`; Windows counts thread cycles in its
units). To measure Wallflex from outside, use cycle counts (Process
Explorer) rather than Task Manager's CPU column.

Transparent and picture backgrounds (24 Oct 2026, release build, 45 s,
panel + visualizer on the 4K monitor, music playing): colour 32.2 MB
working set, 12.3 MB private, 0.60% CPU; transparent 37 MB, 12.1 MB
private, 0.38% CPU (noisy; no worse). A picture adds almost nothing
once painted (peak private while decoding stayed under 13 MB).

Smoother smooth mode (24 Oct 2026): CPU and network four times a
second, CPU glides lasting until the next reading, ring/RAM glides a
full second, and the network graph sliding between readings with its
scale easing. First try cost 3.4-3.9% CPU once the graph filled (the
governor kept stepping down): `Canvas::polyline` visits the line's
whole bounding box, so the graph now uses `graph_line` (per column);
and each group repaints at its own rate (`Pace`: columns ~64 fps,
graph ~32, rings/RAM ~16) and only while it moves. Result: 1.02% CPU
over 75 s with a full graph, no step-downs. Profile repaints by timing
`render` per part when this needs revisiting.

Lighter (30 Dec 2026, release build): the user's neon setup (two
monitors, visualizer player, hologram TV) used 23% of one core. The cost
was blending pixels in `canvas.rs`, not the number of paints: `f64`
rounding, `hypot`, bilinear sampling in floats, and `opt-level = "s"`.
With integer sampling, solid spans filled directly, text kept between
frames and `opt-level = 3`, a sound frame went from 4.2 to 1.4 ms, and
from 64 to 32 a second. Measure with `WALLFLEX_BENCH=<config.toml> cargo
test --release --bin wallflex bench_setup -- --ignored --nocapture`. The
player, hidden: GPU 1.5% to 0, private memory 547 to 436 MB, CPU 14.6%
to 10.9% of a core, still playing.
