//! Downloads and decodes small images (profile pictures, server icons,
//! video thumbnails)
//! on a background thread, using `WinHTTP` and Windows Imaging Component,
//! both built into Windows.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::IStream;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance,
    CoInitializeEx,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::Interface;

use super::http;
use super::wallpaper::Com;
use crate::color::Rgb;
use crate::crt::{self, Monitor};
use crate::deck::{self, Deck};
use crate::discord::rpc::deadline;
use crate::dye::Dye;
use crate::image::Image;
use crate::log;
use crate::skin::{self, Choice, Dress};
use crate::tv::{self, Tv};
use crate::widgets::{self, Colors, Prop, Shown};

/// Hosts images may come from, and the size theirs are decoded at.
/// Discord serves 64 px avatars; `YouTube`'s 480x360 thumbnails have
/// black bars above and below the 16:9 picture, which cropping removes.
const HOSTS: [(&str, (u32, u32)); 3] = [
    ("cdn.discordapp.com", (64, 64)),
    ("media.discordapp.net", (64, 64)),
    ("i.ytimg.com", (480, 270)),
];
/// Stack size for the fetcher thread.
const THREAD_STACK: usize = 256 * 1024;
/// Successful HTTP statuses.
const HTTP_OK: std::ops::Range<u32> = 200..300;
/// Waits before retrying a failed download (a flaky DNS lookup, say).
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(30),
    Duration::from_secs(120),
];

/// Fetches images in the background and hands them to the UI.
pub struct ImageFetcher {
    /// URLs to fetch.
    requests: Sender<String>,
    /// Finished images waiting for the UI.
    ready: Arc<Mutex<Vec<(String, Image)>>>,
    /// URLs on their way, so none is fetched twice at once.
    asked: HashSet<String>,
}

impl ImageFetcher {
    /// Starts the fetcher thread. Each finished image is announced by
    /// posting `message` to `notify`.
    pub fn start(notify: HWND, message: u32) -> Self {
        let (requests, receiver) = mpsc::channel();
        let ready = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&ready);
        let notify = notify.0.expose_provenance();
        let spawned = thread::Builder::new()
            .name("images".into())
            .stack_size(THREAD_STACK)
            .spawn(move || fetch_loop(&receiver, &shared, notify, message));
        if let Err(error) = spawned {
            log!("can't start the image thread: {error}");
        }
        Self {
            requests,
            ready,
            asked: HashSet::new(),
        }
    }

    /// Asks for `url` unless it's already on its way.
    pub fn fetch(&mut self, url: &str) {
        if self.asked.insert(url.to_owned()) {
            // If the thread has gone, the picture just stays an initial.
            let _ = self.requests.send(url.to_owned());
        }
    }

    /// Takes the images finished since the last call.
    pub fn take_ready(&mut self) -> Vec<(String, Image)> {
        let ready = self
            .ready
            .lock()
            .map(|mut ready| std::mem::take(&mut *ready))
            .unwrap_or_default();
        for (url, _) in &ready {
            self.asked.remove(url);
        }
        ready
    }
}

/// The fetcher thread: fetch, decode, hand over, announce.
fn fetch_loop(
    requests: &Receiver<String>,
    ready: &Mutex<Vec<(String, Image)>>,
    notify: usize,
    message: u32,
) {
    // SAFETY: initialises COM for this thread, which WIC needs. A
    // failure shows up as failed decodes below.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // SAFETY: creates WIC's factory, an in-process COM object.
    let factory: Option<IWICImagingFactory> = unsafe {
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
    }
    .map_err(|e| log!("Windows Imaging Component unavailable: {e}"))
    .ok();
    let Some(factory) = factory else {
        return;
    };
    let mut retries: Vec<Retry> = Vec::new();
    while let Some(next) = next_job(requests, &mut retries) {
        let url = next.url.clone();
        match download(&url)
            .and_then(|(bytes, size)| decode(&factory, &bytes, size))
        {
            Ok(image) => {
                if let Ok(mut ready) = ready.lock() {
                    ready.push((url, image));
                }
                let hwnd = HWND(std::ptr::with_exposed_provenance_mut(notify));
                // SAFETY: posting is safe from any thread. If the window
                // is gone, nobody needs the picture.
                let _ = unsafe {
                    PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0))
                };
            }
            Err(error) => match RETRY_DELAYS.get(next.attempt) {
                Some(&delay) => retries.push(Retry {
                    url,
                    attempt: next.attempt.saturating_add(1),
                    due: deadline(delay),
                }),
                None => log!("image {url}: {error}"),
            },
        }
    }
}

/// A download to try again later.
struct Retry {
    /// The image.
    url: String,
    /// Attempts made so far, minus one.
    attempt: usize,
    /// When to try again.
    due: Instant,
}

/// The next download: a retry that's due, or a new request (waiting
/// until one of those comes). `None` when Wallflex is closing.
fn next_job(
    requests: &Receiver<String>,
    retries: &mut Vec<Retry>,
) -> Option<Retry> {
    loop {
        let now = Instant::now();
        if let Some(index) = retries.iter().position(|r| r.due <= now) {
            return Some(retries.swap_remove(index));
        }
        let fresh = |url| Retry {
            url,
            attempt: 0,
            due: now,
        };
        match retries.iter().map(|r| r.due).min() {
            None => return requests.recv().ok().map(fresh),
            Some(due) => match requests
                .recv_timeout(due.saturating_duration_since(now))
            {
                Ok(url) => return Some(fresh(url)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            },
        }
    }
}

/// Downloads an image from one of [`HOSTS`]. Returns the file and the
/// size to decode it at.
fn download(url: &str) -> Result<(Vec<u8>, (u32, u32)), String> {
    let rest = url.strip_prefix("https://").ok_or("not an https URL")?;
    let (host, path) = rest.split_once('/').ok_or("no path")?;
    let size = HOSTS
        .iter()
        .find_map(|&(name, size)| (name == host).then_some(size))
        .ok_or_else(|| format!("{host} isn't a known picture host"))?;
    let response = http::request("GET", host, &format!("/{path}"), "", &[])?;
    if !HTTP_OK.contains(&response.status) {
        return Err(format!("HTTP {}", response.status));
    }
    Ok((response.body, size))
}

/// Reads the TV the config asks for, with its picture decoded to be
/// shown `pixels_wide(&spec)` pixels wide.
///
/// # Errors
///
/// What's wrong with it, ready to show the user.
pub fn load_tv(
    choice: &Choice,
    pixels_wide: impl FnOnce(&tv::Spec) -> u32,
) -> Result<Tv, String> {
    let tv::Source { spec, png, dress } = tv::load(choice)?;
    let image = decode_dressed(
        &png,
        spec.decode_size(pixels_wide(&spec)),
        dye(dress.as_ref()),
    )?;
    let colors = choice.colors();
    Ok(Tv {
        spec,
        image,
        colors,
    })
}

/// Reads the record or tape player the config asks for, with its picture
/// decoded once for each of the widths in pixels it's shown at,
/// `widths(&spec)`.
///
/// # Errors
///
/// What's wrong with it, ready to show the user.
pub fn load_deck(
    choice: &Choice,
    widths: impl FnOnce(&deck::Spec) -> Vec<u32>,
) -> Result<Deck, String> {
    let deck::Source { spec, png, dress } = deck::load(choice)?;
    let sizes = widths(&spec).into_iter().map(|w| spec.decode_size(w));
    // Widths past the picture's own all come out the same.
    let sizes: std::collections::BTreeSet<_> = sizes.collect();
    let images = sizes
        .into_iter()
        .map(|size| decode_dressed(&png, size, dye(dress.as_ref())))
        .collect::<Result<_, _>>()?;
    Ok(Deck { spec, images })
}

/// Reads the computer monitor the config asks for, with its picture
/// decoded once for each of the widths in pixels it's shown at,
/// `widths(&spec)`.
///
/// # Errors
///
/// What's wrong with it, ready to show the user.
pub fn load_monitor(
    choice: &Choice,
    widths: impl FnOnce(&crt::Spec) -> Vec<u32>,
) -> Result<Monitor, String> {
    let crt::Source { spec, png, dress } = crt::load(choice)?;
    let images = widths(&spec)
        .into_iter()
        .map(|width| {
            decode_dressed(&png, spec.decode_size(width), dye(dress.as_ref()))
        })
        .collect::<Result<_, _>>()?;
    Ok(Monitor { spec, images })
}

/// Decodes the pictures of these `props`, once for each of the widths in
/// pixels they're shown at, `widths(prop, units wide)`. One that can't be
/// read is logged and left out.
pub fn load_props(
    props: impl IntoIterator<Item = (Prop, Colors)>,
    widths: impl Fn(Prop, f64) -> Vec<u32>,
) -> Vec<Shown> {
    let load = |(prop, colors): (Prop, Colors)| {
        let art = prop.art()?;
        let widths = widths(prop, art.area.x1 - art.area.x0);
        if widths.is_empty() {
            return None;
        }
        let dye = colors.prop_dye(prop).filter(|_| art.png.is_built_in());
        let decode = |png: &[u8]| {
            let size = skin::picture_size(png)?;
            let sizes = widths.iter().map(|w| skin::decode_size(size, *w));
            sizes
                .map(|size| decode_dressed(png, size, dye.as_ref()))
                .collect::<Result<Vec<Image>, _>>()
        };
        let images = art.png.read().and_then(|png| decode(&png));
        let images = images
            .inspect_err(|error| log!("{}: {error}", prop.kind()))
            .ok()?;
        Some(((prop, colors), images))
    };
    props.into_iter().filter_map(load).collect()
}

/// Something in a hand, and which parts of its `picture` are skin
/// (`mask`), at `size` pixels, the hand in the colour `skin` unless it's
/// as drawn, and the rest recoloured by `dye`.
///
/// # Errors
///
/// Why it can't be decoded.
pub fn load_held(
    (picture, mask): (&[u8], &[u8]),
    size: (u32, u32),
    skin: Option<Rgb>,
    dye: Option<&Dye>,
) -> Result<Image, String> {
    let mut held = decode_dressed(picture, size, dye)?;
    if let Some(color) = skin {
        let skin = decode_look(mask, size)?;
        widgets::color_hand(&mut held, &skin, color);
    }
    Ok(held)
}

/// What recolours a look in this `dress`.
fn dye(dress: Option<&Dress>) -> Option<&Dye> {
    dress?.dye.as_ref()
}

/// Decodes a widget's look at `size`, recoloured if there's a `dye`.
fn decode_dressed(
    png: &[u8],
    size: (u32, u32),
    dye: Option<&Dye>,
) -> Result<Image, String> {
    let mut image = decode_look(png, size)?;
    if let Some(dye) = dye {
        dye.apply(&mut image);
    }
    Ok(image)
}

/// Decodes a widget's look (`crate::skin`) at `size`.
fn decode_look(png: &[u8], size: (u32, u32)) -> Result<Image, String> {
    // Dropped after the factory, which needs it.
    let _com = Com::init()?;
    // SAFETY: creates WIC's factory, an in-process COM object, used only
    // on this thread while `_com` keeps COM initialised.
    let factory: IWICImagingFactory = unsafe {
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
    }
    .map_err(|e| e.to_string())?;
    decode(&factory, png, size)
        .map_err(|e| format!("can't read its picture: {e}"))
}

/// Decodes an image file (PNG, JPEG, WebP...) at `size`.
fn decode(
    factory: &IWICImagingFactory,
    bytes: &[u8],
    size: (u32, u32),
) -> Result<Image, String> {
    // SAFETY: the stream reads `bytes`, which outlives it.
    let stream = unsafe {
        let stream = factory.CreateStream().map_err(|e| e.to_string())?;
        stream
            .InitializeFromMemory(bytes)
            .map_err(|e| e.to_string())?;
        stream
    };
    let stream: IStream = stream.cast().map_err(|e| e.to_string())?;
    decode_stream(factory, &stream, size)
}

/// Decodes the image in `stream` at `size`: scaled to cover it, then
/// cropped to the middle (so a wide thumbnail isn't squashed into a
/// square).
pub fn decode_stream(
    factory: &IWICImagingFactory,
    stream: &IStream,
    size: (u32, u32),
) -> Result<Image, String> {
    let columns = usize::try_from(size.0).map_err(|e| e.to_string())?;
    let rows = usize::try_from(size.1).map_err(|e| e.to_string())?;
    let stride = size.0.checked_mul(4).ok_or("size overflow")?;
    let mut pixels = vec![
        0_u8;
        columns
            .checked_mul(rows)
            .and_then(|n| n.checked_mul(4))
            .ok_or("size overflow")?
    ];
    // SAFETY: every object below is created from the factory and used on
    // this thread, and `pixels` holds exactly `stride` x `rows` bytes
    // for CopyPixels.
    unsafe {
        let decoder = factory
            .CreateDecoderFromStream(
                stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| e.to_string())?;
        let frame = decoder.GetFrame(0).map_err(|e| e.to_string())?;
        let (mut width, mut height) = (0_u32, 0_u32);
        frame
            .GetSize(&raw mut width, &raw mut height)
            .map_err(|e| e.to_string())?;
        let (scaled_w, scaled_h) = cover(width, height, size);
        let scaler = factory.CreateBitmapScaler().map_err(|e| e.to_string())?;
        scaler
            .Initialize(
                &frame,
                scaled_w,
                scaled_h,
                WICBitmapInterpolationModeFant,
            )
            .map_err(|e| e.to_string())?;
        let middle = WICRect {
            X: i32::try_from(scaled_w.saturating_sub(size.0) / 2).unwrap_or(0),
            Y: i32::try_from(scaled_h.saturating_sub(size.1) / 2).unwrap_or(0),
            Width: i32::try_from(size.0).map_err(|e| e.to_string())?,
            Height: i32::try_from(size.1).map_err(|e| e.to_string())?,
        };
        let clipper =
            factory.CreateBitmapClipper().map_err(|e| e.to_string())?;
        clipper
            .Initialize(&scaler, &raw const middle)
            .map_err(|e| e.to_string())?;
        let converter =
            factory.CreateFormatConverter().map_err(|e| e.to_string())?;
        converter
            .Initialize(
                &clipper,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(|e| e.to_string())?;
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .map_err(|e| e.to_string())?;
    }
    Image::from_pbgra(columns, rows, &pixels)
        .ok_or_else(|| "bad pixel data".to_owned())
}

/// The size to scale a `width` x `height` image to, keeping its shape,
/// so it covers `size`.
fn cover(width: u32, height: u32, size: (u32, u32)) -> (u32, u32) {
    let (w, h) = (u64::from(width.max(1)), u64::from(height.max(1)));
    let (to_w, to_h) = (u64::from(size.0), u64::from(size.1));
    // `value` x `by` / `per`. The products of two u32s fit in a u64.
    let scaled = |value: u64, by: u64, per: u64| {
        value.saturating_mul(by).checked_div(per).unwrap_or(by)
    };
    let (w, h) = if w.saturating_mul(to_h) < h.saturating_mul(to_w) {
        // Narrower than `size`: its width decides.
        (to_w, scaled(h, to_w, w))
    } else {
        (scaled(w, to_h, h), to_h)
    };
    (
        u32::try_from(w.max(to_w)).unwrap_or(size.0),
        u32::try_from(h.max(to_h)).unwrap_or(size.1),
    )
}

#[cfg(test)]
mod tests {
    use super::cover;

    #[test]
    fn covers_without_changing_shape() {
        assert_eq!(cover(64, 64, (64, 64)), (64, 64));
        assert_eq!(cover(200, 100, (64, 64)), (128, 64));
        assert_eq!(cover(100, 200, (64, 64)), (64, 128));
        // A YouTube thumbnail: only its bars are cropped off.
        assert_eq!(cover(480, 360, (480, 270)), (480, 360));
        assert_eq!(cover(1280, 720, (480, 270)), (480, 270));
    }
}
