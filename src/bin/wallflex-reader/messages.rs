//! What the page and the app say to each other (JSON web messages), and
//! which addresses the reader may open.
//!
//! The page asks: `{"type": "ready" | "list" | "close" | "folder"}`,
//! `{"type": "open", "path": NAME}`, `{"type": "pin", "side": "left" |
//! "right"}`, `{"type": "move", "at": [X, Y]}`, `{"type": "style",
//! "style": STYLE}`, `{"type": "corner", "corner": NAME}` or
//! `{"type": "convert", "path": NAME}` (HTML or LaTeX to Markdown with
//! pandoc) or `{"type": "web", "url": ADDRESS}` (fetch a web page for
//! reader mode), `{"type": "place", "url": ADDRESS | null, "scroll": N}`
//! (where it is, to open there next time) or the Claude page's
//! `{"type": "claude", "go": "new" | "chats" | "projects" | "artifacts" |
//! "last"}`, `{"type": "claudeview", "rect":
//! [L, T, R, B], "show": BOOL, "holes": [[L, T, R, B, ROUND], ...]}`,
//! `{"type": "claudestyle", "css": CSS,
//! "mode": "light" | "dark"}` and `{"type": "claudeoff"}`. The app
//! answers with `list` (the guides, the last one shown, whether it's
//! pinned and to which side, the style, the menu dot's corner and where
//! to `resume`),
//! `show` (a guide: a reading page as `html`, a file to load as `url`,
//! or an `error`), `converted` (the new guide's `path`, or an `error`),
//! `web` (the page's `html` and final `url`, with the reading page's
//! `template`, or an `error`), `back` (a web page's back link was
//! followed), `pinned` and `escape` (Esc was pressed).
//!
//! The settings page (`ui.html` of `wallflex-settings`) uses the few of
//! these in [`Request::is_for_settings`]. It's answered with `view` (the
//! style, the dot's corner and whether it's pinned), and asked to close
//! with `closing`, since it may have unsaved changes to ask about first.

use std::path::Path;

use serde::Deserialize;
use serde_json::json;

use crate::claude::{Hole, Mode, Section};
use crate::convert;
use crate::corner::Corner;
use crate::guides::{self, Kind};
use crate::place::Edge;
use crate::saved::{SCROLL_FULL, Saved};
use crate::style::Style;
use crate::web;

/// Something the page asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// The page has loaded and wants the guides.
    Ready,
    /// List the guides again.
    List,
    /// Show this guide.
    Open(String),
    /// Dock against this side, or float again if already docked there.
    Pin(Edge),
    /// Close the reader.
    Close,
    /// Open the guides folder in Explorer.
    Folder,
    /// The menu dot is being dragged: move the floating window with the
    /// mouse. It was pressed at this point in the page, in device pixels.
    Move((i32, i32)),
    /// Use and remember this reading style (not yet checked).
    Style(Style),
    /// Remember that the menu dot sits in this corner.
    Corner(Corner),
    /// Convert this HTML or LaTeX guide to Markdown with pandoc.
    Convert(String),
    /// Fetch this web address for reader mode (not yet checked).
    Web(String),
    /// Pin the contents list in the margin (or unpin it).
    Contents(bool),
    /// Remember the pinned contents column's width (0 for the usual).
    Rail(u32),
    /// Save this Markdown as a new guide named after this title.
    Save(String, String),
    /// Show this part of claude.ai (starting its view if needed).
    Claude(Section),
    /// Place the Claude view at this rectangle (left, top, right,
    /// bottom, in device pixels of the page), show or hide it, and cut
    /// these holes in it for the page's menu and panels.
    ClaudeView([i32; 4], bool, Vec<Hole>),
    /// Leave Claude: close its view.
    ClaudeOff,
    /// Where the page is: the web page shown in reader mode (`None` for
    /// a guide) and how far down, in [`crate::saved::SCROLL_FULL`]ths.
    Place(Option<String>, u32),
    /// Style claude.ai with this stylesheet (not yet checked) and mode.
    ClaudeStyle(String, Mode),
}

impl Request {
    /// Whether the settings page may ask for this: only what the window
    /// itself does, nothing about guides, the web or Claude.
    pub fn is_for_settings(&self) -> bool {
        matches!(
            self,
            Self::Ready
                | Self::Close
                | Self::Folder
                | Self::Move(_)
                | Self::Style(_)
                | Self::Corner(_)
        )
    }
}

/// A request as the page sends it.
#[derive(Deserialize)]
struct RawRequest {
    /// What it asks for.
    #[serde(rename = "type")]
    kind: String,
    /// The guide, for `open`.
    path: Option<String>,
    /// The reading style, for `style`.
    style: Option<Style>,
    /// The side, for `pin`.
    side: Option<Edge>,
    /// The menu dot's corner, for `corner`.
    corner: Option<Corner>,
    /// A width in page pixels, for `rail`.
    width: Option<u32>,
    /// Whether to turn something on, for `contents`.
    on: Option<bool>,
    /// The page's title, for `save`.
    title: Option<String>,
    /// The Markdown to save, for `save`.
    text: Option<String>,
    /// The address, for `web` and `place`.
    url: Option<String>,
    /// How far down the page is scrolled, for `place`.
    scroll: Option<u32>,
    /// Where the page was pressed, for `move`.
    at: Option<(i32, i32)>,
    /// A part of Claude's sidebar, for `claude`.
    go: Option<Section>,
    /// The Claude view's rectangle, for `claudeview`.
    rect: Option<[i32; 4]>,
    /// Whether the Claude view shows, for `claudeview`.
    show: Option<bool>,
    /// Where the page's menu and panels are over it, for `claudeview`.
    holes: Option<Vec<Hole>>,
    /// The stylesheet, for `claudestyle`.
    css: Option<String>,
    /// Claude's light or dark look, for `claudestyle`.
    mode: Option<Mode>,
}

/// Reads a request from the page's JSON; `None` if it isn't one.
pub fn parse_request(json: &str) -> Option<Request> {
    let raw: RawRequest = serde_json::from_str(json).ok()?;
    Some(match raw.kind.as_str() {
        "ready" => Request::Ready,
        "list" => Request::List,
        "open" => Request::Open(raw.path?),
        "pin" => Request::Pin(raw.side?),
        "close" => Request::Close,
        "folder" => Request::Folder,
        "move" => Request::Move(raw.at?),
        "style" => Request::Style(raw.style?),
        "corner" => Request::Corner(raw.corner?),
        "convert" => Request::Convert(raw.path?),
        "web" => Request::Web(raw.url?),
        "save" => Request::Save(raw.title?, raw.text?),
        "contents" => Request::Contents(raw.on?),
        "rail" => Request::Rail(raw.width?),
        "claude" => Request::Claude(raw.go?),
        "claudeview" => Request::ClaudeView(
            raw.rect?,
            raw.show?,
            raw.holes.unwrap_or_default(),
        ),
        "claudeoff" => Request::ClaudeOff,
        "claudestyle" => Request::ClaudeStyle(raw.css?, raw.mode?),
        "place" => Request::Place(raw.url, raw.scroll?.min(SCROLL_FULL)),
        _ => return None,
    })
}

/// The `list` answer: every guide in `folder`, the one to show first
/// (the last one shown if it's still there, else the first), whether
/// the reader is pinned (and to which side), the reading style, the
/// corner the menu dot sits in, and where it was when it last closed
/// (`resume`: on Claude, or on a web page, and how far down).
pub fn list(folder: &Path, saved: &Saved) -> String {
    let names = guides::list(folder);
    let start = saved
        .last
        .as_deref()
        .filter(|last| names.iter().any(|n| n == last))
        .or(names.first().map(String::as_str));
    let entries: Vec<_> = names
        .iter()
        .map(|name| {
            json!({
                "path": name,
                "title": guides::title(name),
                "folder": guides::folder_of(name),
                "kind": guides::kind(name).map(Kind::name),
                "convertible": guides::kind(name)
                    .is_some_and(convert::can_convert),
            })
        })
        .collect();
    json!({
        "type": "list",
        "guides": entries,
        "start": start,
        "pinned": saved.pinned,
        "side": saved.side,
        "style": saved.style,
        "corner": saved.corner,
        "contents": saved.contents,
        "rail": saved.rail,
        "where": folder.display().to_string(),
        "resume": {
            "claude": saved.claude.is_some(),
            "web": saved.web,
            "scroll": saved.scroll,
        },
    })
    .to_string()
}

/// The settings page's `view`: the style, the menu dot's corner and
/// whether the window is pinned.
pub fn view(saved: &Saved) -> String {
    json!({
        "type": "view",
        "style": saved.style,
        "corner": saved.corner,
        "pinned": saved.pinned,
    })
    .to_string()
}

/// Asks the settings page to close: it answers `close`, unless there are
/// unsaved changes and the user would rather keep editing.
pub fn closing() -> String {
    json!({ "type": "closing" }).to_string()
}

/// The `show` answer for guide `name` in `folder`, and whether it worked
/// (so the app can remember it).
pub fn show(folder: &Path, name: &str) -> (String, bool) {
    let title = guides::title(name);
    let answer = |field: &str, value: String| {
        let mut message = json!({
            "type": "show",
            "path": name,
            "title": title,
        });
        if let Some(object) = message.as_object_mut() {
            object.insert(field.to_owned(), value.into());
        }
        message.to_string()
    };
    let Some((path, kind)) = guides::resolve(folder, name)
        .and_then(|path| Some((path, guides::kind(name)?)))
    else {
        return (answer("error", "That isn't a guide.".to_owned()), false);
    };
    if !kind.is_rendered() {
        if !path.is_file() {
            return (answer("error", missing(name)), false);
        }
        return (answer("url", guides::url(name)), true);
    }
    match read_text(&path) {
        Ok(text) => (answer("html", guides::render(kind, name, &text)), true),
        Err(error) => (answer("error", error), false),
    }
}

/// The `converted` answer for converting guide `name` in `folder` with
/// pandoc (found in `dirs`): the new guide's name, or an `error`.
pub fn converted(
    folder: &Path,
    name: &str,
    dirs: &[std::path::PathBuf],
) -> String {
    match convert::convert_guide(folder, name, dirs) {
        Ok(new) => json!({ "type": "converted", "path": new }),
        Err(error) => json!({ "type": "converted", "error": error }),
    }
    .to_string()
}

/// The `converted` answer for a conversion that couldn't start.
pub fn conversion_failed(error: &str) -> String {
    json!({ "type": "converted", "error": error }).to_string()
}

/// The `web` answer for fetching `url`: the page and the template to
/// put it in, or an `error`.
pub fn web(url: &str, fetched: Result<web::Page, String>) -> String {
    match fetched {
        Ok(page) => json!({
            "type": "web",
            "url": page.url,
            "html": page.html,
            "template": guides::web_template(),
        }),
        Err(error) => json!({ "type": "web", "url": url, "error": error }),
    }
    .to_string()
}

/// The `saved` answer for saving a web page as a guide in `folder`: the
/// new guide's name, or an `error`.
pub fn saved(folder: &Path, title: &str, markdown: &str) -> String {
    match web::save_guide(folder, title, markdown) {
        Ok(name) => json!({ "type": "saved", "path": name }),
        Err(error) => json!({ "type": "saved", "error": error }),
    }
    .to_string()
}

/// Tells the page a web page's save link was followed.
pub fn save() -> String {
    json!({ "type": "save" }).to_string()
}

/// Tells the page a web page's back link was followed.
pub fn back() -> String {
    json!({ "type": "back" }).to_string()
}

/// Tells the page Esc was pressed (it closes its guide list, or asks to
/// close the window).
pub fn escape() -> String {
    json!({ "type": "escape" }).to_string()
}

/// The `pinned` answer: whether it's docked, and the side it docks to.
pub fn pinned(pinned: bool, side: Option<Edge>) -> String {
    json!({ "type": "pinned", "pinned": pinned, "side": side }).to_string()
}

/// Says a guide has gone.
fn missing(name: &str) -> String {
    format!("{name} isn't in the Guides folder any more.")
}

/// A Markdown or text file's contents (UTF-8, without a byte order
/// mark; bad bytes become U+FFFD), or why it can't be shown.
fn read_text(path: &Path) -> Result<String, String> {
    let shown = path.display();
    let size = std::fs::metadata(path)
        .map_err(|_| format!("{shown} isn't there any more."))?
        .len();
    if size > guides::MAX_TEXT_BYTES {
        return Err(format!(
            "{shown} is too big to show (over {} MB).",
            guides::MAX_TEXT_MB
        ));
    }
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Can't read {shown}: {error}"))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

/// What to do with an address the reader is about to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Navigation {
    /// Let it load.
    Allow,
    /// Stop it and show this guide instead.
    Guide(String),
    /// Stop it and open it in the default browser (or mail app).
    External(String),
    /// Stop it and show this web address in reader mode.
    Read(String),
    /// Stop it and go back to the web page before.
    Back,
    /// Stop it and save the web page shown as a guide.
    Save,
    /// Stop it.
    Block,
}

/// Decides about `uri`, about to open in the whole page (`top`) or in
/// the guide's frame. The page itself is the app's (`about:`/`data:`);
/// Markdown and text guides are shown through the app; HTML, PDF and
/// other files from the guides folder load in the frame; web and mail
/// links go to their usual apps.
pub fn judge(uri: &str, top: bool) -> Navigation {
    let lower = uri.to_ascii_lowercase();
    if lower.starts_with("about:") || (top && lower.starts_with("data:")) {
        return Navigation::Allow;
    }
    if let Some(name) = guides::name_from_url(uri) {
        return match guides::kind(&name) {
            Some(kind) if top || kind.is_rendered() => Navigation::Guide(name),
            None if top => Navigation::Block,
            // HTML, PDF and their pictures load in the frame.
            Some(_) | None => Navigation::Allow,
        };
    }
    if lower.starts_with("https://read.wallflex/") {
        return if web::is_back(uri) {
            Navigation::Back
        } else if web::is_save(uri) {
            Navigation::Save
        } else {
            web::read_target(uri).map_or(Navigation::Block, Navigation::Read)
        };
    }
    let external = ["https:", "http:", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme));
    if external {
        Navigation::External(uri.to_owned())
    } else {
        Navigation::Block
    }
}

#[cfg(test)]
mod tests {
    use super::{Navigation, Request, converted, judge, parse_request, show};
    use crate::corner::Corner;
    use crate::place::Edge;

    #[test]
    fn settings_only_work_the_window() {
        assert!(Request::Close.is_for_settings());
        assert!(Request::Move((1, 2)).is_for_settings());
        assert!(!Request::Open("a.md".to_owned()).is_for_settings());
        assert!(!Request::ClaudeOff.is_for_settings());
    }

    #[test]
    fn reads_claude_requests() {
        use crate::claude::{Mode, Section};
        assert_eq!(
            parse_request(r#"{"type":"claude","go":"chats"}"#),
            Some(Request::Claude(Section::Chats))
        );
        assert_eq!(parse_request(r#"{"type":"claude","go":"x"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"claude","go":"last"}"#),
            Some(Request::Claude(Section::Last))
        );
        assert_eq!(
            parse_request(
                r#"{"type":"claudeview","rect":[1,2,3,4],"show":true}"#
            ),
            Some(Request::ClaudeView([1, 2, 3, 4], true, Vec::new()))
        );
        assert_eq!(
            parse_request(
                r#"{"type":"claudeview","rect":[0,0,9,9],"show":true,
                "holes":[[1,2,3,4,5]]}"#
            ),
            Some(Request::ClaudeView(
                [0, 0, 9, 9],
                true,
                vec![[1, 2, 3, 4, 5]]
            ))
        );
        assert_eq!(
            parse_request(r#"{"type":"claudeoff"}"#),
            Some(Request::ClaudeOff)
        );
        assert_eq!(
            parse_request(
                r#"{"type":"claudestyle","css":"a{}","mode":"dark"}"#
            ),
            Some(Request::ClaudeStyle("a{}".to_owned(), Mode::Dark))
        );
    }

    #[test]
    fn reads_requests() {
        assert_eq!(parse_request(r#"{"type":"ready"}"#), Some(Request::Ready));
        assert_eq!(
            parse_request(r#"{"type":"open","path":"a.md"}"#),
            Some(Request::Open("a.md".to_owned()))
        );
        assert_eq!(parse_request(r#"{"type":"open"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"pin","side":"right"}"#),
            Some(Request::Pin(Edge::Right))
        );
        assert_eq!(parse_request(r#"{"type":"pin"}"#), None);
        assert_eq!(parse_request(r#"{"type":"pin","side":"up"}"#), None);
        let style = r#"{"type":"style","style":{"theme":"dark","size":18}}"#;
        let Some(Request::Style(style)) = parse_request(style) else {
            panic!("not a style");
        };
        assert_eq!((style.theme.as_str(), style.size), ("dark", 18));
        assert_eq!(style.font, "segoe");
        assert_eq!(
            parse_request(r#"{"type":"move","at":[14,-3]}"#),
            Some(Request::Move((14, -3)))
        );
        assert_eq!(parse_request(r#"{"type":"move"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"corner","corner":"bottom-left"}"#),
            Some(Request::Corner(Corner::BottomLeft))
        );
        assert_eq!(parse_request(r#"{"type":"corner","corner":"mid"}"#), None);
        assert_eq!(parse_request(r#"{"type":"corner"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"convert","path":"a.html"}"#),
            Some(Request::Convert("a.html".to_owned()))
        );
        assert_eq!(parse_request(r#"{"type":"convert"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"web","url":"a.org"}"#),
            Some(Request::Web("a.org".to_owned()))
        );
        assert_eq!(parse_request(r#"{"type":"web"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"save","title":"T","text":"x"}"#),
            Some(Request::Save("T".to_owned(), "x".to_owned()))
        );
        assert_eq!(parse_request(r#"{"type":"save","title":"T"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"contents","on":true}"#),
            Some(Request::Contents(true))
        );
        assert_eq!(parse_request(r#"{"type":"contents"}"#), None);
        assert_eq!(
            parse_request(r#"{"type":"rail","width":240}"#),
            Some(Request::Rail(240))
        );
        assert_eq!(parse_request(r#"{"type":"rail","width":-3}"#), None);
        assert_eq!(
            parse_request(
                r#"{"type":"place","url":"https://a.org/","scroll":5}"#
            ),
            Some(Request::Place(Some("https://a.org/".to_owned()), 5))
        );
        assert_eq!(
            parse_request(r#"{"type":"place","url":null,"scroll":99999}"#),
            Some(Request::Place(None, crate::saved::SCROLL_FULL))
        );
        assert_eq!(parse_request(r#"{"type":"place"}"#), None);
        assert_eq!(parse_request(r#"{"type":"rm"}"#), None);
        assert_eq!(parse_request("nope"), None);
    }

    #[test]
    fn judges_addresses() {
        let guide = |n: &str| Navigation::Guide(n.to_owned());
        assert_eq!(judge("about:srcdoc", false), Navigation::Allow);
        assert_eq!(judge("data:text/html,x", true), Navigation::Allow);
        assert_eq!(judge("data:text/html,x", false), Navigation::Block);
        assert_eq!(
            judge("https://guides.wallflex/a%20b.md", false),
            guide("a b.md")
        );
        assert_eq!(
            judge("https://guides.wallflex/x.pdf", false),
            Navigation::Allow
        );
        assert_eq!(
            judge("https://guides.wallflex/x.pdf", true),
            guide("x.pdf")
        );
        assert_eq!(
            judge("https://guides.wallflex/p.png", false),
            Navigation::Allow
        );
        assert_eq!(
            judge("https://guides.wallflex/p.png", true),
            Navigation::Block
        );
        assert_eq!(
            judge("https://example.com/", false),
            Navigation::External("https://example.com/".to_owned())
        );
        assert_eq!(
            judge("https://read.wallflex/?u=https%3A%2F%2Fa.org%2F", false),
            Navigation::Read("https://a.org/".to_owned())
        );
        assert_eq!(
            judge("https://read.wallflex/?back", false),
            Navigation::Back
        );
        assert_eq!(
            judge("https://read.wallflex/?u=nope", false),
            Navigation::Block
        );
        assert_eq!(judge("file:///C:/x", false), Navigation::Block);
        assert_eq!(judge("javascript:alert(1)", true), Navigation::Block);
    }

    #[test]
    fn refuses_names_outside_the_folder() {
        let (answer, ok) = show(std::path::Path::new(r"C:\g"), "../x.md");
        assert!(!ok);
        assert!(answer.contains("\"error\""));
    }

    #[test]
    fn refuses_to_convert_outside_the_folder() {
        let answer = converted(std::path::Path::new(r"C:\g"), "../x.html", &[]);
        assert!(answer.contains("\"error\""));
        assert!(!answer.contains("\"path\""));
    }
}
