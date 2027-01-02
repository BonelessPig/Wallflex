# The settings app

`src/bin/wallflex-settings/`: the optional settings app, a second
binary using only std + serde_json + toml (no `unsafe`, no Win32).
Started on its own it hands over to the guides reader
(`wallflex-reader --settings`, `open_in_reader`), which starts it again
with `--attached`: it prints its address, has no watchdog, and ends when
its stdin closes, so with the reader however that ends. `--window` and
`--browser` open it apart. The page has the reader's themes (`?theme=`,
`&corner=`; `setUpReader`), its menu dot and `#asker` for questions:
`confirm` and `prompt` would show a browser's box.
`server.rs` serves `ui.html` on `127.0.0.1:<random port>`; API calls
need the token from the page's address (`X-Wallflex-Token`) and a
matching `Host`. It never validates or renders itself: it runs
`wallflex.exe --check`, `--info`, `--check-update`, `--update` and `--preview 1000 <dir> --widget
all --config <draft>` next to it, so it can't disagree with the
app. Saving checks first, refuses if the file's stamp changed since
loading (409), keeps `config.toml.bak` and swaps the file in by
rename. The page heartbeats; the app exits ~4 s after the window
closes (5 min of silence otherwise). Replacing a scene always asks (`replaceScene`): updating the last one by a
click on the way to another once lost a user's setup. The page never says "layout" or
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
keeps the scenes (saved setups, on the **Themes** tab) in `scenes.json` next to the
config (`GET`/`POST /api/scenes`, with a stamp like the config's):
each is a name and TOML of the layouts, backgrounds, `[panel]`, TV
look and graph seconds. It refuses a `[discord]` table, so secrets
never get in. `withScene` in the page lays one over the current
`model`, keeping everything else, and switching saves at once. The same tab's **Themes** (`withTheme`) set every look and the
wallpaper, unsaved until Save. `FIRST_THEMES` are the two from before
there were styles: several looks for a kind (`dress` shares them out) and
a second wallpaper for ultrawides, whose desk "fill" would cut off.
The pictures (`assets/wallpapers/`, drawn
with `render-tv.ps1 <name> wallpapers`) are in this exe only, and
`POST /api/theme/import` copies one into the library when it's used.
A theme's other backgrounds are in `BACKGROUNDS` and `THEMES` (server.rs),
which a test holds together; clicking one while the theme is on changes the
wallpaper only. Each theme has one with shelves or a desk. They have no
ultrawide picture, so what matters stays out of the top and bottom eighth.
The cards show small copies made one at a time (`loadBackThumb`): 32 full
4K pictures would take about 1 GB. In the shelf ones the boards are at 470
and 841 of 1080.
"Make your own theme" there (the page calls a style a theme) makes and edits `Styles\<name>\style.toml`
(`styles.rs`; `POST /api/style/save` and `/open`): the page sends only what
differs from the look it starts from, whatever else is in the file stays,
and `--check` judges it in a scratch folder first. The page lists no looks
itself: they come from `--info` (`looks`, `styles`), which is asked again
after a save.
"Real size" draws
each monitor shrunk by its pitch about its shared edges (from
`--info`'s `mm`), so a span lines up there as on the desk. `window.rs` opens Edge with
`--app=`, else the default browser. The tray's "Open settings"
starts it with `--config` when it sits next to `wallflex.exe`, else
opens the file. Test with `--no-open --config <scratch file>` and
curl (copy the token from its output).

`fetch` goes to `/api` only, but for the weather's place search
(`findPlaces`), which asks Open-Meteo's geocoding straight from the page;
`http.rs`'s content security policy names that one host. `model.weather`
is the PC's, not a scene's.

A widget's colours (`materialFields`, `plastic`, `wood`, `liquid`, `light`)
are offered by what `--info`'s `materials` says its look is made of; a
preview's name then ends in `colorName`, which must equal `Colors::name`.

A widget's impact (`impactBadge`, `impactTip`) is worked out in the page
from `COSTS`, percent of one core per look, which `bench_widgets`
(`src/win32/paint.rs`) prints: run it again after changing how a widget is
drawn or adding a look. It's scaled by pixels drawn. What the box says
about games, covered widgets and monitors mirrors `src/win32/app/pace.rs`
and `cover.rs`; change both. The box is a popover, to be above dialogs.
