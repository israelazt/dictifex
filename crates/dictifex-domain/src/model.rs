//! What the window paints: the whole state of the interface, built by the core and read
//! (never written) by the view.

use std::sync::Arc;

use crate::audio::SampleRange;
use crate::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use crate::events::NoiseDistance;
use crate::i18n::{Lang, LangMode, ThemeMode};
use crate::meter::Meter;
use crate::modes::{Listen, Mode};
use crate::peaks::Peaks;
use crate::ports::MicInfo;
use crate::take::TakeStatus;

/// A row of the takes panel.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeRow {
    pub id: u32,
    pub name: String,
    pub duration_samples: u64,
    pub status: TakeStatus,
}

/// The take that is open in the edit mode.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenView {
    pub id: u32,
    pub name: String,
    /// Like "0:42, grabada hoy a las 10:24".
    pub subtitle: String,
    pub duration_samples: u64,
    pub rate: u32,
    pub peaks: Arc<Peaks>,
    /// The peaks of the clean version, once it exists.
    pub clean_peaks: Option<Arc<Peaks>>,
    /// How far under the voice the noise is, before and after (decision C4).
    pub noise_distance: Option<NoiseDistance>,
}

/// The take being recorded.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordingView {
    pub number: u32,
    pub elapsed_samples: u64,
    pub peaks: Peaks,
}

/// A short notice and the moment it goes away.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub text: String,
    pub until_ms: u64,
}

/// A name being edited in the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renaming {
    pub id: u32,
    /// Why the name typed so far is refused.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Model {
    pub mode: Mode,
    /// The language the interface speaks now, and what was chosen for it and for the theme.
    pub lang: Lang,
    pub language: LangMode,
    pub theme: ThemeMode,
    pub project_name: String,
    /// The number the next take will have.
    pub next_number: u32,
    pub takes: Vec<TakeRow>,
    pub open: Option<OpenView>,
    pub listen: Listen,
    pub playing: bool,
    /// The sample under the playhead.
    pub position: usize,
    pub meter: Meter,
    pub now_ms: u64,
    pub recording: Option<RecordingView>,
    pub noise: NoiseChoice,
    pub echo: EchoChoice,
    pub character: CharacterChoice,
    pub volume: VolumeChoice,
    pub noise_range: Option<SampleRange>,
    pub noise_available: bool,
    /// Progress of a slow calculation, 0.0 to 1.0; `None` when there is none to show.
    pub processing: Option<f32>,
    /// A take is being read from disk (its title shows, its wave is still empty).
    pub loading: bool,
    /// The clean version is so far below its target that the gain stopped.
    pub too_quiet: bool,
    pub toast: Option<Toast>,
    pub mics: Vec<MicInfo>,
    pub mic: Option<String>,
    /// The input volume of the chosen microphone; `None` when the system does not say.
    pub mic_level: Option<f32>,
    pub panel_open: bool,
    pub renaming: Option<Renaming>,
    pub confirm_delete: Option<u32>,
}
