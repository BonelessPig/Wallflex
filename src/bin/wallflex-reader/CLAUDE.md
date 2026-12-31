# The guides reader

`src/bin/wallflex-reader/`: the optional guides reader, a third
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
The settings are its other view (`view.rs`, `--settings`): the same
window, but a process, class and lock of their own, with their size and
place in `settings-view.json`. `settings.rs` runs the settings app
attached and shows its page; navigation is held to that one address. Both
wear `reader.json`'s theme and dot, and tell each other when it changes
(`tell_look`, `WM_LOOK`). The settings stay open on losing the focus, a
click on the book raises them if they're covered (`covered`), closing asks
the page first (`ask_close`), and a start without `--at` (the tray) only
raises them (`COPY_SHOW`).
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
