//! The made-up data of the snapshots.

use std::sync::Arc;

use dictifex_domain::action::Action;
use dictifex_domain::audio::SampleRange;
use dictifex_domain::choices::{NoiseChoice, VolumeChoice};
use dictifex_domain::events::NoiseDistance;
use dictifex_domain::meter::Meter;
use dictifex_domain::model::{Model, OpenView, RecordingView, TakeRow};
use dictifex_domain::modes::{Listen, Mode};
use dictifex_domain::peaks::Peaks;
use dictifex_domain::ports::MicInfo;
use dictifex_domain::take::TakeStatus;
use dictifex_ui::{FocusKey, UiState};

const RATE: u32 = 48_000;

/// Something like speech: phrases with pauses between them.
fn speech(seconds: usize) -> Vec<f32> {
    (0..seconds * RATE as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let phrase = ((t * 0.9).sin() * (t * 2.3).cos()).abs();
            let gate = if (t % 9.0) > 7.2 { 0.02 } else { 1.0 };
            let quiet_start = if t < 3.0 { 0.04 } else { 1.0 };
            (t * 700.0).sin() * 0.7 * phrase * gate * quiet_start
        })
        .collect()
}

fn takes() -> Vec<TakeRow> {
    let row = |id, name: &str, secs: u64, status| TakeRow {
        id,
        name: name.to_string(),
        duration_samples: secs * u64::from(RATE),
        status,
    };
    vec![
        row(1, "Toma 1", 38, TakeStatus::Unprocessed),
        row(2, "Toma 2", 44, TakeStatus::Cleaned(VolumeChoice::VozEnOff)),
        row(3, "Toma 3", 42, TakeStatus::Editing),
    ]
}

fn base() -> Model {
    Model {
        project_name: "[Tu voz en off]".to_string(),
        next_number: 4,
        takes: takes(),
        panel_open: true,
        mics: vec![MicInfo {
            id: "mic".to_string(),
            name: "[Tu micrófono]".to_string(),
            is_default: true,
        }],
        mic: Some("mic".to_string()),
        mic_level: Some(0.72),
        noise_available: true,
        ..Model::default()
    }
}

fn editing(silence: bool) -> Model {
    let samples = speech(42);
    let peaks = Arc::new(Peaks::build(&samples));
    let mut model = base();
    model.mode = Mode::Editar;
    model.listen = Listen::Limpio;
    model.noise = NoiseChoice::Medio;
    model.position = 8 * RATE as usize;
    model.noise_available = silence;
    model.noise_range = silence.then_some(SampleRange {
        start: 0,
        end: 3 * RATE as usize,
    });
    model.open = Some(OpenView {
        id: 3,
        name: "Toma 3".to_string(),
        subtitle: "0:42, grabada hoy a las 10:24".to_string(),
        duration_samples: 42 * u64::from(RATE),
        rate: RATE,
        clean_peaks: Some(Arc::clone(&peaks)),
        noise_distance: silence.then_some(NoiseDistance {
            before_db: 38.0,
            after_db: 52.0,
        }),
        peaks,
    });
    model
}

fn recording(active: bool) -> Model {
    let mut model = base();
    model.mode = Mode::Grabar;
    model.takes.pop();
    if active {
        let samples = speech(87);
        let mut meter = Meter::new();
        meter.feed(-5.0, 1000);
        model.now_ms = 1000;
        model.meter = meter;
        model.recording = Some(RecordingView {
            number: 4,
            elapsed_samples: 87 * u64::from(RATE),
            peaks: Peaks::build(&samples),
        });
    }
    model
}

fn settings() -> Model {
    let mut model = editing(true);
    model.mode = Mode::Ajustes;
    model
}

pub fn scene(name: &str) -> Option<(Model, UiState)> {
    // The two scenes of the keyboard focus: on the primary button and on an option.
    let focus = match name {
        "foco-exportar" => Some(FocusKey::Do(Action::Export)),
        "foco-opcion" => Some(FocusKey::Do(Action::SetNoise(NoiseChoice::Medio))),
        _ => None,
    };
    let model = match name {
        "foco-exportar" | "foco-opcion" => editing(true),
        "grabar" => recording(false),
        "grabando" => recording(true),
        "editar" => editing(true),
        "editar-sin-silencio" => editing(false),
        "ajustes" => settings(),
        _ => return None,
    };
    let ui = UiState {
        focus_visible: focus.is_some(),
        focus,
        ..UiState::default()
    };
    Some((model, ui))
}
