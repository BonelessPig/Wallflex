# Setting up Wallflex

Wallflex draws desktop widgets (CPU, network, GPU, RAM, SSDs and an
optional Discord panel) behind your desktop icons. It's one small exe:
no admin rights, no Wallpaper Engine.

Needs Windows 10 or 11.

## 1. Install

Run `wallflex-<version>-setup.exe`. It installs for your account only
(no admin) into `%LOCALAPPDATA%\Wallflex`, adds Wallflex to the Start
menu, and can start it when you sign in. Windows SmartScreen may warn
that it's from an unknown publisher, because it isn't signed: choose
**More info > Run anyway**. To update, use the tray
menu, which says when there's a newer version, or run its setup: it closes
Wallflex, replaces it and keeps your settings.

The setup also offers the **settings app** (ticked by default; choose
"Wallflex only" to leave it out). It's a window for arranging the
widgets by dragging them and changing settings without editing the
file. It only runs while its window is open. It also offers the
**guides reader** (ticked by default too), which opens your own guides
from a book icon on the desktop; see "Guides" below. The **video
player** (also ticked) is for the TV.

Or, for a portable copy, unzip `wallflex-<version>.zip` somewhere
permanent and double-click `wallflex.exe`. (If you move the exe later,
turn "Start with Windows" off and on again so it points at the new
place.)

The widgets appear behind your icons, and a Wallflex icon appears in
the notification area. Windows 11 hides new icons under the **^**
button at first; drag it onto the taskbar to keep it in sight.

## 2. The tray menu

Click or right-click the Wallflex icon:

- **Update to Wallflex X.Y.Z** is there when a newer version is out. It
  downloads the setup from GitHub, checks it, installs it and starts
  Wallflex again, with your settings as they were. Save anything you're
  changing in the settings first: they close too. A copy from the zip has
  **Get Wallflex X.Y.Z** instead, which opens that version's page.
  Wallflex asks GitHub about this once a day; to stop that, untick
  **Check every day** on the settings' **General** tab, or set
  `check_for_updates = false`. The same tab shows which version you have,
  and **Check for updates** there asks right away and can install it too.
- **Open settings** opens the settings app, if you installed it.
  Otherwise it opens `config.toml` (in Notepad if nothing else is set
  up for `.toml` files).
- **Open log** opens `wallflex.log`, which explains any problem.
- **Start with Windows** starts Wallflex when you sign in. Click again
  to stop that.
- **Quit Wallflex** removes the widgets until you start it again.

## 3. Settings

The easy way is the settings app (**Open settings** in the tray menu,
or **Wallflex Settings** in the Start menu). It shows your monitors
with the widgets where they'll appear, drawn with live readings.

It opens in the same window as the guides (without the guides reader, in
one of its own), and stays open when you click elsewhere. Drag it by its
top edge. Point at the faint dot in its corner for the theme, which the
guides share, the settings folder and **Close**; if there's something you
haven't saved, it asks first.

- **Drag** a widget to move it. It sticks to the nearest corner or edge,
  so it stays in place if the resolution changes.
- **Click** a widget, or its name on the **Widgets** tab, for its look,
  position and options. Arrow keys nudge it and Delete removes it.
- **+ Add widget** shows every widget there is. Each monitor can have
  its own: pick the monitor at the top of the tab first.
- **Undo** (Ctrl+Z) takes back any change.
- **Save** (Ctrl+S) puts it on the desktop about a second later. Your
  previous file is kept as `config.toml.bak`. Saving rewrites the file
  without your own comments.

To change the look of everything at once, open the **Themes** tab and click
a theme: **Vintage** (a wood-panelled office), **Futuristic** (holograms
over a neon city), **Jelly** (see-through electronics in candy colours), **Brat**
(lime, black and pink), **Art Deco** (black lacquer, brass and emerald),
**Pirate** (timber, rope and brass), **Wild West** (barn wood, leather
and tin stars) or **Beach** (bamboo, straw and seashells). It changes
every widget's look and the wallpaper, and leaves your widgets where they are. **Save** puts it on the desktop.

Under each theme are its four backgrounds: some are scenes, and at least
one is a bookcase, shelves or a desk to stand your widgets on. Click one to
use the theme with it. If the theme is on already, only the background
changes.

To go back and forth between setups, choose **Save this setup…** on the
same tab and name it: that's a scene. Clicking a scene puts it on the
desktop straight away and saves it. A scene keeps every monitor's
widgets, looks and backgrounds; channels, Discord and the General
settings stay as they are. Changes you make later aren't in the scene
until you choose **Update**. Scenes are kept in `scenes.json` in the
settings folder.

For a background picture, open the **Background** tab, pick a monitor or
**All monitors**, and press **Browse…**.
**Import files…** or **Import folder…** (or dragging pictures onto the
window) copies them into your picture library,
`%APPDATA%\Wallflex\Pictures`; your originals stay where they are.
Then click a picture to use it. **Open folder** shows the library in
File Explorer, where you can also add, rename or remove pictures.

Or edit the file by hand. The first run writes
`%APPDATA%\Wallflex\config.toml`. Every option is explained in
comments inside it (`config.example.toml` in the zip is the same
file). Save it and the change shows about a second later.

- `background`: the colour behind the widgets, such as `"#101418"`,
  or `"transparent"` to keep your Windows wallpaper and just add the
  widgets on top.
- `image`: a picture to show behind the widgets, such as
  `'C:\Users\you\Pictures\wallpaper.jpg'` (single quotes, so the
  backslashes work). A relative path such as `'Pictures\sky.jpg'` is
  inside the settings folder: that's how library pictures are named.
  `image_fit` says how it fits the monitor:
  `"fill"` (the default: covers it, cropping the edges), `"fit"` (the
  whole picture, with bars of background), `"stretch"`, `"center"` or
  `"span"` (one picture across every monitor using it).
  A layout can set its own `background`, `image` and `image_fit` for
  the monitors it's used on (`image = ""` for none), so each monitor
  can have a different picture.
- A spanned picture is drawn the same physical size on every monitor
  (Wallflex reads each screen's size from the monitor), so it carries
  on across the gap between them. To line it up exactly, a layout can
  set `image_zoom` (bigger or smaller on its monitor) and
  `image_offset = [x, y]` (moved right and down, in pixels). In the
  settings app these are under **Move or zoom the picture** on the
  **Background** tab; Alt+drag a monitor to move its picture, and tick
  **Show monitors at their real sizes** to see how they line up.
- `check_for_updates`: `false` stops Wallflex asking GitHub once a day
  whether there's a newer version.
- `performance`: `"smooth"` (the default) for smooth animations until
  your PC's CPU or RAM is 90% used (then it switches to light), or
  `"light"` for no animations and the least work. Either way Wallflex
  stays under 120 MB of memory. Widgets that other windows cover aren't
  drawn, and Wallflex sleeps while all of them are covered. While a game
  fills the screen it does as little as it can: no visualizer, and
  widgets on your other monitors update once a second and can't be
  clicked. A TV plays on, so turn it off first if the game needs
  everything. In the settings app, point at a widget's **Impact** for what
  it costs and when; the plain looks cost the least.
- `[[layout]]`: which widgets go on which monitor. `monitor` can be
  `"*"` (every monitor), `"primary"`, a resolution such as
  `"2560x1440"`, or a name such as `"DISPLAY2"` (the log lists your
  monitors' names when Wallflex starts).
- `[[layout.widget]]`: a widget's `kind`, the corner or edge it sits
  in, and how far from it. Distances are in thousandths of the
  monitor's height, so a layout looks the same at any resolution.
  `size` makes just that widget bigger or smaller (0.25 to 4, 1 being
  normal), on top of the layout's own `size`. In the settings app it's
  the **Size** slider in the widget's options.

If you make a mistake, Wallflex keeps the last good settings and says
what's wrong in the log.

For a music visualizer, add a widget with `kind = "visualizer"`. It
shows whatever your default speakers play, with the song or video's
title, artist and album art (from Windows' media controls, preferring
music apps, then browsers). It uses no CPU while it's quiet, and rests
while other windows cover it or a game fills the screen.

It can also be an old music player. Pick its **Look** in the settings
app, or give the widget a `style` in the config:

```toml
[[layout.widget]]
kind = "visualizer"
style = "turntable"
```

Each visualizer has its own.

- `turntable`: a record player. The album art turns as the record's
  label, and the arm swings over the record while there's sound,
  or while the TV plays, moving in as the video does.
- `portable`: a pocket cassette player.
- `cassette`: a cassette deck.
- `eight-track`: an 8-track player, whose lamp moves on with each song.
- `hologram`: a futuristic one: a glowing disc, the album art turning in
  its middle, and bars of light above a projector.
- `jelly`: a see-through pink pocket player with a click wheel.
- `brat`: a lime one with a big square button.
- `deco`: an Art Deco gramophone in lacquer and brass, which works as the
  `turntable` does.
- `pirate`, `west` and `beach`: record players on a treasure map, on
  leather and on the sand, which work the same way.
- `cd-player`: a see-through portable CD player. The disc turns, with the
  album art in its middle.
- `none`: plain bars.

`style` in a `[visualizer]` section is for the ones that don't have
their own.

The players can be used, too. Their buttons work whatever is playing:

- **A music app**, such as Spotify or Apple Music, or a page in your
  browser, such as SoundCloud. Any app works that shows in Windows' own
  media controls (by the volume slider). There's nothing to sign in to.
- **The TV** on the same monitor, or if there's none, the one you used
  last.

If both play, they work the TV; if neither does, whichever played last.
To have them always work one of the two, change it in the settings app, or
with `works = "tv"` or `"app"` in a `[visualizer]` section. Each player is
its own: taking the tape out of one leaves the others as they are.

- **Play** turns it on and plays what it's set to, or carries on if it's
  paused, and **Stop** pauses it. The record player's button does both.
  To have Stop close the video instead, change it in the settings app, or
  with `stop = "close"` in a `[visualizer]` section.
- **Rewind and fast forward** (`cassette`, `portable`, `jelly`, `brat` and
  `cd-player`) skip 10 seconds. To have them wind like a real tape until you click again, or
  go to the previous or next video, change it in the settings app, or
  with `wind = "fast"` or `"video"` in a `[visualizer]` section. Apps
  can't be wound, so there "fast" skips too, and one that can't skip, such
  as Apple Music's, goes to the previous or next song.
- **Eject**, or clicking the tape itself, takes the tape out and turns
  that visualizer off; the TV plays on. On the record player click the
  arm, on the hologram and the CD player the disc. Click again, or Play, to put it back.
- **Scratch the record**: drag it round (`turntable`, `hologram` and
  `cd-player`).
  You hear the last couple of seconds back and forth, and the TV carries
  on from where you let go. Desktop icons lying on the record can't be
  clicked, so keep it clear of them.

#### Your own players

A player is two files in a `Players` folder next to `config.toml`, for
example `Players\boombox.png` and `Players\boombox.toml`. Use it with
`style = "boombox"` (letters, digits, `-` and `_`), or pick it in the
settings app (reopen it to see new ones). The **PNG** is the player, up
to 4000 pixels each way, see-through around it. The **TOML** says what's
where, in pixels of the PNG. Only `name` and `width` are needed:

```toml
name = "Boombox"               # shown in the settings app
width = 400                    # how wide to show it (100 to 1000)
bars = [80, 640, 440, 70]      # left, top, width, height
bars_count = 20                # how many (2 to 32; 12 if left out)
bars_lamps = 6                 # bars made of this many lamps (2 to 20)
bars_color = "#5FF4FF"         # green to red if left out
title = [600, 630, 400, 42]    # the song
artist = [600, 672, 400, 34]
text = "#F3DCAE"               # the colour of both
cover = [120, 240, 116, 116]   # album art, lying still
reels = [[264, 415, 33], [480, 415, 33]]  # across, down, radius: turn
record = [400, 415, 110]       # album art as a turning record's label
arm = [930, 190, 560]          # a record player's arm: pivot and length
arm_angles = [4, 33]           # resting and playing, in degrees from
                               # straight down toward the left
arm_end = 50                   # optional: where the arm is at the end of
                               # a track on the TV, moving in as it plays
lights = [[600, 602, 11], [660, 602, 11]]  # one is lit, by song
play = [232, 896, 132, 92]     # buttons that play and pause the TV
stop = [528, 896, 132, 92]
play_stop = [90, 692, 60, 60]  # one button that does both
rewind = [84, 896, 132, 92]
forward = [380, 896, 132, 92]
eject = [576, 466, 84, 84]
tape = [74, 198, 596, 404]     # the tape that can be taken out, or
disc = [400, 415, 330]         # the record (middle, radius)
empty = "#0C1420"              # the colour behind it
button_corner = 12             # how round their corners are
buttons_spring = true          # optional: they're only in while the mouse
                               # holds them, not while the TV plays
```

If something's wrong with it, the bars show without a player and
`wallflex.log` says why.

### TV: YouTube, Twitch, Kick and other sites

Add a widget with `kind = "youtube"` (**TV** in the settings app) to
watch videos on the desktop. It plays on a vintage TV. The buttons under
the screen say what they do when you point at them:

- The **magnifying glass** opens a small box over the TV: type what to
  look for and press Enter. YouTube's results show on the TV; scroll
  with the mouse wheel and click one to play it. A link works in the
  box too. (It's a window of its own because nothing can be typed
  behind the desktop icons; Esc or a click elsewhere closes it.)
- The **house** shows YouTube's front page.
- The **clipboard** plays the link you copied.
- The **two TVs** (with more than one TV) have every other TV mirror
  this one; click again for them to go back to what they were on. See
  [More than one TV](#more-than-one-tv).
- The **arrow** goes back to the results after you picked a video.
- The **square** stops the video.

Adverts among YouTube's results are YouTube's own. Point at the video
for the site's own controls (pause, captions, quality); click the
progress bar to skip (dragging it doesn't work). Click a suggested video
and it plays on the TV too; clicking the title of the one that's on
shows its own page on the TV, which also helps when a video says it can
only be watched on YouTube. Links to other websites open in your
browser. The **square** ends the video and frees its memory. The **power
button** does too, and turns the TV itself off: the vintage one's screen
goes black, and the hologram folds away until only its projector is
left. Click it again to turn the TV on and carry on with what was
playing. If it's off when Wallflex closes, it stays off.

#### More than one TV

Each TV has its own channel, volume and power, remembered by the monitor
it's on. Two can play different things at once, and turning one off
leaves the others as they are. Each one that plays uses about as much
memory as the first.

With more than one, the channel dial also has a **Mirror** channel: it
shows the same as another TV that's playing (the one you used last), in
step. The sound comes from one of them, they share one volume, and a
click on either works both. Adverts can differ between them; the other
waits or catches up. While you choose a video, only that TV shows the
choice. Turn the dial to another channel to stop mirroring, and the TV has
its own volume back. The button with two TVs does the same for every other
TV at once.

#### Security camera

A widget with `kind = "camera"` (**Security camera** in the settings app;
`style = "hologram"` for a futuristic one, `"jelly"` or `"brat"` for one
from the 2000s, `"deco"` for an Art Deco one, or
`"pirate"`, `"west"` or `"beach"`) shows the PC's webcam on a TV.
It's **off** until you click it, each time Wallflex starts. Then:

1. Click the camera: its lamp turns red.
2. Turn a TV's channel dial to **Security camera**, the last channel (or
   the one before Mirror), and click play.

Click the camera again to turn it off, which closes the picture and lets
go of the webcam. It's also let go while other windows cover the TV.
The picture stays on your PC: nothing is recorded or sent anywhere, and
there's no sound. If it says **NO SIGNAL**, no webcam was found, another
program is using it, or Windows doesn't let desktop apps use it (Windows
Settings > Privacy & security > Camera).

#### Channels

Set up channels on the settings app's **Channels** tab, or in the
config:

```toml
[[channel]]
link = "https://www.youtube.com/"

[[channel]]
name = "Music"        # optional
link = "https://www.twitch.tv/monstercat"

[[channel]]
link = "https://kick.com/someone"
```

A channel can be a Twitch or Kick channel, a YouTube video or playlist,
or the page of any other site that plays video. YouTube's front page
(**+ YouTube** in the settings app) makes a channel to pick videos on;
whatever you pick, search for or paste from YouTube is on that channel
too.

**Spotify, Apple Music and SoundCloud** can be channels as well: add one
with its button on the Channels tab, or with its address as the link
(`https://open.spotify.com/`, `https://music.apple.com/` or
`https://soundcloud.com/`, or the page of one playlist). The TV shows the
website; click the music you want on it. The dials and the record and tape
players then work it. Spotify and Apple Music need you to sign in (see
below), and play what your subscription allows. The TV takes about 320 MB
of memory while it's on, so if you have the service's own app, playing it
there and working it with a record or tape player is lighter.

The TV's top dial goes through the channels and the bottom one is the
volume. What you can do with them:

- **Drag** a dial round with the mouse. The volume follows in steps of
  5; the channel's name shows as you turn, and it changes when you let
  go.
- **Click** a dial's right side for the next channel or louder, its left
  side for the previous one or quieter.
- Turn the **mouse wheel** over it.
- **Click the middle** of the channel dial for the channel guide, a list
  to pick a channel from while what's on plays on. The wheel turns its
  pages if there are many; Esc, or a click anywhere else, closes it.
- **Click the middle** of the volume dial to mute the TV, and again to
  unmute it.

A new channel shows its logo for a moment: YouTube's, Twitch's,
Kick's, Spotify's, Apple Music's or SoundCloud's, or the first letter of
the channel's name for other sites. The
TV stays off until you click play; while it's on, turning the dial
switches straight over. The channel and volume are remembered. The
volume is the TV's own: it doesn't change Windows' or anything else's.
It holds whatever the site does; click the site's own volume or mute
button and the dial follows.

Websites without a player for other pages (YouTube TV, Vimeo and so on)
are shown as they are, and their video fills the screen once it plays.
You can click and scroll them, but not type (the magnifying glass
searches YouTube only).

**Sites that need an account** (YouTube TV, for one): click the
**person** under the screen, or **Open / sign in** on the Channels tab. The site
opens in an ordinary window; sign in there and the TV is signed in too.
That window can also find the page you want, and its button copies the
link for a channel. A few things to know:

- Google sometimes refuses sign-ins outside a normal browser ("This
  browser or app may not be secure"). If it does, YouTube TV won't work
  on the TV. For Spotify, sign in with your email address instead.
- A site may refuse to play, or show a lower quality, outside its own
  app. There's nothing Wallflex can do about that.
- With `https://tv.youtube.com/` as the link, YouTube TV opens on its page
  of streams and waits, silent, for you to click one. **Back**, under the
  screen, goes back to that page.
- For one YouTube TV channel, open it in that window and copy its
  link, so it starts there rather than at the guide.

#### Settings

`width` sets the video's size (330 to 1700, in the same units as the
rest); the TV adds to that. A `[youtube]` section with `link = "..."`
sets what it shows first, instead of the first channel. The last video
you picked or pasted is remembered.

`tv = "hologram"` in `[youtube]` swaps the vintage TV for a futuristic one,
a glowing pane above a projector. `"jelly"` is a see-through candy TV and
`"brat"` a lime one; these two have a **remote** instead of dials and
buttons, lying at the TV's base. Click it and a hand pulls it up: channels,
volume, a number pad, the channel guide, search and the rest are on it.
`"deco"` is an Art Deco TV, `"pirate"` one built like a ship, `"west"` one
on wagon wheels and `"beach"` one under a straw roof; these have dials. With
it up, the mouse wheel changes the volume, and the keyboard's arrows and
digits work too. Click anywhere else, or press Esc, to put it back. The
settings app has all the TVs under **Look**. To have just the video, without
the TV, add `tv = "none"` to `[youtube]`, or pick **Just the video** there.

The hand that holds up the vintage TV's channel guide, or the remote, can
have your skin colour: pick a tone, or any colour, among the TV's options in the
settings app, or add `hand = "#8D5A3B"` to `[youtube]`.

Until you click play, the widget is only a picture. An open video uses
about 300 MB of memory. Behind other windows it plays on, but only the
sound, which takes less.
Some videos can't be played outside YouTube, because their owners don't
allow it; private ones and Watch later can't either, since the player
isn't signed in. It needs the installer's **video player** option
(ticked by default) and Microsoft Edge WebView2, which comes with
Windows 11.

#### Your own TVs

A TV is two files in a `TVs` folder next to `config.toml`, for example
`TVs\space-age.png` and `TVs\space-age.toml`. Use it with
`tv = "space-age"` (letters, digits, `-` and `_`), or pick it in the
settings app (reopen it to see new ones).

- The **PNG** is the TV, seen straight on, up to 4000 pixels each way.
  Its screen must be see-through, since the picture is drawn over the
  video's still image; so must everything around the TV. The video
  itself is a flat rectangle, so a TV seen at an angle won't work.
- The **TOML** says what's where, in pixels of the PNG:

```toml
name = "Space age"              # shown in the settings app
screen = [120, 80, 960, 540]    # left, top, width, height
corner = 10                     # optional: how round the corners are
bulge = 4                       # optional: how far the edges curve in
controls = [120, 640, 960, 50]  # optional: a dark place for the buttons
channel_dial = [1200, 200, 60]  # optional: across, down, radius
volume_dial = [1200, 400, 60]   # optional
pointer = "#E6FEFF"             # optional: colour of the dials' pointers
backing = 45                    # optional: how black the screen is when off
power = [1200, 600, 24]         # optional: the power button
bars = [1120, 480, 160, 80]     # optional: bars that move with the sound
bars_color = "#5FF4FF"          # optional: green to red if left out
bars_lamps = 9                  # optional: bars made of this many lamps
folds_into = 996                # optional: for a hologram, see below
buttons = "ivory"               # optional: "ivory", "glow", "jelly",
                                # "brat", "deco", "pirate", "west",
                                # "beach" or "plain"
```

A TV can have a remote instead of dials and buttons. Leave a place for it in
the picture, about seven times as wide as it's tall, and say where that is
(left, top, width, height). Wallflex draws the remote lying there: a lime
one with `buttons = "brat"`, else a candy one.

```toml
remote = [434, 1060, 332, 48]
```

`corner` (0 to 50) and `bulge` (0 to 20, for a picture tube's curved
edges) are percentages of the screen's height, and should match the hole
in the picture. A dark rim round the hole hides small differences. Best
is a screen 16 wide by 9 tall; a taller one, up to square, shows black
above and below. Without `controls`, the buttons go in a strip under the
TV. `buttons` is their style: engraved ivory push buttons, icons glowing
in `bars_color`, shiny candy-coloured or lime ones, or just white icons
(if left out). Draw the dials
without a pointer: Wallflex draws it, and turns it. Without a dial, its
buttons (arrows for the channel, loudspeakers for the volume) go with
the others. Wallflex also draws the sign on the power button; without
`power`, the TV is always on. Turning it off collapses the picture to a
dot, like an old picture tube. With `folds_into`, everything above that
height (pixels from the top) folds down to it instead, and only what's
below stays: for a hologram, where its projector starts. If something's
wrong with a TV, the video shows without one and `wallflex.log` says
why. After changing the files, save the config again to load them.

### Clock

A widget with `kind = "clock"` shows the PC's time. `style` (**Look** in
the settings app) picks how:

- `walnut` (the default): a wall clock in walnut and brass.
- `sunburst`: a mid-century wall clock with rays round it.
- `flip`: an orange flip clock.
- `hologram`: a glowing, see-through dial.
- `orbit`: planets circle the time, one each for the hour, the minute
  and the second.
- `segments`: glowing digits, with a bar the seconds fill.
- `jelly`: a see-through wall clock with its gears showing.
- `brat`: black digits on a lime display.
- `deco`: an Art Deco clock in a stepped tower of lacquer and brass.
- `pirate`: a ship's wheel.
- `west`: a sheriff's star.
- `beach`: a lifebuoy.
- `dock`: a digital clock between two speakers, with a little music
  player standing in it. The seconds fill the line on the player's screen.

Digits count to 12 or 24 as Windows is set to.

### Weather

A widget with `kind = "weather"` shows the weather now and for the next
five days: as a newspaper, or on a pane with `style = "hologram"`
(futuristic), `"jelly"` or `"brat"` (2000s), `"deco"` (Art Deco),
`"pirate"`, `"west"` or `"beach"`. It's also:

- a channel, **Weather**, on every TV, after your own channels;
- the other page of the panel's computer monitors: click **PAGE** on the
  monitor to turn to it, and again to go back.

It's for where the PC is, which Windows works out: that has to be allowed
under Windows' Settings > Privacy & security > Location, for desktop
apps too. To pick a place instead, look it up under **Where** in the
widget's options in the settings app (also in the **Channels** tab), or
write it in the config:

```toml
[weather]
place = "Springfield"
latitude = 39.80
longitude = -89.64
units = "celsius"     # or "fahrenheit"; as Windows is set if left out
```

Forecasts come from [Open-Meteo.com](https://open-meteo.com/), every half
hour while one shows. It gets the position, rounded to about a kilometre,
and the settings app sends it the name you look for. Nothing's fetched
if you don't show the weather.

### Lamps, books, a mug and a telephone

These are for a wallpaper with a desk or a shelf. In the settings app
they're under **Desk and shelf**. Each remembers how you left it.

- `kind = "lamp"`: click it to switch it on or off. A banker's lamp, or
  with `style` a `"ring"` of light, a glass `"tube"`, a plant in a
  `"terrarium"`, a lava lamp (`"jelly"`), a plasma ball (`"brat"`),
  an Art Deco fan of glass (`"deco"`), a ship's lantern (`"pirate"`), an
  oil lamp (`"west"`) or a pineapple (`"beach"`). The lava moves while
  it's on, but not during games or at the Light performance level.
- `kind = "mug"`: click it to take a sip. When it's empty, a click fills
  it. `style = "hologram"` is a glowing cup, `"jelly"` a clear one of pink
  fizz, `"brat"` a lime one, `"deco"` a glass of champagne, `"pirate"` a
  tankard of ale, `"west"` a tin cup of coffee and `"beach"` a coconut.
- `kind = "books"`: each book holds a note. Click one to write in it;
  click anywhere else (or press Esc) and it's saved. A slip of paper
  marks the books with a note, and pointing at one shows its first line.
  They stand in a row, or with `style` lie in a `"pile"`, or are
  `"crystals"`, which glow when they hold a note, or disc cases, standing
  (`"jelly"`) or in a stack (`"brat"`), or books with Art Deco spines
  (`"deco"`), bottles with the notes inside (`"pirate"`), leather ledgers
  (`"west"`) or surfboards (`"beach"`). The notes are text
  files in the `Notes` folder next to `config.toml`, named after the
  monitor and the book, so they stay when you change the look or the
  scene.
- `kind = "phone"`: click it and it rattles as it rings. An old one with a
  dial, or with `style` a see-through one (`"jelly"`) or a flip phone
  (`"brat"`), an ivory one from the 1930s (`"deco"`), a ship's bell
  (`"pirate"`), a candlestick one (`"west"`) or a seashell (`"beach"`).

### Settings button

A widget with `kind = "settings"` is a gear that opens the settings app
(or brings it to the front). With `style = "book"` it's a green leather
book that stacks with the guides one: place it 38 units lower. With
`style = "hologram"` it's a gear of light above a small projector,
`"jelly"` and `"brat"` are shiny plastic buttons, `"deco"` is a
lacquer one, `"pirate"` a doubloon, `"west"` a patch of leather and
`"beach"` a lifebuoy. The settings open on the side of the monitor it's
on.

### Guides

Add a widget with `kind = "guides"` (bottom-right is a good spot) for
a small book icon. Clicking it opens your guides in a borderless
window right on the desktop. Put the guides in the `Guides` folder
next to `config.toml` (`%APPDATA%\Wallflex\Guides`; the reader's folder
button opens it): Markdown (`.md`), web pages (`.html`), PDFs, LaTeX
(`.tex`, shown as plain text) and text files, in up to four levels of
folders. Markdown can show pictures
kept beside it and link to other guides.

With `style = "book"` (**Look** in the settings app) it's a leather book
instead, to put on the desk or shelf of a wallpaper. The reader opens on
the side of the monitor the book is on. `style = "hologram"` is a
futuristic one, a book of light above a small projector, `"jelly"`
and `"brat"` are shiny plastic buttons, `"deco"` is a lacquer one,
`"pirate"` a doubloon, `"west"` a patch of leather and `"beach"` a
lifebuoy.

The reader covers any widgets under it, pinned or not; they stay where
the settings app shows them.

- The window opens in the corner nearest the icon and hides when you
  click somewhere else, press Esc or click the icon again.
- The guide fills the window. Its buttons hide behind the faint dot in
  the top-left corner: point at it and they fan out (guides, settings,
  folder, pin left, pin right and close). Point at a button to see
  what it does.
- The dot can sit in any corner: pick one under **Menu dot** in the
  settings (gear) panel (remembered). PDFs are shown by Edge's viewer, whose
  contents and zoom controls run along the top, so **a bottom corner is
  recommended if you read PDFs**.
- Drag a floating window against the left or right edge of the screen
  and let go to dock it full height to that side; it stays open while
  you work, and windows you maximise make room for it. The side is
  remembered. Dragging the dot undocks it and floats the window under
  the pointer.
- Drag an edge or corner to resize the window (pinned, its inner
  edge). Each size is remembered.
- The book button opens the list of guides (Ctrl+K); type to find
  one. Pointing at it shows the open guide's title.
  Ctrl and the mouse wheel zoom, and the zoom is remembered.
- The **gear** picks a theme (Auto follows Windows; Light, Sepia, Dark or
  Black), a font, the text size and the line spacing. Markdown and text
  guides follow it; HTML and PDF guides keep their own look.
- Web links open in your usual browser.
- HTML and LaTeX guides have a **-> MD** button in the guide list that
  converts them to Markdown, next to the original (`Setup.html` becomes
  `Setup.md`), so they follow your reading style. It needs
  [pandoc](https://pandoc.org), which Wallflex doesn't include:
  `winget install JohnMacFarlane.Pandoc`. PDFs can't be converted.
- Paste a web address into the guide list's box (Ctrl+K) and press
  Enter to read that page in reader mode: just the article, in your
  reading style, with pictures. Links in it open the same way; **Back**
  and **Open in browser** are at the top, with **Save as guide** to keep
  the page in your Guides folder as Markdown. The **Contents** button in
  the corner menu pins the page's headings as a column in the left
  margin that follows your place (click it again to unpin); point at a
  cut-off title to read it in full, and use the arrows to fold or unfold
  sections with sub-sections (the − and + buttons at the top do all of
  them). Drag the column's right edge to make it wider or narrower. Or just point at the button: the main
  sections fan out around the corner, and pointing at one opens a ring
  for its sub-sections. Click any to jump there.

The reader needs Microsoft Edge WebView2, which comes with Windows 11.
It only uses memory while it's open: closing it quits it, and it opens
again where you left off (the guide or web page and how far down, or
the Claude page).

`[panel]` hides parts you don't want (`cpu`, `network`, `ram`, `ssd`,
or `gpus = [1]` for only the first GPU); by default everything this PC
has is shown. `[network] seconds` sets how much history the network
graph shows (30 by default, 10 to 300), and `max_mbps` sets your
internet speed so the graph turns red when it's maxed out.

`style = "crt"` in `[panel]` (the System panel's **Look** in the
settings app)
shows the panel on an old computer monitor, as tall as the panel needs.
Its power button turns it off and on; it stays off after a restart if you
left it off.
`style = "hologram"` shows it on glowing glass above a projector,
`"jelly"` on a see-through computer, `"brat"` on a lime flat screen,
`"deco"` on an Art Deco one, `"pirate"` on one of ship's timber,
`"west"` on one on wagon wheels and `"beach"` on one of driftwood.

The `cpu`, `network`, `gpus`, `gpu`, `info` and `discord` widgets can be
on glowing glass too: add `style = "hologram"` to the widget, or pick it
under **Look** in the settings app. `"jelly"` and `"brat"` put them on a
screen in shiny plastic, `"deco"` on lacquer edged in brass, `"pirate"`
and `"west"` in a frame of boards and `"beach"` in one of bamboo. These
looks make them 40 units wider and taller.

#### Your own monitors

A monitor is two files in a `Monitors` folder next to `config.toml`, for
example `Monitors\terminal.png` and `Monitors\terminal.toml`, used with
`style = "terminal"`. The **PNG** is the monitor, seen straight on, with
its screen drawn in (dark, as the readings are light). The **TOML** says
what's where, in pixels of the PNG:

```toml
name = "Terminal"               # shown in the settings app
screen = [130, 122, 1080, 304]  # where the panel goes: left, top,
                                # width, height
grows = [230, 290]              # rows of the screen, from and to
power = [1100, 526, 150, 40]    # optional: the power button
page = [880, 526, 150, 40]      # optional: a button that turns it to
                                # the weather and back
lamp = [1068, 546, 6]           # optional: a lamp, drawn unlit in the
                                # PNG; its middle and radius
```

The panel is taller or shorter depending on the PC's parts, so the rows
in `grows` are repeated or left out to fit it. Nothing in them should
change from top to bottom, or the joins show. `power`, `page` and `lamp` must be
below them. If something's wrong with
a monitor, the panel shows without one and `wallflex.log` says why.

### Colours

What a look is made of can have another colour. In the settings app, click
a widget: under its looks are swatches for what it has, and **As designed**
goes back. In the config, add these to a `[[layout.widget]]`:

| Option | What it colours |
| --- | --- |
| `plastic` | The plastic of `"jelly"` and `"brat"`, the CD player and the music player's dock. |
| `wood` | The wood of the vintage, Art Deco, pirate, Wild West and beach looks. |
| `liquid` | The wax in a lava lamp, or the drink in a mug. |
| `light` | The light of a lamp. |

Each is a colour such as `"#3FA9FF"`. `wood` can also be a kind of wood:
`"whitewashed"`, `"maple"`, `"pine"`, `"driftwood"`, `"oak"`, `"teak"`,
`"cherry"`, `"walnut"`, `"mahogany"` or `"ebony"`. What a look doesn't have
is ignored. The TV's and the panel's `plastic` and `wood` go in `[youtube]`
and `[panel]`.

```toml
[[layout.widget]]
kind = "lamp"
style = "jelly"
plastic = "#3FA9FF"
liquid = "#FF5FB8"
```

### Styles of your own

You can make a look for every widget from your own colours: click **Make a
style** on the settings app's **Themes** tab. Someone else's is a folder to
put in `Styles`, next to `config.toml`. [STYLES.md](STYLES.md) has the
details, and says how to add pictures and share one.

## 4. Discord (optional)

The Discord widget shows your call (who's talking, muted, on camera),
recent notifications (click one to open it), a server's voice channels,
and which friends are online. Discord only lets its local connection be
used by an application's owner and testers, so you make your own
application. It's free and takes a few minutes:

1. Go to <https://discord.com/developers/applications> and click
   **New Application**. Any name works.
2. On the **OAuth2** page, copy the **Client ID**, reset and copy the
   **Client Secret**, and under **Redirects** add `http://localhost`.
   Save.
3. Open settings and fill in `[discord]` with the id and secret, then
   add a widget with `kind = "discord"` to a layout.
4. Discord asks you to approve Wallflex the first time. After that it
   signs in by itself.

If the widget says **WRONG DISCORD CLIENT SECRET**, the secret in the
settings isn't this application's. The **Public Key** on the
application's first page is a common mix-up; reset the secret on the
**OAuth2** page and copy that. If you cancel the approval, Wallflex asks
again the next time it starts.

For who's online and the FRIENDS page, also add the application's bot:

1. On the **Bot** page, reset and copy the token into `bot_token`, and
   turn on **Presence Intent** and **Server Members Intent**.
2. On **OAuth2 > URL Generator**, tick `bot`, open the link it makes
   and add the bot to the servers your friends are in. It stays
   invisible and needs no permissions.
3. In Discord, turn on **Settings > Advanced > Developer Mode**, then
   right-click each friend > **Copy User ID** and add the ids to
   `friends`.

Keep the secret and the bot token to yourself: anyone with them can act
as your application. Wallflex only stores them in your settings file
and its sign-in token in `discord-token.json` beside it.

## 5. Uninstall

If you used the setup: **Settings > Apps > Installed apps > Wallflex >
Uninstall**. It closes Wallflex, stops it starting with Windows, and
asks whether to delete your settings (and imported pictures and notes)
too.

If you unzipped it:

1. Tray menu: untick **Start with Windows**, then **Quit Wallflex**.
2. Delete the folder you unzipped and `%APPDATA%\Wallflex`.

## Command line

`wallflex --help` lists everything. The useful ones:

```
wallflex --quit                stop the running copy
wallflex --config other.toml   run with another settings file
wallflex --sensors             print one sensor reading and exit
```
