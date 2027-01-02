# Changelog

All notable changes to Wallflex. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/): before 1.0, the minor
number (0.**x**.0) goes up for new features or changed settings and the
patch number (0.x.**y**) for fixes only.

## [Unreleased]

## [0.12.0] - 2027-01-02

### Added

- **Update in one click**: when a newer version is out, **Update to
  Wallflex X.Y.Z** in the tray menu, or **Update now** on the settings'
  General tab, downloads its setup, checks it against GitHub's checksum,
  installs it and starts Wallflex again. Your settings stay as they are.
  A copy from the zip still gets a link to the release's page.

## [0.11.0] - 2027-01-02

### Added

- Wallflex asks GitHub once a day whether there's a **newer version**. If
  there is, the tray menu has an item that opens its page; nothing is
  downloaded or installed by itself. Turn it off on the General tab, or
  with `check_for_updates = false`.
- The settings' General tab shows **which version you have**, with a
  button to check for a newer one right away.

## [0.10.0] - 2027-01-02

### Added

- The record and tape players work **music apps**: Spotify, Apple Music,
  SoundCloud in a browser, and anything else in Windows' media controls.
  Play, stop, rewind, fast forward and scratching go to whatever is
  playing, and the tonearm follows the song. `works` in `[visualizer]`, or
  the settings, keeps them to the TV or to apps.
- **Spotify, Apple Music and SoundCloud** as TV channels, with their logos
  and a button for each on the Channels tab. The volume dial and the record
  and tape players work what you pick on them.
- The settings show each widget's **impact**: about how much CPU it takes in
  its look and size, on its monitor. Point at it to read when it works, and
  what happens behind other windows, during full-screen games and videos,
  and with several monitors or graphics cards.
- **Colours of your own** for what the looks are made of: the see-through
  plastic of `jelly` and `brat`, the wood of the vintage, Art Deco, pirate,
  Wild West and beach ones (ten kinds, from whitewashed to ebony, or any
  stain), a lava lamp's wax, a mug's drink and a lamp's light. Pick them
  under a widget's look in the settings, or set `plastic`, `wood`, `liquid`
  and `light` in the config.
- **Three more backgrounds for every theme**, as small pictures on its card
  in the settings. Each theme has at least one with shelves or a desk to
  stand your widgets on.
- **Vintage** and **Futuristic** themes, the first two looks with their
  wallpapers. Clocks, players and lamps get different ones each, and an
  ultrawide monitor gets a wallpaper of its own shape.
- The lava lamp's lava rises and sinks while it's on. It keeps still
  during games and at the Light performance level.
- `buttons_spring` for a player of your own: its buttons are only in while
  the mouse holds them.

### Changed

- The settings open in the same window as the guides, in the corner of the
  screen and in the guides' theme (Auto, Light, Sepia, Dark or Black),
  which you can change from either. The two icons or books stay separate.
  Without the guides reader they open in a window of their own, as before.
- The settings are easier to find your way around. Five tabs instead of
  six: scenes and themes are small cards on the **Themes** tab, where a
  click uses one, and Discord is on the **General** tab. A widget's page
  starts with its size and two rows of looks; the exact position and what
  counts for every player or TV fold away.
- A scene is only replaced after you confirm it. Before switching away from
  a setup you haven't saved, the settings offer to keep it as a new scene
  first, not to overwrite the last one.
- The click-wheel player (`jelly`) and the lime one (`brat`) show a button
  pressed only while the mouse is down on it, not while the TV plays.

## [0.9.0] - 2026-12-31

### Added

- Two looks from the 2000s for every widget: `jelly`, see-through
  electronics in candy colours, and `brat`, lime with black and pink.
  Among them are a click-wheel player, a lava lamp, a plasma ball, a flip
  phone and stacks of disc cases.
- An Art Deco look for every widget, `deco`: black lacquer, stepped brass
  and emerald. Among them are a TV with a sunrise on its roof, a
  gramophone, a skyscraper clock, a lamp with a fan of glass, an ivory
  telephone and a glass of champagne.
- Three more looks for every widget: `pirate` (timber, rope and brass),
  `west`, the Wild West (barn wood, leather and tin stars), and `beach`
  (bamboo, straw and seashells). Among them are ship's wheel, sheriff's
  star and lifebuoy clocks, a TV under a straw roof, a lantern, an oil
  lamp and a pineapple that light up, a ship's bell that rings, and notes
  kept in bottles, leather ledgers or surfboards.
- **Themes** in the settings app's Scenes tab: one click puts one of these
  looks on every widget, with a wallpaper to match.
- **Styles of your own**: make a look for every widget from a name and a
  few colours, in the settings app's Scenes tab or as a small file, with
  pictures of your own if you like, and share it as a folder.
  [The guide](https://github.com/BonelessPig/Wallflex/blob/v0.9.0/docs/STYLES.md)
  shows how.
- A portable CD player for the visualizer (`style = "cd-player"`), whose
  disc you can take out and scratch.
- A digital clock with speakers and a pocket music player standing in it
  (`style = "dock"`).
- The two new TVs have a remote instead of dials and buttons. It lies at
  the TV's base: click it and a hand pulls it up, with a number pad, a
  channel and volume wheel and everything else on it. Your own TVs can
  have it too (`remote`).

## [0.8.0] - 2026-12-30

### Added

- Weather, for where you are or a place you pick: now and the next five
  days. It's a widget (`kind = "weather"`), a newspaper or a hologram; a
  **Weather** channel on every TV; and a page of the panel's computer
  monitors, behind their new **PAGE** button. Forecasts come from
  Open-Meteo.com, and only while one shows.
- Things for the wallpaper's desk and shelf that you can use: lamps to
  switch on and off (a banker's lamp, a ring of light, a glass tube and a
  plant under a dome), a mug to sip from until it's empty, and a
  telephone that rings (`kind = "lamp"`, `"mug"` and `"phone"`).
- Books that hold notes (`kind = "books"`: standing, in a pile, or as
  crystals). Click one to write in it, like a sticky note; a slip of
  paper marks the ones with a note, and pointing at one shows its first
  line. Notes are text files in a `Notes` folder next to the config.

- The music players' buttons work the TV, and go in when you click them.
  Play on the cassette deck and the pocket player plays what the TV is
  set to (turning it on if it's off, or carrying on if it's paused) and
  Stop pauses it, or closes it if you choose that in the settings
  (`[visualizer] stop`); the record player's one button does both. Your
  own players can have them too (`play`, `stop` and `play_stop`).
- Play stays pressed in while the TV plays and Stop while it doesn't,
  as on a real deck. With the tape or record out, they all come up.
- Each TV has its own channel, volume and power, so two can play
  different things at once, and one can be turned off while another
  plays. What each is set to is remembered by monitor.
- The CRT monitor's power button works: the panel's picture shrinks to a
  dot and the green lamp goes out, until you click it again. Each panel
  has its own, and stays off after a restart. Your own monitors can have
  the button too (`power` and `lamp`).
- A channel guide: click the middle of the TV's channel dial and pick a
  channel from the list, while what's on plays on. On the vintage TV a
  hand holds up a printed guide with the current channel ringed in red;
  on the hologram it's a see-through pane over the video. You can choose
  the hand's skin colour in the settings (`[youtube] hand`).
- Click the middle of the volume dial to mute the TV, and again to unmute
  it.
- Mirror, a channel every TV gets when there's more than one: it shows
  the same as another TV, in step, with the sound from one and one volume
  for both. A button under each TV has all the others mirror it, or go
  back to what they were on.
- A security camera (`kind = "camera"`, a retro one or a hologram).
  Click it to turn on the PC's webcam, which shows on the TVs' new
  **Security camera** channel as an old monitor would. It's off until you
  click it, each time Wallflex starts, and while the TV is covered. The
  picture stays on the PC: it isn't recorded or sent, and has no sound.
- Rewind and fast forward on the tape players: skip 10 seconds, wind like
  a real tape, or go to the previous or next video, as you choose in the
  settings (`[visualizer] wind`).
- Take the tape or record out, and that visualizer goes dark: click
  Eject or the tape, the record player's arm, or the hologram's disc.
  Click again, or Play, to put it back. Each player is its own: with one
  on every monitor, only the one you click changes, and it works the TV
  on its own monitor.
- Scratch the record: drag it round to hear the sound go back and forth.
  The TV carries on from where you let go.

### Changed

- YouTube TV as a channel no longer starts a stream by itself: it opens
  on its page of streams, silent, for you to pick one. **Back**, under
  the screen, goes back to that page.
- Wallflex is much lighter. Drawing a frame of the futuristic player and
  its neighbours takes a third of the time it did, and the bars and CPU
  columns move at about 30 frames a second instead of 60 (just as fast),
  so Windows' own drawing on the graphics card halves too.
- A widget that other windows cover isn't drawn, in either performance
  setting, and with every widget covered Wallflex sleeps after ten
  seconds. A covered TV plays on, but only its sound: the browser draws
  nothing and gives back memory.
- Wallflex gives way to games. While one fills the screen it runs as in
  light, without the visualizer, at a lower priority, and doesn't watch
  the mouse (so clicks on widgets do nothing until the game is left).
  Browsers and video players filling the screen don't count as games.

### Fixed

- In the guides reader's Claude view, chats in Claude's sidebar could be
  written in the page's own colour, and so hard to see.

## [0.7.0] - 2026-12-30

### Added

- Scenes: the settings app's new **Scenes** tab saves the widgets, looks
  and backgrounds of all your monitors under a name, and switches
  between them in one click, with an undo. Channels, Discord and the
  General settings stay the same in every scene.
- A `youtube` widget plays YouTube videos and playlists behind the
  desktop icons. Copy a link and click the clipboard on the widget; it
  remembers the last one, and `[youtube] link` in the config sets the
  first. YouTube's own controls work: point at the video to show them
  and click. `width` sets its size (also in the settings app). Until you
  click play it's only a still picture; a video opens in a separate
  program, `wallflex-player.exe`, which uses about 300 MB while it's
  open and nothing once stopped. It keeps playing behind full-screen
  windows.
- The video plays on a vintage TV. Turn it off with `[youtube] tv =
  "none"` or in the settings app, or add TVs of your own, vintage or
  modern: a PNG and a small text file in a `TVs` folder next to the
  config (see "Your own TVs" in `SETUP.md`).
- A second TV, `tv = "hologram"`: a futuristic glowing pane above a
  projector. While it's off you can see through it. The bars above its
  name move with whatever the PC is playing, like the visualizer.
- The vintage TV has a level meter under its volume dial: stacks of
  little lamps, green to red, that light up with the sound.
- A power button on both TVs. The vintage one's picture shrinks to a line
  and a fading dot; the hologram folds down into its projector. Turning
  the TV back on carries on with what was playing, and it stays off
  after a restart if you left it off. Your own TVs can have the button,
  the bars and either animation too.
- Channels: Twitch and Kick channels, YouTube videos and playlists, and
  any other website that plays video, set up on the settings app's new
  **Channels** tab (or as `[[channel]]` in the config). The TV's top dial
  goes through them, and the bottom one is the volume: drag a dial
  round, click its right or left side, or turn the mouse wheel over it.
  The dials glide to where they're set. The volume holds whatever the
  site does; its own volume and mute buttons move the dial. TVs without dials
  get buttons instead. The clipboard takes all these links too.
- YouTube itself can be a channel (**+ YouTube** on the Channels tab):
  its front page, and every video picked, searched for or pasted.
- Changing channel shows the site's logo and the channel's name for a
  second, then fades out.
- Search YouTube on the TV: the magnifying glass opens a small box to
  type in (or to paste a link), and the results show on the TV, to
  scroll and click. The house shows YouTube's front page, and an arrow
  goes back to the results after you pick a video.
- The TV's buttons are icons that suit it: engraved ivory push buttons on
  the vintage one, glowing ones on the hologram (`buttons` in your own
  TVs). Pointing at one says what it does.
- Suggested videos you click play on the TV, and it remembers them.
  Clicking a video's title shows its page on the TV. Only links to other
  websites open in your browser.
- The person on the TV (and **Open / sign in** on the Channels tab) opens
  a site in an ordinary window, for the ones that need an account.
- Retro looks for the music visualizer: a record player (the album art
  turns as the record's label and the arm swings over when music
  plays, then moves in toward the label as the video on the TV plays,
  silent parts included), a pocket cassette player, a cassette deck and
  an 8-track player. Pick one in the settings app or with `style` in the widget, so
  each visualizer can have its own; plain bars stay the default. You can
  add your own (see "Your own players" in `SETUP.md`).
- A `clock` widget, with a `style`: retro (`walnut`, `sunburst`, `flip`)
  or futuristic (`hologram`, `orbit`, `segments`).
- A `settings` widget: a gear, or a leather book with `style = "book"`,
  that opens the settings app. If it's already open, this and the tray
  menu now bring it to the front.
- The guides icon can be a leather book instead, `style = "book"`, to
  put on the desk or shelf of a wallpaper.
- The panel can be shown on an old computer monitor, `style = "crt"` in
  `[panel]` or in the settings app. It grows with the panel, and you can
  add your own (see "Your own monitors" in `SETUP.md`).
- Every widget now has a futuristic look, `style = "hologram"`, to go
  with the hologram TV and clock. The panel and the visualizer float
  above a projector, the guides and settings buttons are icons of light,
  and the CPU, network, graphics card, memory and Discord widgets sit on
  a pane of glowing glass.
- Every widget can have its own size: `size` in `[[layout.widget]]`
  (0.25 to 4), or the **Size** slider in its options in the settings
  app. It keeps its distance from the corner or edge it's against.

### Changed

- The settings app is easier to use. It's organised by monitor instead
  of by layout. The **Widgets** tab lists a monitor's widgets, and
  clicking one, there or on the monitor, shows just its options; the
  Panel and Network tabs are gone, as those options are now with the
  widgets they change. Looks are picked from pictures, **+ Add widget**
  opens a gallery, and every background setting is on one tab. Any
  change can be undone (Ctrl+Z), Delete removes the selected widget, and
  widgets show see-through over your picture instead of on black. If the
  settings file was changed elsewhere, saving asks which to keep.
- `wallflex --preview` with `--widget all` saves every look of every
  widget, see-through.

### Fixed

- When Discord refused the sign-in (a wrong client secret, say) or you
  cancelled the approval, Wallflex kept asking for approval again and
  again. It now stops and the widget says what's wrong. The settings app
  warns when the client secret looks like the application's Public Key.
- Turning Discord off or changing its settings while an approval was open
  could leave the old attempt running, still asking.
- Discord pictures dropped to save memory are downloaded again when
  they're next needed, instead of staying blank until a restart.
- Quitting with the visualizer on ended in a crash (nothing was lost, but
  Windows could note it as one).

## [0.6.1] - 2026-11-02

### Changed

- Closing the guides reader (the X, Esc, the book icon or clicking
  elsewhere) now quits it at once instead of keeping it hidden for two
  minutes, so its memory is freed straight away. It opens again where
  you left off: the same guide or web page scrolled to the same place,
  or the same Claude page.

## [0.6.0] - 2026-11-01

### Added

- The reader's guide list has a Claude entry that shows claude.ai in a
  second browser view (sign in once; it's kept with the reader's other
  browser data). The Contents column then lists Claude's sidebar: New
  chat, Chats, Projects and Artifacts. Leaving Claude closes the view.
  Sign in with email; Google refuses sign-in from embedded browsers.
  Claude takes the reader's style: light or dark to suit the theme, the
  theme's page and text colours (labels and icons too), and the reading
  font, size and line spacing for messages and code. On light themes
  code is darkened, since Claude colours it for the account's own mode.
  Claude's other text (thinking steps, labels, the reply box) takes the
  reading font and is scaled to match the reading size, with its
  padding and spacing (in Claude's compact layout). Contents shows or
  hides the sidebar list; hidden, Claude's own sidebar has room to
  show. The corner menu (with its fading backdrop),
  guide list, Aa panel and contents rings open over Claude, as they do
  over guides.
- `tools\package.ps1` checks the reader's and settings pages' scripts
  with `node --check` (a syntax error blanks the whole page).

- The reader draws maths in Markdown guides (`$x^2$`, `$$...$$`), so
  converted LaTeX shows its formulas instead of raw TeX. Unreadable
  formulas stay as their source.
- The reader can show web pages in reader mode (an article without the
  menus and ads, in your reading style). Open the guide list (Ctrl+K),
  paste an address such as `oldschool.runescape.wiki/w/Abyssal_whip`
  and press Enter. Links in the page open in reader mode too, with a
  Back link and "Open in browser" at the top. Pages are fetched with
  Windows' own `curl.exe`; scripts never run.
- A web page in the reader has a **Save as guide** link that writes it
  into the Guides folder as Markdown (never overwriting; the source
  address is noted at the top). Markdown guides may now show pictures
  from https addresses.
- A **Contents** button in the reader's corner menu. Clicking it pins
  the page's headings as a column in the left margin (clicking again
  unpins); the column follows your place, shows a title too long for it
  in full when you point at it, and is remembered. Narrow windows hide
  the column. Hovering the button instead fans the main sections out
  around the corner; pointing at one with sub-sections opens a further
  ring for them, and so on (rings above the parent's keep only the
  section that led there; nothing moves as you go deeper). Click a section to
  jump to it. It works for
  web pages and for Markdown and text guides.
  Its text is 1 px bigger than the reading text size you set, and its
  other sizes follow (its rows are tighter in Compact line spacing and
  looser in Airy).
  Drag the column's right edge to resize it (double-click for the usual
  width); the width is remembered.
- In the pinned contents column, sections that have sub-sections get an
  arrow to fold or unfold them. Folded sections stay folded while you
  read the page, and the section holding your place is marked.
  Buttons at the top of the column fold or unfold every section at once.
- The reader's guide list has a **-> MD** button on HTML and LaTeX
  guides that converts them to Markdown with pandoc (found on `PATH`;
  not included), writing a `.md` copy beside the original. LaTeX
  (`.tex`) files now show in the guide list as plain text. PDFs can't be
  converted.
- Dragging the floating reader against the left or right edge of the
  screen and letting go pins it to that side.
- Dragging the reader's menu dot while it is pinned unpins it and floats
  the window with the dot under the pointer.
- The reader's settings (gear) panel has a **Menu dot** choice that moves the dot
  (and its fan of buttons) to any corner. A bottom corner keeps it off
  the toolbar of Edge's PDF viewer, which it covered at top-left.
- A `guides` widget: a book icon that opens your own guides in a
  borderless reader window on the desktop. Put Markdown, HTML, PDF or
  text files in the `Guides` folder next to `config.toml`
  (`%APPDATA%\Wallflex\Guides`). The reader floats in the corner by the
  icon and hides when you click elsewhere, press Esc or click the icon
  again; its pin buttons dock it full height to the left or right side
  of the screen instead (the side is remembered), and maximised windows
  make room for it. Ctrl+K picks a guide.
  It's a separate, optional program (`wallflex-reader.exe`) using
  WebView2, so it only uses memory while it's open, and it exits two
  minutes after it's hidden.
- The reader's settings (gear) button sets how guides look: a theme (Auto, which
  follows Windows, Light, Sepia, Dark or Black), the font (Segoe UI,
  Sitka, Georgia, Verdana, Bahnschrift or Cascadia Mono), the text size
  and the line spacing. Changes show at once and are remembered.
  Markdown and text guides follow all of it; HTML and PDF guides keep
  their own look.
- The reader has no title bar: the guide fills the window, and its
  buttons (guides, settings, folder, pin left, pin right, close) fan out
  from a faint dot in the top-left corner when you point at it.
- The reader can be resized: drag any edge or corner of the floating
  window, or the inner edge of the pinned one. Both sizes are
  remembered, and a pinned reader's new width is kept free for it.
- The floating reader can be moved: drag the dot in its top-left
  corner (a click still opens the buttons). It stays where you put it,
  also next time, unless you open it from a book icon on another
  monitor.

### Removed

- The reader's two pin buttons (dock left, dock right) are gone from
  the corner menu. Dragging the window against a side of the screen
  still docks it, and dragging the menu dot undocks it. The Contents
  button no longer shows a caption.
- The contents list's Unpin button. Press the Contents button in the
  corner menu again to unpin it.

### Fixed

- Widgets move to stay clear when the work area changes, such as when
  the taskbar moves; before, they stayed put until Wallflex restarted.
  The pinned guides reader covers widgets instead of moving them, so
  they're always where the settings app shows them.
- The installer now closes a running guides reader before upgrading or
  uninstalling; before, it only quit Wallflex and the reader blocked
  the update. `wallflex-reader --quit` closes a running reader.

## [0.5.0] - 2026-10-25

### Added

- A picture library in the settings app: **Browse…** next to a picture
  box opens a gallery of the pictures in `%APPDATA%\Wallflex\Pictures`,
  grouped by folder, to pick from. **Import files…**, **Import
  folder…** or dragging pictures in copies them there (the originals
  stay put, and the same picture isn't copied twice). Pictures can be
  deleted from the gallery, and **Open folder** shows the library in
  File Explorer.

## [0.4.0] - 2026-10-25

### Added

- `image_fit = "span"` stretches one picture across every monitor that
  uses it, drawn the same physical size on each (from the size the
  monitor reports), so it carries on across the gap between screens.
- Per layout, `image_zoom` and `image_offset = [x, y]` zoom and move
  its monitor's picture, to line a spanned picture up exactly (or to
  frame any picture).
- The settings app shows the picture itself on each monitor, has
  **Zoom** and **Shift** per layout, moves a picture with Alt+drag,
  and can draw the monitors at their real sizes.
- `wallflex --info` gives each monitor's size in millimetres.

### Changed

- Smooth mode no longer steps down to normal or light on its own: it
  stays smooth until the PC's CPU or RAM is 90% used (was CPU at 80%,
  or Wallflex itself over 2% CPU), then drops to light and climbs back
  once the PC has had room for a while.

## [0.3.0] - 2026-10-24

### Added

- `background = "transparent"` keeps your Windows wallpaper and draws
  just the widgets on top, with smooth edges and text.
- `image` shows a picture behind the widgets (JPEG, PNG, BMP, GIF or
  TIFF), fitted with `image_fit`: `"fill"`, `"fit"`, `"stretch"` or
  `"center"`. Set it once for every monitor, or per layout for a
  different picture (or none) on each. The settings app has both under
  **General**, and per layout.

## [0.2.0] - 2026-10-24

### Added

- An installer, `wallflex-<version>-setup.exe`: installs for your
  account only (no admin), adds a Start menu entry and optionally
  starts Wallflex at sign-in. Upgrades close the running copy and keep
  your settings; it uninstalls from Installed apps and asks before
  deleting your settings. The zip is still there for a portable copy.
- An app icon (the tray icon's three bars on blue) for the exe, the
  Start menu, Installed apps and the installer.
- `[network] seconds` sets how much history the network graph shows
  (10 to 300).
- An optional settings app, `wallflex-settings.exe` (**Open settings**
  in the tray menu, or **Wallflex Settings** in the Start menu): your
  monitors with live previews of the widgets, which you drag into
  place, and tabs for layouts, panel parts, the network graph, Discord,
  background and performance. It checks changes with Wallflex before
  saving and keeps the old file as `config.toml.bak`. The installer
  offers it as an optional component.
- `wallflex --check` checks the settings file, `wallflex --info`
  prints the monitors and GPUs as JSON, and `--preview` with
  `--widget all` saves every widget. With `--config`, previews use
  that file's panel parts, graph length and background.

### Changed

- The network graph shows the last 30 seconds by default (was a
  minute), with rounded lines and filled areas under download and
  upload.
- Animation costs less: a frame of the gliding bars no longer redraws
  the panel's other blocks, solid fills skip the blending maths, and
  Discord updates repaint only the Discord widget.
- Bars, columns, outlines and other rectangles are drawn on whole
  pixels, so their edges are crisp instead of smoothed, and repeated
  blends are reused. With the change above, a 4K glide frame went
  from about 0.97 ms to 0.57 ms. Rings and curves are still smoothed.
- Smooth mode now stays smooth until the PC is 80% busy, then drops
  straight to light (it eased off at 60% and again at 85%).
- In light mode, a monitor hidden by a full-screen window stops
  drawing and frees its memory. When every monitor with widgets is
  hidden, Wallflex sleeps (no sensor readings, sound capture or
  animation) until one is visible again.

### Fixed

- Wallflex no longer keeps switching itself from smooth to normal for
  no reason. It measured its own CPU use with Windows' usual counters,
  which charge a whole 15.6 ms clock tick to whatever is running when
  the tick lands; with animation timers waking it right on the ticks,
  that read three to four times the real use. It now counts CPU
  cycles. (Task Manager uses the same tick counters, so it still shows
  short 3-5% jumps that aren't real.)

## [0.1.0] - 2026-10-24

The first release.

### Added

- Widgets drawn behind the desktop icons, on every monitor, with a
  layout per monitor (anchored to corners or edges, sized to the
  monitor's height) in `%APPDATA%\Wallflex\config.toml`, reloaded live.
- Performance panel: CPU thread columns grouped by real core, network
  graph shaded green to red toward the adapter's (or your plan's)
  speed, per-GPU rings (load, VRAM, temperature, power, fan), RAM bar
  with a section per memory stick, SSD temperatures. `[panel]` turns
  parts off; by default everything detected is shown.
- Discord widget (your own Discord application): your call with
  speaking rings and mute/deafen badges, names or avatars-only view,
  a server's voice channels, friends online, recent notifications that
  open Discord when clicked, hover highlights.
- Music visualizer: 32 bands from 20 Hz to 20 kHz, coloured by
  loudness, with what's playing (album art or video thumbnail, title,
  artist) from Windows' media controls.
- `performance = "smooth"` (default) or `"light"`, with Wallflex keeping
  itself under 2% CPU and 120 MB of memory either way.
- Tray menu (settings, log, start with Windows, quit), `--preview` to
  render widgets to a BMP, and a setup guide for friends.

[Unreleased]: https://github.com/BonelessPig/Wallflex/compare/v0.12.0...HEAD
[0.12.0]: https://github.com/BonelessPig/Wallflex/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/BonelessPig/Wallflex/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/BonelessPig/Wallflex/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/BonelessPig/Wallflex/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/BonelessPig/Wallflex/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/BonelessPig/Wallflex/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/BonelessPig/Wallflex/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/BonelessPig/Wallflex/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/BonelessPig/Wallflex/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/BonelessPig/Wallflex/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/BonelessPig/Wallflex/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/BonelessPig/Wallflex/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/BonelessPig/Wallflex/releases/tag/v0.1.0
