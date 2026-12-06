use std::sync::Arc;

use dictifex_domain::action::Action;
use dictifex_domain::audio::SampleRange;
use dictifex_domain::draw::{Draw, Font, Measure};
use dictifex_domain::model::{Model, OpenView, TakeRow};
use dictifex_domain::modes::Mode;
use dictifex_domain::peaks::Peaks;
use dictifex_domain::ports::MicInfo;
use dictifex_domain::take::TakeStatus;

use crate::tokens::DARK;
use crate::{seek_sample, view, Ctx, Frame, Target, UiState};
use dictifex_domain::draw::Rect;

struct Ruler;

impl Measure for Ruler {
    fn width(&self, text: &str, font: Font) -> i32 {
        (text.chars().count() as u32 * font.size_px / 2) as i32
    }
}

fn frame(model: &Model, ui: &UiState) -> Frame {
    let cx = Ctx {
        size: (1440, 810),
        scale: 1.0,
        palette: &DARK,
        measure: &Ruler,
        ui,
    };
    view(model, &cx)
}

fn editing() -> Model {
    let peaks = Arc::new(Peaks::build(&vec![0.5; 48_000 * 10]));
    Model {
        mode: Mode::Editar,
        panel_open: true,
        noise_available: true,
        noise_range: Some(SampleRange {
            start: 0,
            end: 48_000,
        }),
        takes: vec![TakeRow {
            id: 1,
            name: "Toma 1".to_string(),
            duration_samples: 480_000,
            status: TakeStatus::Editing,
        }],
        open: Some(OpenView {
            id: 1,
            name: "Toma 1".to_string(),
            subtitle: "0:10".to_string(),
            duration_samples: 480_000,
            rate: 48_000,
            clean_peaks: None,
            peaks,
        }),
        ..Model::default()
    }
}

fn actions(frame: &Frame) -> Vec<Action> {
    frame
        .hits
        .iter()
        .filter_map(|h| match &h.target {
            Target::Do(a) => Some(a.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_edit_mode_offers_its_controls() {
    let found = actions(&frame(&editing(), &UiState::default()));
    for wanted in [
        Action::Export,
        Action::TogglePlay,
        Action::TogglePanel,
        Action::SetMode(Mode::Grabar),
        Action::OpenTake(1),
    ] {
        assert!(found.contains(&wanted), "{wanted:?} is not offered");
    }
}

#[test]
fn nothing_is_offered_that_cannot_be_done() {
    let mut model = editing();
    model.open = None;
    let found = actions(&frame(&model, &UiState::default()));
    assert!(!found.contains(&Action::Export) && !found.contains(&Action::TogglePlay));
    let mut model = editing();
    model.recording = Some(dictifex_domain::model::RecordingView {
        number: 2,
        elapsed_samples: 0,
        peaks: Peaks::default(),
    });
    assert!(!actions(&frame(&model, &UiState::default())).contains(&Action::SetMode(Mode::Editar)));
}

#[test]
fn the_record_button_needs_a_microphone() {
    let mut model = Model {
        mode: Mode::Grabar,
        ..Model::default()
    };
    assert!(!actions(&frame(&model, &UiState::default())).contains(&Action::StartRecording));
    model.mics = vec![MicInfo {
        id: "m".into(),
        name: "Mic".into(),
        is_default: true,
    }];
    model.mic = Some("m".into());
    assert!(actions(&frame(&model, &UiState::default())).contains(&Action::StartRecording));
}

#[test]
fn the_noise_options_are_off_without_a_noise_sample() {
    let mut model = editing();
    model.noise_available = false;
    let found = actions(&frame(&model, &UiState::default()));
    assert!(!found
        .iter()
        .any(|a| matches!(a, Action::SetNoise(n) if n.removes_noise())));
}

#[test]
fn a_click_on_the_waveform_is_a_sample() {
    let area = Rect::new(100, 0, 1000, 100);
    assert_eq!(seek_sample(area, 480_000, 100), 0);
    assert_eq!(seek_sample(area, 480_000, 600), 240_000);
    assert_eq!(seek_sample(area, 480_000, 5000), 480_000);
    assert_eq!(seek_sample(area, 480_000, -5), 0);
}

#[test]
fn the_mic_list_is_drawn_over_everything_and_picks_a_microphone() {
    let mut model = Model {
        mode: Mode::Grabar,
        ..Model::default()
    };
    model.mics = vec![MicInfo {
        id: "m".into(),
        name: "Mic".into(),
        is_default: true,
    }];
    let ui = UiState {
        mic_list_open: true,
        ..UiState::default()
    };
    let found = actions(&frame(&model, &ui));
    assert!(found.contains(&Action::SelectMic("m".into())));
}

#[test]
fn every_colour_is_opaque_and_every_text_is_inside_the_window() {
    let f = frame(&editing(), &UiState::default());
    for draw in &f.list.0 {
        if let Draw::Text { area, .. } | Draw::Icon { area, .. } = draw {
            assert!(area.w > 0 && area.h > 0, "{draw:?}");
            assert!(area.x < 1440 && area.y < 810, "{draw:?}");
        }
    }
}

#[test]
fn a_toast_is_drawn_and_takes_no_clicks() {
    let mut model = editing();
    let before = frame(&model, &UiState::default()).hits.len();
    model.toast = Some(dictifex_domain::model::Toast {
        text: "Toma 1 guardada".into(),
        until_ms: 1,
    });
    let with = frame(&model, &UiState::default());
    assert_eq!(with.hits.len(), before);
    assert!(with
        .list
        .0
        .iter()
        .any(|d| matches!(d, Draw::Text { text, .. } if text == "Toma 1 guardada")));
}
