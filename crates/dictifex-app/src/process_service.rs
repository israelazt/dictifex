//! Computes the clean version of the open take without blocking the window (D11, D16): it
//! waits 150 ms after the last change, cancels the calculation in progress, runs the chain on
//! its own thread and reports the progress only if it takes more than 300 ms.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use dictifex_domain::audio::{Audio, SampleRange};
use dictifex_domain::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use dictifex_domain::events::{AppEvent, CleanResult, NoiseDistance};
use dictifex_domain::peaks::Peaks;
use dictifex_domain::{log_error, log_warn};
use dictifex_dsp::chain::{self, ChainOutput, ChainSettings};
use dictifex_dsp::dereverb::EchoLevel;
use dictifex_dsp::level::rms_db;
use dictifex_dsp::noise_level::NoiseLevel;
use dictifex_dsp::silence::first_silence;
use dictifex_dsp::target::{ab_gains, Target};
use dictifex_dsp::voice::Character;

/// A change waits this long for another one before the calculation starts.
const DEBOUNCE_MS: u64 = 150;
/// The progress is shown only for calculations that last longer than this.
const SHOW_PROGRESS_AFTER_MS: u64 = 300;
/// What the chain answers when it is cancelled.
const CANCELLED: &str = "cancelado";

/// What the user chose for the take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessSettings {
    pub noise: NoiseChoice,
    pub echo: EchoChoice,
    pub character: CharacterChoice,
    pub volume: VolumeChoice,
}

/// The function that runs the chain; the real one is `dictifex_dsp::chain::run`.
pub type ChainFn = Arc<
    dyn Fn(
            &[f32],
            u32,
            &ChainSettings,
            Option<&[f32]>,
            &mut dyn FnMut(f32),
            &AtomicBool,
        ) -> Result<ChainOutput, String>
        + Send
        + Sync,
>;

pub(crate) fn noise_level(choice: NoiseChoice) -> Option<NoiseLevel> {
    match choice {
        NoiseChoice::No => None,
        NoiseChoice::Suave => Some(NoiseLevel::Suave),
        NoiseChoice::Medio => Some(NoiseLevel::Medio),
        NoiseChoice::Fuerte => Some(NoiseLevel::Fuerte),
    }
}

pub(crate) fn echo_level(choice: EchoChoice) -> Option<EchoLevel> {
    match choice {
        EchoChoice::No => None,
        EchoChoice::Suave => Some(EchoLevel::Suave),
        EchoChoice::Medio => Some(EchoLevel::Medio),
        EchoChoice::Fuerte => Some(EchoLevel::Fuerte),
    }
}

pub(crate) fn character_of(choice: CharacterChoice) -> Option<Character> {
    match choice {
        CharacterChoice::Natural => None,
        CharacterChoice::Calida => Some(Character::Calida),
        CharacterChoice::Radio => Some(Character::Radio),
    }
}

pub(crate) fn target(choice: VolumeChoice) -> Target {
    match choice {
        VolumeChoice::VozEnOff => Target::VozEnOff,
        VolumeChoice::Video => Target::Video,
        VolumeChoice::Emision => Target::Emision,
    }
}

struct Pending {
    settings: ProcessSettings,
    due_ms: u64,
}

struct Job {
    cancel: Arc<AtomicBool>,
    /// The progress as the bits of an `f32`.
    progress: Arc<AtomicU32>,
    result: Receiver<Result<CleanResult, String>>,
    started_ms: u64,
    last_percent: Option<u32>,
}

pub struct ProcessService {
    run: ChainFn,
    audio: Option<Audio>,
    noise_range: Option<SampleRange>,
    pending: Option<Pending>,
    job: Option<Job>,
}

impl Default for ProcessService {
    fn default() -> Self {
        Self::new(Arc::new(chain::run))
    }
}

impl ProcessService {
    pub fn new(run: ChainFn) -> Self {
        Self {
            run,
            audio: None,
            noise_range: None,
            pending: None,
            job: None,
        }
    }

    /// A take was opened: forget the previous one and look for its noise sample (D11).
    pub fn open(&mut self, audio: Audio) {
        self.cancel();
        self.pending = None;
        self.noise_range = first_silence(&audio.samples, audio.rate).map(SampleRange::from);
        self.audio = Some(audio);
    }

    /// The take is gone (another one is being read): nothing of it is calculated or answered.
    pub fn close(&mut self) {
        self.cancel();
        self.pending = None;
        self.noise_range = None;
        self.audio = None;
    }

    /// The stretch the noise is learned from, if the take has a silence.
    pub fn noise_range(&self) -> Option<SampleRange> {
        self.noise_range
    }

    /// Whether "Suave", "Medio" and "Fuerte" can be chosen.
    pub fn noise_available(&self) -> bool {
        self.noise_range.is_some()
    }

    /// The settings as they will be applied: without a noise sample there is no noise removal.
    pub fn effective(&self, settings: ProcessSettings) -> ProcessSettings {
        let noise = if self.noise_available() {
            settings.noise
        } else {
            NoiseChoice::No
        };
        ProcessSettings { noise, ..settings }
    }

    /// The user changed an option: the calculation starts if 150 ms pass without another change.
    pub fn request(&mut self, settings: ProcessSettings, now_ms: u64) {
        self.pending = Some(Pending {
            settings,
            due_ms: now_ms + DEBOUNCE_MS,
        });
    }

    /// Like `request`, without the wait: for a take that was just opened.
    pub fn request_now(&mut self, settings: ProcessSettings, now_ms: u64) {
        self.pending = Some(Pending {
            settings,
            due_ms: now_ms,
        });
    }

    /// When the window should call `poll` next to start a waiting calculation.
    pub fn next_deadline(&self) -> Option<u64> {
        self.pending.as_ref().map(|p| p.due_ms)
    }

    /// A calculation is waiting or running.
    pub fn is_busy(&self) -> bool {
        self.pending.is_some() || self.job.is_some()
    }

    /// Starts what is due, and tells what the running calculation did.
    pub fn poll(&mut self, now_ms: u64) -> Vec<AppEvent> {
        if self.pending.as_ref().is_some_and(|p| now_ms >= p.due_ms) {
            if let Some(pending) = self.pending.take() {
                self.start(pending.settings, now_ms);
            }
        }
        let Some(job) = self.job.as_mut() else {
            return Vec::new();
        };
        match job.result.try_recv() {
            Ok(Ok(result)) => {
                self.job = None;
                vec![AppEvent::ProcessDone(result)]
            }
            Ok(Err(error)) if error == CANCELLED => {
                self.job = None;
                Vec::new()
            }
            Ok(Err(error)) => {
                log_warn!("no se pudo calcular la versión limpia: {error}");
                self.job = None;
                vec![AppEvent::ProcessFailed(error)]
            }
            Err(TryRecvError::Disconnected) => {
                log_error!("el cálculo de la versión limpia terminó sin respuesta");
                self.job = None;
                vec![AppEvent::ProcessFailed(
                    "el cálculo se interrumpió".to_string(),
                )]
            }
            Err(TryRecvError::Empty) => progress_event(job, now_ms).into_iter().collect(),
        }
    }

    fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn start(&mut self, settings: ProcessSettings, now_ms: u64) {
        self.cancel();
        let Some(audio) = self.audio.clone() else {
            return;
        };
        let settings = self.effective(settings);
        let sample = self
            .noise_range
            .map(|r| audio.samples[r.start..r.end.min(audio.len())].to_vec());
        let chain_settings = ChainSettings {
            noise: noise_level(settings.noise),
            echo: echo_level(settings.echo),
            character: character_of(settings.character),
            target: target(settings.volume),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0));
        let (sender, result) = channel();
        let run = Arc::clone(&self.run);
        let (thread_cancel, thread_progress) = (Arc::clone(&cancel), Arc::clone(&progress));
        let noise_range = self.noise_range;
        std::thread::spawn(move || {
            let mut report = |p: f32| thread_progress.store(p.to_bits(), Ordering::Relaxed);
            let output = run(
                &audio.samples,
                audio.rate,
                &chain_settings,
                sample.as_deref(),
                &mut report,
                &thread_cancel,
            );
            // The receiver is gone when a newer calculation replaced this one.
            let _ = sender.send(output.map(|output| {
                let distance = noise_range.and_then(|r| noise_distance(&audio.samples, &output, r));
                clean_result(output, distance)
            }));
        });
        self.job = Some(Job {
            cancel,
            progress,
            result,
            started_ms: now_ms,
            last_percent: None,
        });
    }
}

/// How far under the voice the noise sample is, before and after the chain; `None` when either
/// cannot be measured.
pub(crate) fn noise_distance(
    original: &[f32],
    output: &ChainOutput,
    range: SampleRange,
) -> Option<NoiseDistance> {
    fn span(samples: &[f32], range: SampleRange) -> Option<&[f32]> {
        samples.get(range.start..range.end.min(samples.len()))
    }
    let before_db = output.before.integrated_lufs - rms_db(span(original, range)?);
    let after_db = output.after.integrated_lufs - rms_db(span(&output.samples, range)?);
    (before_db.is_finite() && after_db.is_finite()).then_some(NoiseDistance {
        before_db,
        after_db,
    })
}

fn clean_result(output: ChainOutput, noise_distance: Option<NoiseDistance>) -> CleanResult {
    let gains = ab_gains(&output.before, output.after.integrated_lufs);
    CleanResult {
        peaks: Arc::new(Peaks::build(&output.samples)),
        samples: output.samples.into(),
        lufs_before: output.before.integrated_lufs,
        lufs_after: output.after.integrated_lufs,
        true_peak_after: output.after.true_peak_db,
        gain_capped: output.gain_capped,
        original_gain_db: gains.original_db,
        clean_gain_db: gains.clean_db,
        noise_distance,
    }
}

/// The progress, in steps of 1 %, once the calculation is slow enough to show it.
fn progress_event(job: &mut Job, now_ms: u64) -> Option<AppEvent> {
    if now_ms.saturating_sub(job.started_ms) < SHOW_PROGRESS_AFTER_MS {
        return None;
    }
    let value = f32::from_bits(job.progress.load(Ordering::Relaxed));
    let percent = (value * 100.0) as u32;
    if job.last_percent == Some(percent) {
        return None;
    }
    job.last_percent = Some(percent);
    Some(AppEvent::ProcessProgress(percent as f32 / 100.0))
}

#[cfg(test)]
mod tests;
