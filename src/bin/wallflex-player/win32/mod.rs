//! The player's Win32 side: a window inside Explorer's desktop, just
//! below the icons, filled by a `WebView2` control.
//!
//! The icons cover it, so the mouse never reaches it; Wallflex's mouse
//! hook sees the pointer instead and sends it here as commands.
//!
//! This module (and its children) may use `unsafe`, like Wallflex's own
//! `src/win32`; every block says why it's sound.
#![allow(unsafe_code)]

mod webview;
pub mod window;

use std::cell::{Cell, RefCell};
use std::io::BufRead;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use windows::Win32::Foundation::{
    COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreatePolygonRgn, DeleteObject, ScreenToClient, SetWindowRgn, WINDING,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, HWND_TOP, LWA_ALPHA, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
    SetWindowPos, TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_SIZE,
    WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_LAYERED,
    WS_EX_NOACTIVATE,
};
use windows::core::{HSTRING, w};

use crate::args::Desktop;
use crate::outline;
use crate::player::{self, Command, Shape};
use webview::WebView;

/// Posted when commands are waiting.
const WM_COMMANDS: u32 = WM_APP + 1;
/// Fully opaque, for the layered-window alpha.
const OPAQUE: u8 = 255;
/// How long closing may take before the process just ends.
const CLOSE_LIMIT: Duration = Duration::from_secs(3);
/// How far the window reaches past a shaped screen's outline, in pixels:
/// room for the page to smooth the video's edge against black, since a
/// window's own edge can't be smooth.
const EDGE_ROOM: i32 = 1;

/// The player's window and what's in it. UI thread only.
struct Player {
    /// The window.
    hwnd: HWND,
    /// The desktop window it's in.
    parent: HWND,
    /// The window to stay directly behind.
    after: HWND,
    /// The browser.
    view: WebView,
    /// Commands from Wallflex.
    commands: Receiver<Command>,
    /// It can be seen, as far as Wallflex knows.
    shown: Cell<bool>,
}

thread_local! {
    /// The player, once its window and browser exist.
    static PLAYER: RefCell<Option<Player>> = const { RefCell::new(None) };
}

/// Runs the player until its standard input closes or Explorer takes the
/// desktop window away.
///
/// # Errors
///
/// What stopped it starting.
pub fn run(options: &Desktop) -> Result<(), String> {
    // SAFETY: once per thread, before any COM use; balanced below.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|e| e.message())?;
    let result = start(options);
    if result.is_ok() {
        message_loop();
    }
    if let Some(player) = PLAYER.with(|p| p.borrow_mut().take()) {
        player.view.close();
    }
    // SAFETY: balances `CoInitializeEx`, after every COM object is gone.
    unsafe { CoUninitialize() };
    result
}

/// Makes the window and its browser, then starts taking commands. The
/// window stays hidden until it's placed.
fn start(options: &Desktop) -> Result<(), String> {
    let handle = |address| HWND(std::ptr::with_exposed_provenance_mut(address));
    let parent = handle(options.parent);
    let hwnd = create_window(parent).map_err(|e| e.message())?;
    let view = WebView::create(hwnd, &options.data)?;
    let (sender, commands) = mpsc::channel();
    PLAYER.with(|player| {
        *player.borrow_mut() = Some(Player {
            hwnd,
            parent,
            after: options.icons.map_or(HWND_TOP, handle),
            view,
            commands,
            shown: Cell::new(true),
        });
    });
    let address = hwnd.0.expose_provenance();
    std::thread::Builder::new()
        .name("commands".into())
        .spawn(move || read_commands(&sender, address))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Creates the hidden window inside `parent`.
fn create_window(parent: HWND) -> windows::core::Result<HWND> {
    // SAFETY: `None` asks for this exe's module, which is always loaded.
    let instance = unsafe { GetModuleHandleW(None) }?.into();
    let name = HSTRING::from(player::CLASS);
    let class = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(u32::MAX),
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: windows::core::PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `class` is fully initialised, and its name outlives the
    // calls; Windows checks that `parent` is a window. Layered, as
    // Wallflex's own windows are, so it shows between Explorer's.
    unsafe {
        if RegisterClassExW(&raw const class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE,
            &name,
            w!("Wallflex video"),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            1,
            1,
            Some(parent),
            None,
            Some(instance),
            None,
        )?;
        SetLayeredWindowAttributes(hwnd, COLORREF(0), OPAQUE, LWA_ALPHA)?;
        Ok(hwnd)
    }
}

/// The command thread: passes lines from standard input to the window
/// (at `address`), and closes it when Wallflex closes the pipe or exits.
fn read_commands(sender: &Sender<Command>, address: usize) {
    let post = |message| {
        let hwnd = HWND(std::ptr::with_exposed_provenance_mut(address));
        // SAFETY: posting is safe from any thread; plain values. If the
        // window is gone, the program is ending anyway.
        let _ =
            unsafe { PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)) };
    };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        match line.parse() {
            Ok(command) => {
                if sender.send(command).is_err() {
                    break;
                }
                post(WM_COMMANDS);
            }
            Err(error) => println!("{error}"),
        }
    }
    post(WM_CLOSE);
    // The main thread normally ends the process well before this.
    std::thread::sleep(CLOSE_LIMIT);
    std::process::exit(0);
}

impl Player {
    /// Carries out every waiting command. Only the last of several
    /// pointer moves in a row matters.
    fn run_commands(&self) {
        let mut pending = self.commands.try_iter().peekable();
        while let Some(command) = pending.next() {
            let superseded = matches!(command, Command::Move(..))
                && matches!(pending.peek(), Some(Command::Move(..)));
            if !superseded {
                self.run(&command);
            }
        }
    }

    /// Carries out one command.
    fn run(&self, command: &Command) {
        match *command {
            Command::Play(ref url) => self.view.play(url),
            Command::Volume(percent) => self.view.set_volume(percent),
            Command::Place([x, y, width, height], shape) => {
                let mut corner = POINT { x, y };
                // SAFETY: `corner` is a valid place for the call to
                // update. If the desktop has gone, so has this window.
                let _ = unsafe { ScreenToClient(self.parent, &raw mut corner) };
                let place = (corner.x, corner.y, width, height);
                self.cut(shape, (width, height));
                self.view.set_shape(shape);
                self.set_position(place, SWP_SHOWWINDOW);
                self.view.set_visible(self.shown.get());
            }
            Command::Card(ref card) => self.view.show_card(card),
            Command::Back => self.view.back(),
            Command::Resume => self.view.control("resume", 0),
            Command::Pause => self.view.control("pause", 0),
            Command::Skip(seconds) => self.view.control("skip", seconds),
            Command::Step(to) => self.view.control("step", to),
            Command::Wind(to) => self.view.control("wind", to),
            Command::Grab => self.view.control("grab", 0),
            Command::LetGo(ms) => self.view.control("letgo", ms),
            Command::Role(role) => self.view.set_role(role),
            Command::Follow(beat) => self.view.follow(beat),
            Command::Raise => {
                self.set_position((0, 0, 0, 0), SWP_NOMOVE | SWP_NOSIZE);
            }
            Command::Hide | Command::Show => {
                let shown = matches!(command, Command::Show);
                self.shown.set(shown);
                self.view.set_visible(shown);
            }
            Command::Move(x, y) => self.view.pointer_move(x, y),
            Command::Leave => self.view.pointer_leave(),
            Command::Click(x, y) => self.view.click(x, y),
            Command::Scroll(x, y, notches) => {
                self.view.scroll((x, y), notches);
            }
        }
    }

    /// Cuts the window, `width` x `height` pixels, to `shape`, so the TV
    /// around its screen shows and takes the clicks there.
    fn cut(&self, shape: Shape, (width, height): (i32, i32)) {
        let room = f64::from(EDGE_ROOM);
        let size = (
            f64::from(width) + 2.0 * room,
            f64::from(height) + 2.0 * room,
        );
        let corners: Vec<POINT> = outline::points(shape, size)
            .into_iter()
            .map(|(x, y)| POINT {
                x: to_px(x - room),
                y: to_px(y - room),
            })
            .collect();
        // SAFETY: our own window, and points that outlive the call.
        // Windows owns the region once `SetWindowRgn` succeeds, so it's
        // only deleted if that fails. `None` is the whole window, which
        // is also what's left if the region can't be made.
        unsafe {
            let region = (!corners.is_empty())
                .then(|| CreatePolygonRgn(&corners, WINDING))
                .filter(|region| !region.is_invalid());
            if SetWindowRgn(self.hwnd, region, true) == 0
                && let Some(region) = region
            {
                let _ = DeleteObject(region.into());
            }
        }
    }

    /// Moves the window (in its parent's pixels) to just below the icons.
    fn set_position(
        &self,
        (x, y, width, height): (i32, i32, i32, i32),
        flags: SET_WINDOW_POS_FLAGS,
    ) {
        // SAFETY: plain handles and values. If it fails the window stays
        // where it was, until Wallflex next places it.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(self.after),
                x,
                y,
                width,
                height,
                flags | SWP_NOACTIVATE,
            )
        };
        // The browser keeps its own idea of where its window is.
        self.view.moved();
    }
}

/// A position rounded to a whole pixel.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "clamped to the i32 range first, so the cast is exact"
)]
fn to_px(value: f64) -> i32 {
    value
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// Pumps messages until `WM_QUIT`.
fn message_loop() {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid place for each call to use; 0 or -1 ends
    // the loop.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
        // SAFETY: as above.
        unsafe {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
}

/// Runs `f` on the player. Skipped while the player is already in use:
/// resizing its own window sends `WM_SIZE` from inside a command, which
/// only reads, so shared borrows nest safely.
fn with_player(f: impl FnOnce(&Player)) {
    PLAYER.with(|player| {
        if let Ok(player) = player.try_borrow()
            && let Some(player) = player.as_ref()
        {
            f(player);
        }
    });
}

/// The window's message handler.
extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMANDS => with_player(Player::run_commands),
        WM_SIZE => {
            let mut area = RECT::default();
            // SAFETY: `area` is a valid place for the call to write.
            if unsafe { GetClientRect(hwnd, &raw mut area) }.is_ok() {
                with_player(|player| player.view.fit(area));
            }
        }
        WM_CLOSE => {
            // SAFETY: our own window; WM_DESTROY then ends the loop.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        // SAFETY: plain value; ends the message loop. This also comes
        // when Explorer restarts and takes the desktop with it.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: passes the message on unchanged.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}
