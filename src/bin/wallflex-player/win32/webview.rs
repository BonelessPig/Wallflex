//! The `WebView2` control filling the player's window. It shows one tiny
//! page of our own holding `YouTube`'s embedded player, and passes the
//! pointer on to it.
//!
//! The page has an address of its own (answered from memory) because
//! `YouTube` refuses to play in a page that sends no `Referer`.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2,
    ICoreWebView2Controller, ICoreWebView2Controller3,
    ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
    ICoreWebView2NavigationStartingEventHandler,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, WebResourceRequestedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::{E_OUTOFMEMORY, E_POINTER, HWND, RECT};
use windows::Win32::UI::Shell::{SHCreateMemStream, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

use crate::outline;
use crate::player::Shape;

/// The page's address. Only this program ever sees it, apart from
/// `YouTube`, which gets the host as the page the video is on.
const PAGE: &str = "https://player.wallflex/";
/// HTTP's "found it".
const HTTP_OK: i32 = 200;
/// The user already clicked play, on the widget; the browser doesn't
/// know that, so it's told not to wait for a click of its own.
const BROWSER_ARGUMENTS: &str = "--autoplay-policy=no-user-gesture-required";

/// The size a shape's outline is worked out at; it's used as shares of
/// the page, which is about this shape.
const OUTLINE_SIZE: (f64, f64) = (1600.0, 900.0);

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
        };
        view.listen(&environment).map_err(|e| describe(&e))?;
        Ok(view)
    }

    /// Hooks up the browser's events: serves the page, keeps the browser
    /// on it, sends links to the default browser and refuses permissions
    /// (nobody could see the question).
    fn listen(
        &self,
        environment: &ICoreWebView2Environment,
    ) -> windows::core::Result<()> {
        let environment = environment.clone();
        let page = Rc::clone(&self.page);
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
                &navigation_handler(|uri| uri == PAGE),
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
                    open_in_browser(&take_pwstr(uri));
                    Ok(())
                })),
                &raw mut token,
            )?;
            self.webview.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(
                    |_, args| match args {
                        Some(args) => {
                            args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)
                        }
                        None => Ok(()),
                    },
                )),
                &raw mut token,
            )
        }
    }

    /// Shows the embedded player at `url`, which has been checked to
    /// hold nothing that means something in HTML but `&`.
    pub fn play(&self, url: &str) {
        let url = url.replace('&', "&amp;");
        let clip = clip_path(self.shape.get());
        *self.page.borrow_mut() = format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Wallflex</title>\
             <style>html,body{{margin:0;height:100%;background:#000;\
             overflow:hidden}}iframe{{display:block;width:100%;height:100%;\
             border:0;clip-path:{clip}}}</style><iframe src=\"{url}\" \
             allow=\"autoplay; encrypted-media\" \
             referrerpolicy=\"strict-origin-when-cross-origin\"></iframe>"
        );
        // SAFETY: COM call on a live interface; the string outlives it.
        let result = unsafe { self.webview.Navigate(&HSTRING::from(PAGE)) };
        if let Err(error) = result {
            println!("can't show the video: {}", describe(&error));
        }
    }

    /// Cuts the video to `shape`, with smooth edges against black.
    pub fn set_shape(&self, shape: Shape) {
        if self.shape.replace(shape) == shape {
            return;
        }
        let script = format!(
            "document.querySelector('iframe')?.style\
             .setProperty('clip-path', '{}')",
            clip_path(shape)
        );
        // SAFETY: COM call on a live interface; the string outlives it.
        // If it fails, the video's edge is only a little rough.
        let _ =
            unsafe { self.webview.ExecuteScript(&HSTRING::from(script), None) };
    }

    /// Shows the browser, once its window shows.
    pub fn show(&self) {
        // SAFETY: COM call on a live interface. If it fails, the next
        // time the window is placed tries again.
        let _ = unsafe { self.controller.SetIsVisible(true) };
    }

    /// Fits the control to the window's client area.
    pub fn fit(&self, area: RECT) {
        // SAFETY: COM call on a live interface. If it fails the page
        // keeps its old size until the next one.
        let _ = unsafe { self.controller.SetBounds(area) };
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

    /// Sends the page a mouse event through the browser's own `DevTools`
    /// protocol. Window messages work for clicks, but the browser asks
    /// Windows where the pointer is after each move, hears that it's
    /// over another window (the icons), and drops the hover.
    fn mouse(&self, kind: &str, (x, y): (i32, i32), rest: &str) {
        let scale = self.scale();
        let (x, y) = (f64::from(x) / scale, f64::from(y) / scale);
        let event =
            format!("{{\"type\":\"{kind}\",\"x\":{x},\"y\":{y},{rest}}}");
        let done = CallDevToolsProtocolMethodCompletedHandler::create(
            Box::new(|_, _| Ok(())),
        );
        // SAFETY: COM call on a live interface; the strings outlive it.
        // A lost event is no worse than a missed click.
        let _ = unsafe {
            self.webview.CallDevToolsProtocolMethod(
                w!("Input.dispatchMouseEvent"),
                &HSTRING::from(event),
                &done,
            )
        };
    }

    /// Window pixels per page pixel (the monitor's scaling).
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
    allowed: fn(&str) -> bool,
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

/// Opens a link from the player ("Watch on `YouTube`") in the default
/// browser. Only web links: anything else could start a program.
fn open_in_browser(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    // SAFETY: the strings outlive the call; the result only says whether
    // it worked, and there's nothing to do if it didn't.
    let _ = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
}

/// Starts `WebView2`'s browser, keeping its data in `data_dir`.
fn environment(data_dir: &Path) -> Result<ICoreWebView2Environment, String> {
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
fn controller(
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
fn describe(error: &windows::core::Error) -> String {
    format!("{} ({:#010X})", error.message(), error.code().0)
}
