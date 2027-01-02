# The video player

`src/bin/wallflex-player/`: the optional video player, a fourth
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
Music services (`source::MUSIC`, `isMusic` in `media.js`) are sites
that play nothing until it's picked (`YoutubeUi::is_idle`), and play it
through `Audio` objects that are never put in the page: `media.js` wraps
`play` to find them, and listens on each, since their events never reach
the document. It also keeps the handlers the site gives
`navigator.mediaSession`, which is how next, previous, play and pause work
there without knowing any site's buttons. Their videos don't fill the
screen. Both are done only on those hosts. Spotify's and Apple Music's DRM
(Widevine, PlayReady) loads in WebView2 (2 Jan 2027).
About 320 MB private and 1.2-1.4% CPU while playing (30 Dec 2026).
