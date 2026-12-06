//! Playback through WASAPI in shared mode, woken by events (D15). The thread of the device only
//! asks the `Mixer` for samples; the stream is mono `f32` at the rate of the take and Windows
//! converts it to what the speakers want.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dictifex_domain::log_warn;
use dictifex_domain::modes::Listen;
use dictifex_domain::ports::Player;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

use super::com::{wait_any, ComThread, Event, ProAudioThread, Woke};
use super::mixer::Mixer;

/// 100 ms in units of 100 ns.
const BUFFER_DURATION: i64 = 1_000_000;
const WAKE_MS: u32 = 500;
const CLOSE_WAIT: Duration = Duration::from_secs(1);

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("reproducción, {what}: {error}")
}

/// What the device thread and the window share.
struct Shared {
    mixer: Mutex<Mixer>,
    /// Frames given to the device and not yet played, as of the last time it was fed.
    queued: AtomicUsize,
}

impl Shared {
    fn mixer(&self) -> MutexGuard<'_, Mixer> {
        // A thread that panicked while holding it leaves the mixer usable.
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }
}

struct Running {
    rate: u32,
    stop: Arc<Event>,
    thread: JoinHandle<()>,
}

/// Plays a take, the original or the clean one, from the same position.
pub struct WasapiPlayer {
    shared: Arc<Shared>,
    running: Option<Running>,
}

impl WasapiPlayer {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                mixer: Mutex::new(Mixer::new()),
                queued: AtomicUsize::new(0),
            }),
            running: None,
        }
    }

    /// The device thread, started (or started again) for `rate`.
    fn ensure_stream(&mut self, rate: u32) -> Result<(), String> {
        if let Some(running) = &self.running {
            if running.rate == rate && !running.thread.is_finished() {
                return Ok(());
            }
        }
        self.stop_stream();
        let stop = Arc::new(Event::new()?);
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let (shared, thread_stop) = (Arc::clone(&self.shared), Arc::clone(&stop));
        let thread = std::thread::Builder::new()
            .name("dictifex-playback".to_string())
            .spawn(move || run(rate, &shared, &thread_stop, &ready_tx))
            .map_err(|e| format!("reproducción, no se pudo crear el hilo: {e}"))?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => {
                self.running = Some(Running { rate, stop, thread });
                Ok(())
            }
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                stop.set();
                Err("reproducción: la salida de audio no respondió".to_string())
            }
        }
    }

    fn stop_stream(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        running.stop.set();
        let started = Instant::now();
        while !running.thread.is_finished() && started.elapsed() < CLOSE_WAIT {
            std::thread::sleep(Duration::from_millis(5));
        }
        if running.thread.is_finished() {
            let _ = running.thread.join();
        } else {
            log_warn!("the playback thread did not stop in 1 s; it is left to end by itself");
        }
    }
}

impl Default for WasapiPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WasapiPlayer {
    fn drop(&mut self) {
        self.stop_stream();
    }
}

impl Player for WasapiPlayer {
    fn load(
        &mut self,
        rate: u32,
        original: Arc<[f32]>,
        clean: Option<Arc<[f32]>>,
    ) -> Result<(), String> {
        self.shared.mixer().load(rate, original, clean);
        Ok(())
    }

    fn play(&mut self, from_sample: usize, source: Listen) -> Result<(), String> {
        let rate = self.shared.mixer().rate();
        self.ensure_stream(rate)?;
        self.shared.mixer().play(from_sample, source);
        Ok(())
    }

    fn pause(&mut self) {
        self.shared.mixer().pause();
    }

    fn switch(&mut self, source: Listen) {
        self.shared.mixer().switch(source);
    }

    fn set_gains(&mut self, original_db: f32, clean_db: f32) {
        self.shared.mixer().set_gains(original_db, clean_db);
    }

    fn position(&self) -> usize {
        let mixer = self.shared.mixer();
        if mixer.is_playing() {
            mixer
                .position()
                .saturating_sub(self.shared.queued.load(Ordering::Relaxed))
        } else {
            mixer.position()
        }
    }

    fn is_playing(&self) -> bool {
        self.shared.mixer().is_playing()
    }
}

/// An open stream: the client, where it is written to, and the event it sets for more.
struct Stream {
    client: IAudioClient,
    render: IAudioRenderClient,
    wanted: Event,
    buffer_frames: u32,
}

fn open_stream(rate: u32) -> Result<Stream, String> {
    // SAFETY: COM is initialized on this thread by the caller.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(failed("sin enumerador"))?;
    // SAFETY: a live enumerator.
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
        .map_err(failed("sin dispositivo de salida"))?;
    // SAFETY: a live device; no activation parameters.
    let client: IAudioClient =
        unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(failed("no se pudo activar"))?;
    let format = WAVEFORMATEX {
        wFormatTag: u16::try_from(WAVE_FORMAT_IEEE_FLOAT).unwrap_or(3),
        nChannels: 1,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    // SAFETY: a live client and a plain float format that lives through the call.
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            BUFFER_DURATION,
            0,
            &format,
            None,
        )
    }
    .map_err(failed("el formato no se acepta"))?;
    let wanted = Event::new()?;
    // SAFETY: an initialized client driven by events; the event lives as long as it.
    unsafe { client.SetEventHandle(wanted.handle()) }.map_err(failed("sin evento"))?;
    // SAFETY: services of an initialized client.
    let (render, buffer_frames) = unsafe {
        (
            client.GetService().map_err(failed("sin salida"))?,
            client.GetBufferSize().map_err(failed("sin búfer"))?,
        )
    };
    Ok(Stream {
        client,
        render,
        wanted,
        buffer_frames,
    })
}

impl Stream {
    /// Gives the device every frame it has room for, from the mixer.
    fn feed(&self, shared: &Shared) -> Result<(), String> {
        // SAFETY: an initialized client.
        let padding = unsafe { self.client.GetCurrentPadding() }.map_err(failed("relleno"))?;
        let free = self.buffer_frames.saturating_sub(padding);
        if free > 0 {
            // SAFETY: the device gives a buffer of `free` mono f32 frames, aligned and
            // writable until ReleaseBuffer.
            unsafe {
                let buffer = self.render.GetBuffer(free).map_err(failed("búfer"))?;
                let samples = std::slice::from_raw_parts_mut(buffer.cast::<f32>(), free as usize);
                shared.mixer().fill(samples);
                self.render
                    .ReleaseBuffer(free, 0)
                    .map_err(failed("entrega"))?;
            }
        }
        shared
            .queued
            .store((padding + free) as usize, Ordering::Relaxed);
        Ok(())
    }
}

/// The body of the playback thread.
fn run(rate: u32, shared: &Shared, stop: &Event, ready: &mpsc::Sender<Result<(), String>>) {
    let _com = ComThread::enter();
    let _priority = ProAudioThread::enter();
    let stream = match open_stream(rate) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    // The first buffer goes in before the device starts, so it does not begin with an underrun.
    let started = stream
        .feed(shared)
        // SAFETY: an initialized, stopped client.
        .and_then(|()| unsafe { stream.client.Start() }.map_err(failed("arrancar")));
    if let Err(error) = started {
        let _ = ready.send(Err(error));
        return;
    }
    let _ = ready.send(Ok(()));
    let handles = [stop.handle(), stream.wanted.handle()];
    loop {
        match wait_any(&handles, WAKE_MS) {
            Woke::Event(0) | Woke::Failed => break,
            Woke::Event(_) | Woke::Timeout => {}
        }
        if let Err(error) = stream.feed(shared) {
            log_warn!("playback stopped: {error}");
            shared.mixer().pause();
            break;
        }
    }
    // SAFETY: an initialized client; stopping a stopped one is harmless.
    let _ = unsafe { stream.client.Stop() };
}
