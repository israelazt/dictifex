//! Capture through WASAPI in shared mode, woken by events (D1, D2, D4, D20).
//!
//! The capture thread does one thing: it copies the packets Windows hands over to
//! the sink. It asks for 32 bit float, mono, 48 kHz and lets Windows convert.

use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dictifex_domain::log_warn;
use dictifex_domain::ports::{Capture, CaptureEvent, CaptureInfo, CaptureSink};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, AudioCategory_Other, AudioClientProperties, IAudioCaptureClient,
    IAudioClient, IAudioClient2, IMMDevice, AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDCLNT_STREAMOPTIONS_RAW, WAVEFORMATEX,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{CoTaskMemFree, CLSCTX_ALL};

use super::com::{wait_any, ComThread, Event, ProAudioThread, Woke};
use super::microphones::{device_id, enumerator, supports_raw};

/// The rate and shape of what the capture delivers.
const RATE: u32 = 48_000;
/// 200 ms in units of 100 ns.
const BUFFER_DURATION: i64 = 2_000_000;
/// How long the thread waits for a packet before it looks at the device again.
const WAKE_MS: u32 = 500;
/// How long `close` waits for the thread.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("captura, {what}: {error}")
}

/// A microphone open through WASAPI.
#[derive(Default)]
pub struct WasapiCapture {
    running: Option<Running>,
}

struct Running {
    stop: std::sync::Arc<Event>,
    thread: JoinHandle<()>,
}

impl WasapiCapture {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Capture for WasapiCapture {
    fn open(&mut self, mic_id: &str, sink: CaptureSink) -> Result<CaptureInfo, String> {
        self.close();
        let stop = std::sync::Arc::new(Event::new()?);
        let (ready_tx, ready_rx) = mpsc::channel::<Result<CaptureInfo, String>>();
        let thread_stop = std::sync::Arc::clone(&stop);
        let id = mic_id.to_string();
        let thread = std::thread::Builder::new()
            .name("dictifex-capture".to_string())
            .spawn(move || run(&id, sink, &thread_stop, &ready_tx))
            .map_err(|e| format!("captura, no se pudo crear el hilo: {e}"))?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(info)) => {
                self.running = Some(Running { stop, thread });
                Ok(info)
            }
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                stop.set();
                Err("captura: el micrófono no respondió".to_string())
            }
        }
    }

    fn close(&mut self) {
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
            log_warn!("the capture thread did not stop in 1 s; it is left to end by itself");
        }
    }
}

impl Drop for WasapiCapture {
    fn drop(&mut self) {
        self.close();
    }
}

/// An open stream: everything the loop needs, dropped in the right order.
struct Stream {
    client: IAudioClient,
    reader: IAudioCaptureClient,
    packet_ready: Event,
    info: CaptureInfo,
}

/// The body of the capture thread.
fn run(
    mic_id: &str,
    mut sink: CaptureSink,
    stop: &Event,
    ready: &mpsc::Sender<Result<CaptureInfo, String>>,
) {
    let _com = ComThread::enter();
    let _priority = ProAudioThread::enter();
    let stream = match open_stream(mic_id) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    // SAFETY: an initialized client with its event set.
    if let Err(error) = unsafe { stream.client.Start() } {
        let _ = ready.send(Err(format!("captura, no arrancó: {error}")));
        return;
    }
    let _ = ready.send(Ok(stream.info));
    let handles = [stop.handle(), stream.packet_ready.handle()];
    loop {
        match wait_any(&handles, WAKE_MS) {
            Woke::Event(0) => break,
            Woke::Failed => {
                sink(CaptureEvent::Lost("captura: falló la espera".to_string()));
                break;
            }
            Woke::Event(_) | Woke::Timeout => {}
        }
        if let Err(message) = drain(&stream.reader, &mut sink) {
            sink(CaptureEvent::Lost(message));
            break;
        }
    }
    // SAFETY: an initialized client; stopping a stopped one is harmless.
    let _ = unsafe { stream.client.Stop() };
}

fn open_stream(mic_id: &str) -> Result<Stream, String> {
    let device = pick_device(mic_id)?;
    let raw = supports_raw(&device);
    // SAFETY: a live device; no activation parameters.
    let client: IAudioClient2 =
        unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(failed("no se pudo activar"))?;
    if raw {
        let properties = AudioClientProperties {
            cbSize: u32::try_from(std::mem::size_of::<AudioClientProperties>()).unwrap_or(16),
            bIsOffload: false.into(),
            eCategory: AudioCategory_Other,
            Options: AUDCLNT_STREAMOPTIONS_RAW,
        };
        // SAFETY: a live client, before Initialize, and a properties block of its size.
        unsafe { client.SetClientProperties(&properties) }.map_err(failed("sin modo RAW"))?;
    }
    let device_rate = mix_rate(&client).unwrap_or(RATE);
    let layout = mix_layout(&client);
    initialize(&client)?;
    let packet_ready = Event::new()?;
    // SAFETY: the stream was initialized to be driven by events; the event is kept
    // in the `Stream` as long as the client.
    unsafe { client.SetEventHandle(packet_ready.handle()) }.map_err(failed("sin evento"))?;
    // SAFETY: a service of an initialized client.
    let reader: IAudioCaptureClient =
        unsafe { client.GetService() }.map_err(failed("sin lector"))?;
    let client: IAudioClient = client.cast().map_err(failed("sin cliente"))?;
    if let Ok(id) = device_id(&device) {
        dictifex_domain::log_info!(
            "capture open on {id}: device {device_rate} Hz, {RATE} Hz mono f32, raw {raw}"
        );
        if let Some((channels, bits)) = layout {
            dictifex_domain::log_info!("the device mixes {channels} channels at {bits} bits");
        }
    }
    Ok(Stream {
        client,
        reader,
        packet_ready,
        info: CaptureInfo { device_rate, raw },
    })
}

/// The microphone with this id, or the default one when the id is empty.
fn pick_device(mic_id: &str) -> Result<IMMDevice, String> {
    let enumerator = enumerator()?;
    if mic_id.is_empty() {
        // SAFETY: a live enumerator.
        return unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
            .map_err(failed("sin micrófono predeterminado"));
    }
    let wide: Vec<u16> = mic_id.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: a live enumerator and a NUL-terminated id.
    unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
        .map_err(failed("el micrófono ya no está"))
}

/// Asks for 32 bit float, mono, 48 kHz and lets Windows convert (D2).
fn initialize(client: &IAudioClient2) -> Result<(), String> {
    let wanted = WAVEFORMATEX {
        wFormatTag: u16::try_from(WAVE_FORMAT_IEEE_FLOAT).unwrap_or(3),
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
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
            &wanted,
            None,
        )
    }
    .map_err(failed("el formato no se acepta"))
}

/// The channels and bits of the device's own mix, for the log; `None` when it cannot be read.
fn mix_layout(client: &IAudioClient2) -> Option<(u16, u16)> {
    // SAFETY: a live client; the format it returns is ours to free.
    let mix = unsafe { client.GetMixFormat() }.ok()?;
    // SAFETY: a valid format until it is freed below. The structure is packed: read by value.
    let format = unsafe { std::ptr::read_unaligned(mix) };
    // SAFETY: allocated by GetMixFormat, freed once and not used after.
    unsafe { CoTaskMemFree(Some(mix as *const _)) };
    Some((format.nChannels, format.wBitsPerSample))
}

/// The rate of the device's own mix, for the report; `None` when it cannot be read.
fn mix_rate(client: &IAudioClient2) -> Option<u32> {
    // SAFETY: a live client; the format it returns is ours to free.
    let mix = unsafe { client.GetMixFormat() }.ok()?;
    // SAFETY: a valid format until it is freed below. The structure is packed: read by value.
    let rate = unsafe { std::ptr::read_unaligned(mix) }.nSamplesPerSec;
    // SAFETY: allocated by GetMixFormat, freed once and not used after.
    unsafe { CoTaskMemFree(Some(mix as *const _)) };
    Some(rate)
}

/// Hands over every packet that is waiting.
fn drain(reader: &IAudioCaptureClient, sink: &mut CaptureSink) -> Result<(), String> {
    loop {
        // SAFETY: a live capture client.
        let next = unsafe { reader.GetNextPacketSize() }.map_err(|e| lost(&e))?;
        if next == 0 {
            return Ok(());
        }
        let mut data = std::ptr::null_mut::<u8>();
        let (mut frames, mut flags) = (0_u32, 0_u32);
        // SAFETY: places for the pointer, the count and the flags.
        unsafe { reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }
            .map_err(|e| lost(&e))?;
        if flags & (AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32) != 0 {
            sink(CaptureEvent::Discontinuity);
        }
        let samples = if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
            vec![0.0; frames as usize]
        } else {
            // SAFETY: the device gives `frames` mono f32 frames (the format we asked
            // for), aligned and readable until ReleaseBuffer.
            unsafe { std::slice::from_raw_parts(data.cast::<f32>(), frames as usize) }.to_vec()
        };
        // SAFETY: the frames of the GetBuffer just above.
        unsafe { reader.ReleaseBuffer(frames) }.map_err(|e| lost(&e))?;
        sink(CaptureEvent::Samples(samples));
    }
}

fn lost(error: &windows::core::Error) -> String {
    if error.code() == AUDCLNT_E_DEVICE_INVALIDATED {
        "Micrófono desconectado".to_string()
    } else {
        format!("captura: {error}")
    }
}
