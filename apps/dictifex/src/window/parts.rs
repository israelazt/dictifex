//! Small pieces of the window that are not about events: the real adapters of the ports and the
//! frame statistics of the log.

use std::time::{Duration, Instant};
use winit::dpi::PhysicalSize;
use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
use winit::window::{Icon, WindowAttributes};

use dictifex_app::core::Ports;
use dictifex_domain::settings::initial_window;
use dictifex_domain::{log_info, log_warn};
use dictifex_platform::{
    data_folder, open_log, system_lang, HoundExporter, HoundTakeFiles, JsonProjectStore,
    SystemClock, WasapiCapture, WasapiMicLevel, WasapiMicrophones, WasapiPlayer, WindowsLocalTime,
    WindowsSaveDialog,
};
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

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
        system_lang: system_lang(),
    })
}

/// Shows the log of the app.
pub fn show_log() {
    if let Err(error) = data_folder().and_then(|folder| open_log(&folder)) {
        log_warn!("no se pudo abrir el registro: {error}");
    }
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

/// The size the window opens with: the saved one, kept inside the main screen (decision C8).
pub fn first_size(event_loop: &ActiveEventLoop, saved: Option<(u32, u32)>) -> (u32, u32) {
    // The screen without the task bar is not known here; the whole screen is close enough.
    let screen = event_loop
        .primary_monitor()
        .map_or((u32::MAX, u32::MAX), |monitor| {
            let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
            (size.width as u32, size.height as u32)
        });
    initial_window(saved, screen)
}

/// The size to remember when the window closes; `None` when it is maximized or minimized, which
/// say nothing about how big the user wants it.
pub fn remembered_size(window: &Window) -> Option<(u32, u32)> {
    if window.is_maximized() || window.is_minimized().unwrap_or(false) {
        return None;
    }
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    Some((size.width.round() as u32, size.height.round() as u32))
}

/// The icon of the taskbar and of Alt+Tab, from the resource `build.rs` puts in the program.
pub fn with_icon(attributes: WindowAttributes) -> WindowAttributes {
    // 32 px: up to that size the resource holds the simplified drawing.
    let icon = Icon::from_resource(1, Some(PhysicalSize::new(32, 32))).ok();
    attributes
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
}
