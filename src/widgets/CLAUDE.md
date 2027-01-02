# The widgets and their looks

- CPU columns follow the real core layout (`GetLogicalProcessorInformationEx`,
  read once), and per-thread loads are kept by processor number, so a
  PDH reading that skips an instance can't shift or regroup the
  columns (it used to show 5 cores or 11 single threads).
- `src/widgets.rs`: the widgets, redrawn from the user's wallpaper
  designs (`cpu-cores.js`, `net-graph.js`, `gpu-rings.js` + CSS in
  `PerformanceMonitor\wallpaper`). Sizes are design units: 1 unit = 0.1%
  of the monitor height (the wallpaper's 0.1vh), also the line weight.
  `Dashboard` holds the latest reading and the network history
  (`[network] seconds`, 30 by default; drawn as rounded, filled
  curves), draws shapes to a `Canvas` and returns text as `Label`s.
- `src/widgets/motion.rs`: the glide. After each reading the CPU
  columns, GPU rings and RAM bar ease to the new values over 0.3 s
  (text changes at once); `Dashboard::moving_areas` says which parts
  move. Previews call `settle()`.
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
- `src/widgets/gel.rs`: the looks of the 2000s, `Gel::Jelly` (each widget
  its own `Tint`; signed with a pear) and `Gel::Brat` (lime; signed
  "brat"): plastic, shine, panes and icon buttons, all vector. A widget
  that draws itself carries the `Gel` in its look; `Prop`s and PNG looks
  have pictures. Our own shapes only: no real maker's logo or device.
  `Buttons::glass` says what a TV's channel guide is drawn on.
- `src/widgets/own.rs`: the styles people make (`Gel::Own`), read from
  `Styles\<name>\style.toml` next to the config; the format is in
  `docs/STYLES.md`. One is the `Boards` of the look it starts from with
  other colours, so `rustic.rs` draws it. Each is leaked, so a look stays
  `Copy`, and the same one is given until its files change. `load` must run
  before the config is parsed. Pictures come from the style's folder, else
  `[looks]`, else the look it starts from, recoloured by `src/dye.rs` as
  they're decoded (`skin::Dress`): each pixel moves as the nearest of the
  look's colours do. A colour of the pictures that isn't in `Own::dye`
  stays as it is.
- `src/widgets/colors.rs`: the colours people choose for what a look is made
  of (`Colors`: `plastic`, `wood`, `liquid`, `light`). `materials` says what
  each look has, and the settings app asks it through `--info`. Vector
  panes and buttons take the tint as it is, so they cost nothing more;
  pictures are dyed once, as they're decoded (`*_dye`); only clocks, disc
  books and a lamp's light are dyed while drawing (`Pen::dye`). A dye moves
  only the colours near its ramp's, so a new look needs its picture's own
  (`*_BOARD`), or parts keep the old colour. Check with `--widget all`,
  which also draws each coloured widget as `<name><Colors::name()>.bmp`.
- `src/widgets/pen.rs` is what widgets draw with (units to pixels), and
  `src/widgets/readings.rs` draws the CPU, network, GPUs and info.
- `src/widgets/deco.rs`: the Art Deco look, `Gel::Deco`. It isn't plastic,
  but goes through `Gel` so every widget offers it; `gel.rs` hands its
  pane and button over. Its sign is a rising sun. Its TV has dials, so it
  has no remote. The lamp's petals are drawn twice, in `deco-lamp.svg` and
  by `FAN` in `props/lamp.rs`: change both.
- `src/widgets/rustic.rs`: `Gel::Pirate`, `Gel::West` and `Gel::Beach`,
  which also go through `Gel` (`rustic::of`). They share their shapes and
  differ by their `Boards`: colours, and a `Trim` that says what frames,
  buttons and signs are made of. Their clocks are in `clock/rustic.rs`.
  The lamps' flames (`FLAMES`) and the pineapple's glow (`PINE`) in
  `props/lamp.rs` must stay where the pictures have the wicks and body.
- `src/widgets/youtube/remote.rs`: the remote of the TVs with a `remote`
  place in their TOML, which then have no buttons in their row. There
  `draw_lying` draws it from the side, unless it's in the hand
  (`set_remote_out`). Held, it's a
  PNG with the hand (`assets/guide/remote-*.svg`; `remote-skin.svg` is
  the mask for both, so change the hand in all three); `keys()` must
  match where the PNG has the buttons. `win32/guide.rs` shows it in the
  guide's window (`InHand`); a press comes back as `WM_REMOTE`, and
  `YoutubeUi::press_key` says which click on the TV that equals.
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
  A player with `buttons_spring` (the click wheel and the touch pad) shows
  a button in only while the mouse is down on it: the hook posts
  `WM_KEY_PRESS`/`WM_KEY_LIFT` for `Painter::spring_rects`; what it does
  still waits for the click.
  Buttons (`play`, `stop`, `play_stop`; `Action::PlayerButton`) work the
  TV: `YoutubeUi::press` decides what one does now, `press_button` in
  `app.rs` does it (`Command::Resume` plays on a paused video), and
  `Canvas::pressed_key` draws it going in, on `TUNING_TIMER` frames.
  `visualizer::Running` (from `YoutubeUi::running`) holds play in while
  the TV plays, stop while it doesn't, or the key it winds with; none
  while ejected.
  What a player works, its TV or the music app, is `Works::target`
  (`src/media.rs`), asked by `Dashboard::target_for`; its `running` and
  `track_for` go by it, so the buttons and arm follow either.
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
- `src/widgets/discord.rs` (+ `discord/server.rs`, `discord/friends.rs`):
  the Discord widget redrawn from the wallpaper's `discord.js`: tabs,
  VOICE (same name-row rules), SERVER, FRIENDS, INBOX, summary line,
  offline icon. It records hit areas while drawing. The VOICE page has
  a names / avatars-only toggle (icon at the end of the channel line).
  The widget is drawn `BLEED` units in from each side so rings and
  badges at its edges aren't cut off.
- `src/widgets/book.rs`: what the guides and settings widgets share (the
  leather book, the icon's hover). `src/widgets/settings.rs` opens the
  settings in the guides reader's window (`start_reader` in `app.rs`), or
  the settings app itself if there's no reader (`focus_settings` raises
  that).
  `src/widgets/projector.rs` is their futuristic look (`Look::Hologram`):
  the same icon functions, drawn as light above a small projector.
- `src/widgets/pane.rs`: the panes (`Glass`) for the widgets without art
  (CPU, network, GPUs, info, Discord): `Widget::Pane(Content, Glass)` is one
  of them on a pane of glass or plastic, all vector. `Widget::bare()` is the widget
  itself; compare with that where a pane doesn't matter (hovering,
  repainting Discord). Sizes, areas and drawing are shifted by `PAD` in
  `Dashboard`, so nothing else knows about it. `PANE_ROOM` in `ui.html`
  is twice `PAD`.
- `src/widgets/clock.rs`: the clocks (`Look`; drawn in `clock/`, all
  vector). Each sensor tick sets the time
  (`win32/clock.rs`) and repaints only the clocks, when the second
  changes.
- `src/widgets/props.rs` (+ `props/`): things for the wallpaper's desk and
  shelf, `Widget::Prop(Prop, n)`, numbered by `Numbered` as the TVs are.
  `Prop::ALL` is the one list of them, with the config's `kind` and
  `style`; `Props` keeps each one's state by place ("DISPLAY1 lamp 2")
  in `props.json`. Lamps switch (a PNG drawn unlit, from
  `assets/props/`, with the light drawn over it by `Canvas::glow`), a mug
  is sipped from and filled again, the phone rattles, and books or
  crystals (vector) open a note each: text files in `Notes\`
  (`src/notes.rs`), edited in `win32/note.rs`'s window, which saves on
  closing and stays open if it can't. They move on `TUNING_TIMER` frames;
  only books repaint under the pointer. A lit lava lamp flows
  (`Props::flow`, `blobs` in `props/lamp.rs`) on `FLOW_TIMER`, 16 frames a
  second, which `check_flow` runs only while one can be seen, and which
  repaints only the bottle (`flowing_area`). At 0 seconds the blobs are
  where `BLOBS` has them, so previews don't change. To add a look: the drawing and an
  entry in `Prop::ALL` (its label too); a new kind also needs
  `KINDS`/`LOOKS`/`GUESS` in `ui.html`.
- `src/widgets/weather.rs` (+ `weather/`): the weather as a newspaper, on
  a pane, as a TV channel (`Source::Weather`: drawn here, no player) and
  as the panel monitors' other page (`page` in a monitor's TOML,
  `Screens::turn_page`). `src/weather.rs` has the types and parses
  Open-Meteo's answer; `win32/weather.rs` fetches it every 30 minutes,
  only while `Dashboard::shows_weather` says some widget shows it.
  Coordinates are rounded to 2 decimals and never logged. Its credit to
  Open-Meteo must stay (their licence).
