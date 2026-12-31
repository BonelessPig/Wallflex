//! Plays the sound of a record being scratched on the default speakers,
//! with Windows' own audio API (WASAPI), on a thread that lasts as long
//! as the record is held (and the moment it takes to fade out).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, IAudioClient,
    IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree,
};
use windows::Win32::System::Threading::WaitForSingleObject;

use super::audio::{Event, read_format};
use crate::audio::SampleKind;
use crate::log;
use crate::scratch::Needle;

/// Stack size for the thread.
const THREAD_STACK: usize = 256 * 1024;
/// Windows' buffer: 20 ms, in 100 ns units. Short, so the sound keeps up
/// with the hand.
const BUFFER_100NS: i64 = 200_000;
/// How long to wait for Windows to ask for more, in milliseconds; it asks
/// every 10 or so, unless the speakers are gone.
const WAIT_MS: u32 = 500;

/// What the thread shares with the hand.
struct Shared {
    /// Where the hand has turned the record to, in seconds from where it
    /// was, as an `f64`'s bits.
    hand: AtomicU64,
    /// Whether it's still held.
    held: AtomicBool,
}

/// A record that's held; let go of on drop.
pub struct Scratch {
    /// Shared with the thread.
    shared: Arc<Shared>,
}

impl Scratch {
    /// Takes hold of a record playing `sound` (mono, newest last).
    pub fn start(sound: Vec<f32>) -> Self {
        let shared = Arc::new(Shared {
            hand: AtomicU64::new(0),
            held: AtomicBool::new(true),
        });
        let theirs = Arc::clone(&shared);
        // Never joined: it ends by itself once the sound has faded.
        let thread = thread::Builder::new()
            .name("scratch".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                if let Err(error) = run(&theirs, &sound) {
                    log!("can't play a scratch: {error}");
                }
            });
        if let Err(error) = thread {
            log!("can't start the scratch thread: {error}");
        }
        Self { shared }
    }

    /// The hand has turned the record on by `seconds` since it took hold
    /// of it; negative is back.
    pub fn move_to(&self, seconds: f64) {
        self.shared.hand.store(seconds.to_bits(), Ordering::Release);
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.shared.held.store(false, Ordering::Release);
    }
}

/// The thread: plays `sound` as the hand moves it, until it's let go.
fn run(shared: &Shared, sound: &[f32]) -> Result<(), String> {
    let text = |e: windows::core::Error| e.message();
    // SAFETY: once per thread, before any COM call; an "already
    // initialised" result is fine.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // SAFETY: COM is initialised on this thread; plain arguments.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(text)?;
    // SAFETY: a valid enumerator.
    let device =
        unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            .map_err(text)?;
    // SAFETY: a valid device; no activation parameters.
    let client: IAudioClient =
        unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(text)?;
    let (channels, rate) = open_stream(&client)?;
    let event = Event::new().map_err(text)?;
    // SAFETY: the client and event are valid; the event outlives the
    // stream, which is stopped below.
    unsafe { client.SetEventHandle(event.0) }.map_err(text)?;
    // SAFETY: the stream is initialised.
    let writer: IAudioRenderClient =
        unsafe { client.GetService() }.map_err(text)?;
    // SAFETY: as above.
    unsafe { client.Start() }.map_err(text)?;
    let result =
        play(shared, sound, (&client, &writer, &event), channels, rate);
    // SAFETY: stops the stream started above; nothing to do on failure.
    let _ = unsafe { client.Stop() };
    result
}

/// Sets up a stream in the mixer's format. Returns its channels and rate
/// (Hz).
fn open_stream(client: &IAudioClient) -> Result<(usize, f64), String> {
    // SAFETY: a valid client; the format is freed below.
    let mix = unsafe { client.GetMixFormat() }.map_err(|e| e.message())?;
    // SAFETY: `mix` is from GetMixFormat.
    let parsed = unsafe { read_format(mix) };
    // SAFETY: shared mode in the mixer's own format, which Windows always
    // accepts; `mix` is valid until freed below.
    let opened = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            BUFFER_100NS,
            0,
            mix,
            None,
        )
    };
    // SAFETY: allocated by GetMixFormat with CoTaskMemAlloc.
    unsafe { CoTaskMemFree(Some(mix.cast_const().cast())) };
    opened.map_err(|e| e.message())?;
    parsed
        .filter(|(format, _)| format.kind == SampleKind::F32)
        .map(|(format, rate)| (format.channels, f64::from(rate)))
        .ok_or_else(|| "unsupported audio format".to_owned())
}

/// Fills Windows' buffer whenever it asks, until the record is let go and
/// the sound has faded.
fn play(
    shared: &Shared,
    sound: &[f32],
    (client, writer, event): (&IAudioClient, &IAudioRenderClient, &Event),
    channels: usize,
    rate: f64,
) -> Result<(), String> {
    let text = |e: windows::core::Error| e.message();
    // SAFETY: a valid, initialised client.
    let size = unsafe { client.GetBufferSize() }.map_err(text)?;
    let mut needle = Needle::default();
    loop {
        // SAFETY: a valid event handle.
        if unsafe { WaitForSingleObject(event.0, WAIT_MS) } != WAIT_OBJECT_0 {
            return Err("the speakers stopped".to_owned());
        }
        let held = shared.held.load(Ordering::Acquire);
        if !held && needle.is_silent() {
            return Ok(());
        }
        let hand = f64::from_bits(shared.hand.load(Ordering::Acquire)) * rate;
        // SAFETY: as above.
        let waiting = unsafe { client.GetCurrentPadding() }.map_err(text)?;
        let frames = size.saturating_sub(waiting);
        if frames == 0 {
            continue;
        }
        // SAFETY: asks for no more than the free part of the buffer; it's
        // released below.
        let data = unsafe { writer.GetBuffer(frames) }.map_err(text)?;
        let count = usize::try_from(frames).unwrap_or(0);
        let frame_bytes = channels.saturating_mul(size_of::<f32>());
        let count = count.saturating_mul(frame_bytes);
        // SAFETY: Windows gave room for `frames` frames of `channels`
        // 32-bit samples at `data`, ours alone until ReleaseBuffer. It's
        // cleared before it's read.
        let bytes = unsafe {
            data.write_bytes(0, count);
            std::slice::from_raw_parts_mut(data, count)
        };
        for frame in bytes.chunks_mut(frame_bytes.max(1)) {
            let next = needle.next(sound, hand, rate, held).to_ne_bytes();
            for channel in frame.chunks_exact_mut(next.len()) {
                channel.copy_from_slice(&next);
            }
        }
        // SAFETY: releases what GetBuffer handed over, all of it written.
        unsafe { writer.ReleaseBuffer(frames, 0) }.map_err(text)?;
    }
}
