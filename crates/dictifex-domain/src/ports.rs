//! What the rest of the program needs from the system, said by what it needs
//! and not by how Windows (or another system) gives it. The real adapters live
//! in `dictifex-platform`; the tests use fakes.

use std::time::Duration;

/// The clock: a monotonic time to measure how long things take, and waiting.
pub trait Clock {
    /// Time since an arbitrary start; only differences mean something.
    fn monotonic(&self) -> Duration;
    /// Waits.
    fn sleep(&self, time: Duration);
}

// ---- Dictifex ports: every one answers `Result<_, String>` with a message that says what
// ---- failed. Those that live on other threads are `Send`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::audio::Audio;
use crate::local_date::LocalDateTime;
use crate::modes::Listen;
use crate::project::Project;
use crate::settings::Settings;

/// The local date and time, for "grabada hoy a las 10:24".
pub trait LocalTime: Send {
    fn now(&self) -> LocalDateTime;
}

/// An input device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicInfo {
    /// Identifies the device across runs.
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// The input devices of the system.
pub trait Microphones: Send {
    fn list(&self) -> Result<Vec<MicInfo>, String>;
}

/// The input volume of a microphone as the system keeps it, 0.0 to 1.0. It is the same slider
/// the sound settings of the system show, so changing it changes it for every program.
pub trait MicLevel: Send {
    fn get(&self, mic_id: &str) -> Result<f32, String>;
    fn set(&mut self, mic_id: &str, level: f32) -> Result<(), String>;
}

/// What an open microphone reports to its sink.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureEvent {
    /// Mono samples at 48 kHz.
    Samples(Vec<f32>),
    /// The system dropped audio.
    Discontinuity,
    /// The device is gone or the capture failed for good.
    Lost(String),
}

/// How a microphone was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureInfo {
    /// The rate the device works at before it is converted.
    pub device_rate: u32,
    /// Windows effects (AGC, noise suppression) are off.
    pub raw: bool,
}

/// Receives what the microphone captures, from the capture thread.
pub type CaptureSink = Box<dyn FnMut(CaptureEvent) + Send>;

/// Opening a microphone.
pub trait Capture: Send {
    fn open(&mut self, mic_id: &str, sink: CaptureSink) -> Result<CaptureInfo, String>;
    /// Stops the capture; it does nothing if none is open.
    fn close(&mut self);
}

/// A WAV file being written.
pub trait TakeWriter: Send {
    fn append(&mut self, samples: &[f32]) -> Result<(), String>;
    /// Makes what was appended safe on disk, header included.
    fn flush(&mut self) -> Result<(), String>;
    /// Closes the file as a finished take and returns its path.
    fn finish(self: Box<Self>) -> Result<PathBuf, String>;
    /// Throws away what was written (only a file this writer created).
    fn abort(self: Box<Self>) -> Result<(), String>;
}

/// The WAV files of the takes.
pub trait TakeFiles: Send {
    /// Starts writing the take that will be `path` (the file is `path` plus `.part` until it ends).
    fn begin(&mut self, path: &Path) -> Result<Box<dyn TakeWriter>, String>;
    fn read(&self, path: &Path) -> Result<Audio, String>;
    /// The `.part` files left in `dir` by a recording that did not end.
    fn orphans(&self, dir: &Path) -> Result<Vec<PathBuf>, String>;
    /// Turns a `.part` into a take and returns its path.
    fn recover(&mut self, part: &Path) -> Result<PathBuf, String>;
    /// Moves a take into `trash_dir`; never deletes it.
    fn to_trash(&mut self, path: &Path, trash_dir: &Path) -> Result<PathBuf, String>;
}

/// Writes the exported WAV (24 bits, mono).
pub trait Exporter: Send {
    fn write(&mut self, path: &Path, audio: &Audio) -> Result<(), String>;

    /// Whether there is already something at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// Whether `a` and `b` are the same file, however each one is written.
    fn same_file(&self, a: &Path, b: &Path) -> bool;
}

/// Plays a take, the original or the clean one, from the same position.
pub trait Player: Send {
    fn load(
        &mut self,
        rate: u32,
        original: Arc<[f32]>,
        clean: Option<Arc<[f32]>>,
    ) -> Result<(), String>;
    fn play(&mut self, from_sample: usize, source: Listen) -> Result<(), String>;
    fn pause(&mut self);
    /// Changes the source at the same sample, with a short crossfade.
    fn switch(&mut self, source: Listen);
    /// What is added to each version when it sounds, so that both are equally loud.
    fn set_gains(&mut self, original_db: f32, clean_db: f32);
    fn position(&self) -> usize;
    fn is_playing(&self) -> bool;
}

/// The project and the settings on disk.
pub trait ProjectStore: Send {
    fn load_settings(&self) -> Result<Settings, String>;
    fn save_settings(&mut self, settings: &Settings) -> Result<(), String>;
    /// The saved project, or a new one when there is none.
    fn load_project(&self) -> Result<Project, String>;
    fn save_project(&mut self, project: &Project) -> Result<(), String>;
    fn takes_dir(&self) -> PathBuf;
    fn trash_dir(&self) -> PathBuf;
}

/// Asks where to save the export.
pub trait SaveDialog: Send {
    /// The chosen path, or `None` if the user cancelled.
    fn ask(&mut self, suggested_name: &str, start_dir: Option<&Path>) -> Option<PathBuf>;
}
