//! Small pieces of the window that are not about events: the real adapters of the ports and the
//! frame statistics of the log.

use std::time::{Duration, Instant};

use dictifex_app::core::Ports;
use dictifex_domain::log_info;
use dictifex_platform::{
    data_folder, HoundExporter, HoundTakeFiles, JsonProjectStore, SystemClock, WasapiCapture,
    WasapiMicLevel, WasapiMicrophones, WasapiPlayer, WindowsLocalTime, WindowsSaveDialog,
};

/// The real adapters of every port.
pub fn ports() -> Result<Ports, String> {
    let root = data_folder()?;
    Ok(Ports {
        clock: Box::new(SystemClock::new()),
        time: Box::new(WindowsLocalTime),
        microphones: Box::new(WasapiMicrophones::new()),
        mic_level: Box::new(WasapiMicLevel::new()),
        capture: Box::new(WasapiCapture::new()),
        files: Box::new(HoundTakeFiles::new()),
        exporter: Box::new(HoundExporter::new()),
        player: Box::new(WasapiPlayer::new()),
        store: Box::new(JsonProjectStore::new(root)),
        dialog: Box::new(WindowsSaveDialog::new()),
    })
}

/// What the frames of the last seconds cost, written to the log while something moves.
pub struct Stats {
    since: Instant,
    frames: u32,
    worst: Duration,
    spent: Duration,
}

impl Stats {
    pub fn new() -> Self {
        Self {
            since: Instant::now(),
            frames: 0,
            worst: Duration::ZERO,
            spent: Duration::ZERO,
        }
    }

    pub fn add(&mut self, frame: Duration) {
        self.frames += 1;
        self.worst = self.worst.max(frame);
        self.spent += frame;
        if self.since.elapsed() >= Duration::from_secs(3) {
            let secs = self.since.elapsed().as_secs_f32();
            log_info!(
                "{:.0} frames per second, {:?} on average and {:?} the worst",
                self.frames as f32 / secs,
                self.spent / self.frames.max(1),
                self.worst
            );
            *self = Self::new();
        }
    }
}
