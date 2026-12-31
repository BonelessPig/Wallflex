//! The `WebView2` control filling the player's window. It shows one tiny
//! page of our own holding an embedded player, or a website as it is,
//! and passes the pointer on to it. `media.js` runs in every page: it
//! sets the volume, and has a website's video fill the control.
//!
//! The page has an address of its own (answered from memory) because
//! `YouTube` refuses to play in a page that sends no `Referer`.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2_8,
    ICoreWebView2_19, ICoreWebView2Controller, ICoreWebView2Controller3,
    ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
    ICoreWebView2NavigationStartingEventHandler,
    ICoreWebView2PermissionRequestedEventArgs,
    ICoreWebView2PermissionRequestedEventArgs3,
};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CallDevToolsProtocolMethodCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, SourceChangedEventHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::{E_OUTOFMEMORY, E_POINTER, HWND, RECT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

use crate::logo::{Card, Logo, Part};
use crate::outline;
use crate::player::{Beat, CAMERA, Report, Role, Shape, VOLUME_MAX};

/// The page's address. Only this program ever sees it, apart from
/// the embedded player, which gets the host as the page the video is on.
const PAGE: &str = "https://player.wallflex/";
/// The start of the address of every embedded player: these fill a page
/// of the video player's own. Any other address is opened as it is.
const EMBEDS: [&str; 3] = [
    "https://www.youtube-nocookie.com/embed/",
    "https://player.twitch.tv/?",
    "https://player.kick.com/",
];
/// The page that shows this PC's camera, at [`CAMERA`].
const CAMERA_PAGE: &str = include_str!("../camera.html");
/// Runs in every page and frame, first.
const MEDIA_SCRIPT: &str = include_str!("../media.js");
/// Our own page's style and script. Twitch won't start in a small player,
/// so an embedded player is laid out at least this many page pixels wide,
/// then shrunk to fit.
const PAGE_HEAD: &str = "<!doctype html><meta charset=\"utf-8\">\
    <title>Wallflex</title><style>html,body{margin:0;height:100%;\
    background:#000;overflow:hidden}iframe{display:block;border:0;\
    transform-origin:0 0}</style><script>function fit(){\
    const f=document.querySelector('iframe');\
    const s=Math.min(1,innerWidth/560);\
    f.style.width=innerWidth/s+'px';f.style.height=innerHeight/s+'px';\
    f.style.transform=s<1?`scale(${s})`:'none'}\
    addEventListener('resize',fit);\
    addEventListener('DOMContentLoaded',fit)</script>";
/// How wide a website is laid out, in page pixels: enough for its
/// desktop version.
const SITE_WIDTH: f64 = 1280.0;
/// `YouTube`'s website works narrower, which makes it bigger: titles in
/// its results should be readable from a chair.
const YOUTUBE_WIDTH: f64 = 760.0;
/// The start of its pages' addresses.
const YOUTUBE: &str = "https://www.youtube.com/";
/// How far one notch of the wheel scrolls a page, in pixels at normal
/// zoom.
const NOTCH_SCROLL: f64 = 100.0;
/// Smallest zoom the browser allows.
const ZOOM_MIN: f64 = 0.25;
/// HTTP's "found it".
const HTTP_OK: i32 = 200;
/// The user already clicked play, on the widget; the browser doesn't
/// know that, so it's told not to wait for a click of its own.
const BROWSER_ARGUMENTS: &str = "--autoplay-policy=no-user-gesture-required";

/// How long a new channel's logo shows before it fades.
const CARD_HOLD: Duration = Duration::from_millis(1_200);
/// The least it shows on the channel's own page, however long that took
/// to load.
const CARD_HOLD_MIN: Duration = Duration::from_millis(600);
/// How long it stays on the page before, if the channel's never comes.
const CARD_HOLD_MAX: Duration = Duration::from_secs(6);
/// A page that loads this long after the change, or [`CARD_HOLD`] after
/// the channel's own, was opened from there and doesn't show it.
const CARD_LIMIT: Duration = Duration::from_secs(10);

/// The size a shape's outline is worked out at; it's used as shares of
/// the page, which is about this shape.
const OUTLINE_SIZE: (f64, f64) = (1600.0, 900.0);

/// A new channel's logo, for the channel's page to show once it loads.
struct WaitingCard {
    /// What to show.
    card: Card,
    /// When the channel was changed.
    changed: Instant,
    /// When its page first asked; some go on to another page at once.
    asked: Option<Instant>,
}

/// The control and its browser.
pub struct WebView {
    /// Sizes and closes the control.
    controller: ICoreWebView2Controller,
    /// The browser inside.
    webview: ICoreWebView2,
    /// The page as it's served, for the video playing now.
    page: Rc<RefCell<String>>,
    /// The shape the video is cut to.
    shape: Cell<Shape>,
    /// The volume, in percent.
    volume: Rc<Cell<u8>>,
    /// What it does while the TVs show the same.
    role: Rc<Cell<Role>>,
    /// A website is open rather than our own page.
    on_site: Rc<Cell<bool>>,
    /// The page that shows the PC's camera is open, so it may.
    on_camera: Rc<Cell<bool>>,
    /// How wide the website is laid out, in page pixels.
    site_width: Cell<f64>,
    /// The channel last changed to.
    card: Rc<RefCell<Option<WaitingCard>>>,
}

impl WebView {
    /// Creates the control in `parent`, keeping the browser's data in
    /// `data_dir`.
    ///
    /// # Errors
    ///
    /// Why `WebView2` couldn't start (most likely it isn't installed).
    pub fn create(parent: HWND, data_dir: &Path) -> Result<Self, String> {
        let environment = environment(data_dir)?;
        let controller = controller(&environment, parent)?;
        let set_up = || {
            // SAFETY: COM calls on live interfaces, on the thread that
            // made them.
            unsafe {
                // The window is hidden and tiny until it's placed.
                controller.SetIsVisible(false)?;
                let webview = controller.CoreWebView2()?;
                let settings = webview.Settings()?;
                settings.SetIsStatusBarEnabled(false)?;
                settings.SetAreDefaultContextMenusEnabled(false)?;
                settings.SetAreDevToolsEnabled(cfg!(debug_assertions))?;
                Ok(webview)
            }
        };
        let webview = set_up().map_err(|e| describe(&e))?;
        let view = Self {
            controller,
            webview,
            page: Rc::default(),
            shape: Cell::default(),
            volume: Rc::new(Cell::new(VOLUME_MAX)),
            role: Rc::default(),
            on_site: Rc::default(),
            on_camera: Rc::default(),
            site_width: Cell::new(SITE_WIDTH),
            card: Rc::default(),
        };
        view.listen(&environment).map_err(|e| describe(&e))?;
        view.listen_to_pages().map_err(|e| describe(&e))?;
        Ok(view)
    }

    /// Hooks up the browser's events: serves the page, keeps the browser
    /// on it, passes links on to Wallflex and refuses permissions
    /// (nobody could see the question), but for the camera on its page.
    fn listen(
        &self,
        environment: &ICoreWebView2Environment,
    ) -> windows::core::Result<()> {
        let environment = environment.clone();
        let page = Rc::clone(&self.page);
        let on_site = Rc::clone(&self.on_site);
        let on_camera = Rc::clone(&self.on_camera);
        let mut token = 0_i64;
        // SAFETY: COM calls on live interfaces; `token` is a valid place
        // for each call to write. The handlers live as long as the
        // control, which drops them when it closes.
        unsafe {
            self.webview.AddWebResourceRequestedFilter(
                &HSTRING::from(format!("{PAGE}*")),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            )?;
            self.webview.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(
                    move |_, args| {
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let body = page.borrow();
                        let stream = SHCreateMemStream(Some(body.as_bytes()))
                            .ok_or(E_OUTOFMEMORY)?;
                        let response = environment.CreateWebResourceResponse(
                            &stream,
                            HTTP_OK,
                            w!("OK"),
                            w!("Content-Type: text/html; charset=utf-8"),
                        )?;
                        args.SetResponse(&response)
                    },
                )),
                &raw mut token,
            )?;
            self.webview.add_NavigationStarting(
                &navigation_handler(move |uri| {
                    uri == PAGE
                        || uri == CAMERA
                        || (on_site.get() && uri.starts_with("https://"))
                }),
                &raw mut token,
            )?;
            self.webview.add_FrameNavigationStarting(
                &navigation_handler(|uri| {
                    uri.starts_with("https://") || uri.starts_with("about:")
                }),
                &raw mut token,
            )?;
            self.webview.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    let Some(args) = args else {
                        return Ok(());
                    };
                    args.SetHandled(true)?;
                    let mut uri = PWSTR::null();
                    args.Uri(&raw mut uri)?;
                    // Wallflex decides, as it keeps what's on.
                    println!("{}", Report::Link(take_pwstr(uri)));
                    Ok(())
                })),
                &raw mut token,
            )?;
            self.webview.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(
                    move |_, args| match args {
                        Some(args) => answer(&args, on_camera.get()),
                        None => Ok(()),
                    },
                )),
                &raw mut token,
            )
        }
    }

    /// Runs `media.js` in every page, answers what it asks for and
    /// tells Wallflex where a website goes.
    fn listen_to_pages(&self) -> windows::core::Result<()> {
        let on_site = Rc::clone(&self.on_site);
        let volume = Rc::clone(&self.volume);
        let role = Rc::clone(&self.role);
        let card = Rc::clone(&self.card);
        let mut token = 0_i64;
        // SAFETY: COM calls on live interfaces; the strings outlive them
        // and `token` is a valid place to write. The handlers live as
        // long as the control. `take_pwstr` frees the message, which is
        // ours to free.
        unsafe {
            self.webview.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(
                    move |webview, _| {
                        let Some(webview) = webview.filter(|_| on_site.get())
                        else {
                            return Ok(());
                        };
                        let mut uri = PWSTR::null();
                        webview.Source(&raw mut uri)?;
                        println!("{}", Report::At(take_pwstr(uri)));
                        Ok(())
                    },
                )),
                &raw mut token,
            )?;
            self.webview.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(MEDIA_SCRIPT),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(
                    Box::new(|_, _| Ok(())),
                ),
            )?;
            self.webview.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(
                    move |webview, args| {
                        let (Some(webview), Some(args)) = (webview, args)
                        else {
                            return Ok(());
                        };
                        let mut message = PWSTR::null();
                        args.TryGetWebMessageAsString(&raw mut message)?;
                        match take_pwstr(message).as_str() {
                            "volume" => {
                                post_volume(&webview, volume.get(), role.get());
                            }
                            "fill" => dev_tools(
                                &webview,
                                "Runtime.evaluate",
                                "{\"expression\":\"window.wallflexFill?.()\",\
                                 \"userGesture\":true}",
                            ),
                            "card" => {
                                let mut card = card.borrow_mut();
                                let script =
                                    card.as_mut().and_then(WaitingCard::script);
                                if let Some(script) = script {
                                    run_script(&webview, &script);
                                }
                            }
                            "search" => println!("{}", Report::Search),
                            other => {
                                // Any page can send these: only pass on
                                // what is one.
                                match other.parse() {
                                    Ok(Report::Volume(percent)) => {
                                        volume.set(percent);
                                        println!("{}", Report::Volume(percent));
                                    }
                                    Ok(
                                        report @ (Report::Track(_)
                                        | Report::Beat(_)
                                        | Report::Advert(_)),
                                    ) => {
                                        println!("{report}");
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Ok(())
                    },
                )),
                &raw mut token,
            )
        }
    }

    /// Shows the player or website at `url`, which has been checked to
    /// hold nothing that means something in HTML but `&`.
    pub fn play(&self, url: &str) {
        let embed = EMBEDS.iter().any(|start| url.starts_with(start));
        let camera = url == CAMERA;
        self.on_site.set(!embed && !camera);
        self.on_camera.set(camera);
        self.site_width.set(if url.starts_with(YOUTUBE) {
            YOUTUBE_WIDTH
        } else {
            SITE_WIDTH
        });
        self.set_zoom();
        if embed {
            let url = url.replace('&', "&amp;");
            let clip = clip_path(self.shape.get());
            *self.page.borrow_mut() = format!(
                "{PAGE_HEAD}<iframe src=\"{url}\" style=\"clip-path:{clip}\" \
                 allow=\"autoplay; encrypted-media\" \
                 referrerpolicy=\"strict-origin-when-cross-origin\">\
                 </iframe>"
            );
        } else if camera {
            let clip = clip_path(self.shape.get());
            *self.page.borrow_mut() =
                format!("{CAMERA_PAGE}<style>main{{clip-path:{clip}}}</style>");
        }
        let address = if embed { PAGE } else { url };
        // SAFETY: COM call on a live interface; the string outlives it.
        let result = unsafe { self.webview.Navigate(&HSTRING::from(address)) };
        if let Err(error) = result {
            println!("can't show the video: {}", describe(&error));
        }
    }

    /// Covers the screen with a new channel's logo: what's on now, until
    /// it's gone, then the channel's own page for a moment.
    pub fn show_card(&self, card: &Card) {
        *self.card.borrow_mut() = Some(WaitingCard {
            card: card.clone(),
            changed: Instant::now(),
            asked: None,
        });
        run_script(&self.webview, &card_script(card, CARD_HOLD_MAX));
    }

    /// Goes back to the page before, out of full screen first.
    pub fn back(&self) {
        let script = w!("(async()=>{if(document.fullscreenElement)\
             await document.exitFullscreen();history.back()})()");
        // SAFETY: COM call on a live interface with constant text. If it
        // fails, nothing happens and it can be clicked again.
        let _ = unsafe { self.webview.ExecuteScript(script, None) };
    }

    /// Has `media.js` do `name` to what's on, `by` as much.
    pub fn control(&self, name: &str, by: i32) {
        let message = HSTRING::from(format!(
            "{{\"wallflexControl\":{{\"name\":\"{name}\",\"by\":{by}}}}}"
        ));
        // SAFETY: COM call on a live interface; the string outlives it.
        // If it fails, nothing happens and it can be clicked again.
        let _ = unsafe { self.webview.PostWebMessageAsJson(&message) };
    }

    /// Sets how loud everything plays, in percent.
    pub fn set_volume(&self, percent: u8) {
        self.volume.set(percent);
        post_volume(&self.webview, percent, self.role.get());
    }

    /// Has it lead other players, follow one, or neither. One that follows
    /// is silent, whatever its page does.
    pub fn set_role(&self, role: Role) {
        self.role.set(role);
        let muted = role == Role::Follow;
        // SAFETY: COM calls on a live interface; a plain value.
        let done = self
            .webview
            .cast::<ICoreWebView2_8>()
            .and_then(|webview| unsafe { webview.SetIsMuted(muted) });
        if let Err(error) = done {
            println!("can't mute: {error}");
        }
        post_volume(&self.webview, self.volume.get(), role);
    }

    /// Has the page be where the player it follows is.
    pub fn follow(&self, beat: Beat) {
        let Beat { playing, at, rate } = beat;
        let at = at.map_or_else(|| "null".to_owned(), |at| at.to_string());
        let message = HSTRING::from(format!(
            "{{\"wallflexFollow\":{{\"playing\":{playing},\"at\":{at},\
             \"rate\":{rate}}}}}"
        ));
        // SAFETY: COM call on a live interface; the string outlives it.
        // If it fails, the next one comes in a second.
        let _ = unsafe { self.webview.PostWebMessageAsJson(&message) };
    }

    /// Zooms a website out so it's laid out for a desktop, however small
    /// the control is. Our own page is shown as it is.
    fn set_zoom(&self) {
        let mut area = RECT::default();
        // SAFETY: COM call on a live interface; `area` is a valid place
        // to write. If it fails, `area` stays empty.
        let _ = unsafe { self.controller.Bounds(&raw mut area) };
        let width = f64::from(area.right.saturating_sub(area.left));
        let zoom = if self.on_site.get() && width > 0.0 {
            (width / self.scale() / self.site_width.get()).clamp(ZOOM_MIN, 1.0)
        } else {
            1.0
        };
        // SAFETY: as above. If it fails, the page only looks too big.
        let _ = unsafe { self.controller.SetZoomFactor(zoom) };
    }

    /// Cuts the video to `shape`, with smooth edges against black.
    pub fn set_shape(&self, shape: Shape) {
        if self.shape.replace(shape) == shape {
            return;
        }
        let script = format!(
            "document.querySelector('iframe,main')?.style\
             .setProperty('clip-path', '{}')",
            clip_path(shape)
        );
        // SAFETY: COM call on a live interface; the string outlives it.
        // If it fails, the video's edge is only a little rough.
        let _ =
            unsafe { self.webview.ExecuteScript(&HSTRING::from(script), None) };
    }

    /// Shows the browser, once its window shows, or has it draw nothing,
    /// decode no pictures and give back memory while it can't be seen.
    /// The sound plays on.
    pub fn set_visible(&self, visible: bool) {
        let level = if visible {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        };
        // SAFETY: COM calls on live interfaces. If showing fails, the
        // next time the window is placed tries again; an old browser
        // without memory levels just keeps its memory.
        let _ = unsafe {
            let _ = self
                .webview
                .cast::<ICoreWebView2_19>()
                .and_then(|webview| webview.SetMemoryUsageTargetLevel(level));
            self.controller.SetIsVisible(visible)
        };
    }

    /// Fits the control to the window's client area.
    pub fn fit(&self, area: RECT) {
        // SAFETY: COM call on a live interface. If it fails the page
        // keeps its old size until the next one.
        let _ = unsafe { self.controller.SetBounds(area) };
        self.set_zoom();
    }

    /// Tells the browser its window moved.
    pub fn moved(&self) {
        // SAFETY: as above; only popups would notice it failing.
        let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
    }

    /// The pointer is at (`x`, `y`), in the window's pixels.
    pub fn pointer_move(&self, x: i32, y: i32) {
        self.mouse("mouseMoved", (x, y), "\"button\":\"none\"");
    }

    /// The pointer left the window, so the player can hide its controls.
    pub fn pointer_leave(&self) {
        self.pointer_move(-1, -1);
    }

    /// The left button was clicked at (`x`, `y`), in the window's pixels.
    pub fn click(&self, x: i32, y: i32) {
        const LEFT: &str = "\"button\":\"left\",\"clickCount\":1";
        self.pointer_move(x, y);
        self.mouse("mousePressed", (x, y), LEFT);
        self.mouse("mouseReleased", (x, y), LEFT);
    }

    /// The wheel turned `notches` (up is positive) at `point`, in the
    /// window's pixels.
    pub fn scroll(&self, point: (i32, i32), notches: i32) {
        // Page coordinates grow downwards, so up is negative there.
        let down = -f64::from(notches) * NOTCH_SCROLL;
        let rest = format!("\"deltaX\":0,\"deltaY\":{down}");
        self.mouse("mouseWheel", point, &rest);
    }

    /// Sends the page a mouse event through the browser's own `DevTools`
    /// protocol. Window messages work for clicks, but the browser asks
    /// Windows where the pointer is after each move, hears that it's
    /// over another window (the icons), and drops the hover.
    fn mouse(&self, kind: &str, (x, y): (i32, i32), rest: &str) {
        let scale = self.scale() * self.zoom();
        let (x, y) = (f64::from(x) / scale, f64::from(y) / scale);
        let event =
            format!("{{\"type\":\"{kind}\",\"x\":{x},\"y\":{y},{rest}}}");
        dev_tools(&self.webview, "Input.dispatchMouseEvent", &event);
    }

    /// How much the page is zoomed (a website is zoomed out to fit).
    fn zoom(&self) -> f64 {
        let mut zoom = 1.0_f64;
        // SAFETY: `zoom` is a valid place for the call to write; if it
        // fails, `zoom` stays 1.
        let _ = unsafe { self.controller.ZoomFactor(&raw mut zoom) };
        if zoom > 0.0 { zoom } else { 1.0 }
    }

    /// Window pixels per page pixel at normal zoom (the monitor's
    /// scaling).
    fn scale(&self) -> f64 {
        let mut scale = 1.0_f64;
        if let Ok(controller) =
            self.controller.cast::<ICoreWebView2Controller3>()
        {
            // SAFETY: `scale` is a valid place for the call to write; if
            // it fails, `scale` stays 1.
            let _ = unsafe { controller.RasterizationScale(&raw mut scale) };
        }
        if scale > 0.0 { scale } else { 1.0 }
    }

    /// Closes the browser.
    pub fn close(&self) {
        // SAFETY: COM call on a live interface; it's ending anyway.
        let _ = unsafe { self.controller.Close() };
    }
}

/// Answers a page that asks for a permission: only the page that shows the
/// PC's camera gets one, that one, and only while it's `on_camera`. It
/// isn't kept, so it's asked for each time.
fn answer(
    args: &ICoreWebView2PermissionRequestedEventArgs,
    on_camera: bool,
) -> windows::core::Result<()> {
    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
    let mut uri = PWSTR::null();
    // SAFETY: COM calls on the live event arguments; both are valid places
    // to write, and the string is ours to free, which `take_pwstr` does.
    unsafe {
        args.PermissionKind(&raw mut kind)?;
        args.Uri(&raw mut uri)?;
        let ours = take_pwstr(uri).starts_with(PAGE);
        let allow =
            on_camera && ours && kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA;
        // An older browser can't be told, and keeps it for our page alone.
        let _ = args
            .cast::<ICoreWebView2PermissionRequestedEventArgs3>()
            .and_then(|args| args.SetSavesInProfile(false));
        args.SetState(if allow {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        })
    }
}

/// Calls one of the browser's `DevTools` methods. A lost call is no worse
/// than a missed click.
fn dev_tools(webview: &ICoreWebView2, method: &str, arguments: &str) {
    let done =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| {
            Ok(())
        }));
    // SAFETY: COM call on a live interface; the strings outlive it.
    let _ = unsafe {
        webview.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(arguments),
            &done,
        )
    };
}

/// Runs a script in the page. If it's lost, so is what it would show.
fn run_script(webview: &ICoreWebView2, script: &str) {
    // SAFETY: COM call on a live interface; the string outlives it.
    let _ = unsafe { webview.ExecuteScript(&HSTRING::from(script), None) };
}

impl WaitingCard {
    /// The script that shows it on a page that has just started to load,
    /// if that's the channel's.
    fn script(&mut self) -> Option<String> {
        let elapsed = self.changed.elapsed();
        let asked = self.asked.get_or_insert_with(Instant::now).elapsed();
        (elapsed < CARD_LIMIT && asked < CARD_HOLD).then(|| {
            let hold = CARD_HOLD.saturating_sub(elapsed).max(CARD_HOLD_MIN);
            card_script(&self.card, hold)
        })
    }
}

/// The script that shows `card` for `hold`, then fades it out.
fn card_script(card: &Card, hold: Duration) -> String {
    let shape = |Part { color, points }: Part| {
        let (r, g, b) = color;
        let points: Vec<String> = points
            .iter()
            .map(|(x, y)| format!("{x:.4},{y:.4}"))
            .collect();
        serde_json::json!({
            "fill": format!("rgb({r},{g},{b})"),
            "points": points.join(" "),
        })
    };
    let Card { logo, title } = card;
    let shapes: Vec<_> = Logo::parts(*logo).into_iter().map(shape).collect();
    let shown = serde_json::json!({
        "shapes": shapes,
        "letter": logo.letter(),
        "title": title,
    });
    format!("window.wallflexCard?.({shown},{})", hold.as_millis())
}

/// Tells the page how loud to play, and its role. A page that isn't ready yet asks for
/// the volume when it is.
fn post_volume(webview: &ICoreWebView2, percent: u8, role: Role) {
    let volume = f64::from(percent) / f64::from(VOLUME_MAX);
    let message = format!(
        "{{\"wallflexVolume\":{volume},\"wallflexRole\":\"{}\"}}",
        role.name()
    );
    // SAFETY: COM call on a live interface; the string outlives it.
    let _ = unsafe { webview.PostWebMessageAsJson(&HSTRING::from(message)) };
}

/// The CSS `clip-path` that cuts the video to `shape`.
fn clip_path(shape: Shape) -> String {
    let (width, height) = OUTLINE_SIZE;
    let corners: Vec<String> = outline::points(shape, OUTLINE_SIZE)
        .into_iter()
        .map(|(x, y)| {
            let (x, y) = (x / width * 100.0, y / height * 100.0);
            format!("{x:.3}% {y:.3}%")
        })
        .collect();
    if corners.is_empty() {
        "none".to_owned()
    } else {
        format!("polygon({})", corners.join(","))
    }
}

/// A handler that stops navigations to addresses not `allowed`.
fn navigation_handler(
    allowed: impl Fn(&str) -> bool + 'static,
) -> ICoreWebView2NavigationStartingEventHandler {
    NavigationStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut uri = PWSTR::null();
        // SAFETY: COM calls on the live event arguments; `uri` is a valid
        // place to write, and its string is ours to free, which
        // `take_pwstr` does.
        unsafe {
            args.Uri(&raw mut uri)?;
            if !allowed(&take_pwstr(uri)) {
                args.SetCancel(true)?;
            }
        }
        Ok(())
    }))
}

/// Starts `WebView2`'s browser, keeping its data in `data_dir`.
pub(super) fn environment(
    data_dir: &Path,
) -> Result<ICoreWebView2Environment, String> {
    let data_dir = HSTRING::from(data_dir.as_os_str());
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: sets a field of our own object, before anything else uses
    // it.
    unsafe {
        options.set_additional_browser_arguments(BROWSER_ARGUMENTS.to_owned());
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let (sender, receiver) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            // SAFETY: the strings and options outlive the call, which
            // copies what it needs.
            unsafe {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    &data_dir,
                    &options,
                    &handler,
                )
            }
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |result, environment| {
            result?;
            // The receiver waits below, so sending can't fail.
            let _ = sender.send(environment.ok_or(E_POINTER));
            Ok(())
        }),
    )
    .map_err(|error| format!("WebView2 didn't start: {error:?}"))?;
    receiver
        .recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| describe(&error.into()))
}

/// Creates the control inside `parent`.
pub(super) fn controller(
    environment: &ICoreWebView2Environment,
    parent: HWND,
) -> Result<ICoreWebView2Controller, String> {
    let environment = environment.clone();
    let (sender, receiver) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            // SAFETY: `parent` is our live window; COM call on a live
            // interface.
            unsafe {
                environment.CreateCoreWebView2Controller(parent, &handler)
            }
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |result, controller| {
            result?;
            // The receiver waits below, so sending can't fail.
            let _ = sender.send(controller.ok_or(E_POINTER));
            Ok(())
        }),
    )
    .map_err(|error| format!("WebView2 didn't start: {error:?}"))?;
    receiver
        .recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| describe(&error.into()))
}

/// A Windows error as text.
pub(super) fn describe(error: &windows::core::Error) -> String {
    format!("{} ({:#010X})", error.message(), error.code().0)
}
