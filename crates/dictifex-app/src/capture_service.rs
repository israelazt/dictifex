//! Keeps the microphone open, feeds the level meter and hands the audio to whoever records
//! (D4, D6). The capture thread only drops packets in a bounded channel; `pump` empties it
//! from the writer thread.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

use dictifex_domain::meter::Meter;
use dictifex_domain::ports::{Capture, CaptureEvent, CaptureInfo};
use dictifex_dsp::level::peak_db;

/// Packets the channel holds before the capture thread starts losing them: about 40 s of the
/// usual 10 ms packets, so a window thread that stalls (dragging the window, a slow frame) does not
/// cost audio.
const CHANNEL_PACKETS: usize = 4096;
/// The meter reports a change at most this often.
const METER_EVERY_MS: u64 = 33;
/// Samples of a block of 10 ms at 48 kHz, the unit of the meter.
const BLOCK: usize = 480;

/// What one `pump` found.
#[derive(Debug, Default, PartialEq)]
pub struct Drained {
    /// Audio in the order it was captured.
    pub chunks: Vec<Vec<f32>>,
    /// Packets that the system or the channel dropped.
    pub discontinuities: usize,
    /// The device went away, and why.
    pub lost: Option<String>,
    /// The meter changed and enough time has passed to tell the interface.
    pub meter_changed: bool,
}

pub struct CaptureService {
    capture: Box<dyn Capture>,
    tx: SyncSender<CaptureEvent>,
    rx: Receiver<CaptureEvent>,
    dropped: Arc<AtomicUsize>,
    lost: Arc<Mutex<Option<String>>>,
    meter: Meter,
    last_meter_ms: Option<u64>,
}

impl CaptureService {
    pub fn new(capture: Box<dyn Capture>) -> Self {
        let (tx, rx) = sync_channel(CHANNEL_PACKETS);
        Self {
            capture,
            tx,
            rx,
            dropped: Arc::default(),
            lost: Arc::default(),
            meter: Meter::new(),
            last_meter_ms: None,
        }
    }

    /// Opens the microphone `mic_id`; whatever was open before is closed.
    pub fn open(&mut self, mic_id: &str) -> Result<CaptureInfo, String> {
        self.close();
        let tx = self.tx.clone();
        let dropped = Arc::clone(&self.dropped);
        let lost = Arc::clone(&self.lost);
        let sink = move |event: CaptureEvent| {
            if let CaptureEvent::Lost(why) = &event {
                if let Ok(mut slot) = lost.lock() {
                    *slot = Some(why.clone());
                }
            }
            if tx.try_send(event).is_err() {
                dropped.fetch_add(1, Ordering::Relaxed);
            }
        };
        self.capture.open(mic_id, Box::new(sink))
    }

    /// Closes the microphone and forgets what was waiting.
    pub fn close(&mut self) {
        self.capture.close();
        while self.rx.try_recv().is_ok() {}
        self.dropped.store(0, Ordering::Relaxed);
        if let Ok(mut slot) = self.lost.lock() {
            *slot = None;
        }
        self.meter = Meter::new();
    }

    /// The meter as of the last `pump`.
    pub fn meter(&self) -> &Meter {
        &self.meter
    }

    /// Takes what the capture thread left, feeds the meter and returns the audio.
    pub fn pump(&mut self, now_ms: u64) -> Drained {
        let mut drained = Drained::default();
        while let Ok(event) = self.rx.try_recv() {
            match event {
                CaptureEvent::Samples(samples) => {
                    for block in samples.chunks(BLOCK) {
                        self.meter.feed(peak_db(block), now_ms);
                    }
                    drained.chunks.push(samples);
                }
                CaptureEvent::Discontinuity => drained.discontinuities += 1,
                CaptureEvent::Lost(_) => {}
            }
        }
        drained.discontinuities += self.dropped.swap(0, Ordering::Relaxed);
        drained.lost = self.lost.lock().ok().and_then(|mut slot| slot.take());
        let due = self
            .last_meter_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= METER_EVERY_MS);
        if due && !drained.chunks.is_empty() {
            self.last_meter_ms = Some(now_ms);
            drained.meter_changed = true;
        }
        drained
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeCapture;

    fn service() -> (CaptureService, FakeCapture) {
        let fake = FakeCapture::default();
        (CaptureService::new(Box::new(fake.clone())), fake)
    }

    #[test]
    fn what_the_capture_thread_pushes_comes_out_of_pump_in_order() {
        let (mut service, fake) = service();
        service.open("mic").unwrap();
        fake.push(CaptureEvent::Samples(vec![0.1; 480]));
        fake.push(CaptureEvent::Discontinuity);
        fake.push(CaptureEvent::Samples(vec![0.2; 480]));
        let drained = service.pump(0);
        assert_eq!(drained.chunks.len(), 2);
        assert_eq!(drained.chunks[1][0], 0.2);
        assert_eq!(drained.discontinuities, 1);
        assert!(drained.lost.is_none());
    }

    #[test]
    fn the_meter_follows_the_peaks_of_the_audio() {
        let (mut service, fake) = service();
        service.open("mic").unwrap();
        fake.push(CaptureEvent::Samples(vec![0.5; 480]));
        service.pump(0);
        assert_eq!(service.meter().lit(0), 21);
        assert!((service.meter().recent_max(0) + 6.02).abs() < 0.01);
    }

    #[test]
    fn the_meter_is_reported_at_most_30_times_in_a_second_of_10_ms_packets() {
        let (mut service, fake) = service();
        service.open("mic").unwrap();
        let mut reports = 0;
        for step in 0..100 {
            fake.push(CaptureEvent::Samples(vec![0.1; 480]));
            reports += usize::from(service.pump(step * 10).meter_changed);
        }
        assert!((20..=30).contains(&reports), "{reports}");
    }

    #[test]
    fn a_full_channel_counts_the_packets_it_lost() {
        let (mut service, fake) = service();
        service.open("mic").unwrap();
        for _ in 0..CHANNEL_PACKETS + 6 {
            fake.push(CaptureEvent::Samples(vec![0.0; 10]));
        }
        let drained = service.pump(0);
        assert_eq!(drained.chunks.len(), CHANNEL_PACKETS);
        assert_eq!(drained.discontinuities, 6);
    }

    #[test]
    fn a_lost_device_is_reported_even_if_the_channel_is_full() {
        let (mut service, fake) = service();
        service.open("mic").unwrap();
        for _ in 0..CHANNEL_PACKETS + 6 {
            fake.push(CaptureEvent::Samples(vec![0.0; 10]));
        }
        fake.push(CaptureEvent::Lost("desconectado".into()));
        assert_eq!(service.pump(0).lost.as_deref(), Some("desconectado"));
        assert!(service.pump(1).lost.is_none());
    }

    #[test]
    fn closing_closes_the_microphone_and_clears_the_meter() {
        let (mut service, fake) = service();
        service.open("mic").unwrap();
        fake.push(CaptureEvent::Samples(vec![0.9; 480]));
        service.pump(0);
        service.close();
        assert!(!fake.is_open());
        assert_eq!(service.meter().lit(0), 0);
    }

    #[test]
    fn a_microphone_that_cannot_be_opened_is_an_error() {
        let (mut service, fake) = service();
        fake.fail_next("ocupado");
        assert_eq!(service.open("mic"), Err("ocupado".to_string()));
    }
}
