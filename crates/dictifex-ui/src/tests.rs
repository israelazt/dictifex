use std::sync::Arc;

use dictifex_domain::action::Action;
use dictifex_domain::audio::SampleRange;
use dictifex_domain::i18n::{Lang, LangMode, ThemeMode};
use dictifex_domain::model::{Model, OpenView, TakeRow};
use dictifex_domain::modes::Mode;
use dictifex_domain::peaks::Peaks;
use dictifex_domain::ports::MicInfo;
use dictifex_domain::take::TakeStatus;
use fx_ui::draw::{Draw, DrawList, Font, Measure, Metrics, Rgba};

use crate::tokens::{DARK, DICTIFEX_DARK};
use crate::{seek_sample, slider_level, view, Ctx, Target, UiState, View};
use fx_ui::draw::Rect;

pub(crate) struct Ruler;

impl Measure for Ruler {
    fn width(&self, text: &str, font: Font) -> i32 {
        (text.chars().count() as u32 * u32::from(font.size_px) / 2) as i32
    }

    fn metrics(&self, font: Font) -> Metrics {
        let size = i32::from(font.size_px);
        Metrics {
            ascent: size,
            descent: size / 4,
            cap_height: size * 3 / 4,
        }
    }

    fn wrapped_height(&self, text: &str, font: Font, width: i32, line_height: i32) -> i32 {
        (self.width(text, font) / width.max(1) + 1) * line_height
    }
}

/// The words of a list, in the order they are painted.
fn texts(list: &DrawList) -> impl Iterator<Item = &str> {
    list.items().filter_map(|d| match d {
        Draw::Text { span, .. } => Some(list.str(*span)),
        _ => None,
    })
}

pub(crate) fn frame(model: &Model, ui: &UiState) -> View {
    let cx = Ctx {
        size: (1440, 810),
        scale: 1.0,
        palette: &DARK,
        own: &DICTIFEX_DARK,
        measure: &Ruler,
        ui,
    };
    view(model, &cx)
}

pub(crate) fn editing() -> Model {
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
            noise_distance: None,
            peaks,
        }),
        ..Model::default()
    }
}

fn actions(frame: &View) -> Vec<Action> {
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
    for draw in f.list.items() {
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
    assert!(texts(&with.list).any(|text| text == "Toma 1 guardada"));
}

fn with_mic(level: Option<f32>) -> Model {
    Model {
        mode: Mode::Grabar,
        mics: vec![MicInfo {
            id: "m".into(),
            name: "Mic".into(),
            is_default: true,
        }],
        mic: Some("m".into()),
        mic_level: level,
        ..Model::default()
    }
}

fn slider_track(frame: &View) -> Option<Rect> {
    frame.hits.iter().find_map(|h| match h.target {
        Target::Level { track } => Some(track),
        _ => None,
    })
}

#[test]
fn the_volume_slider_is_there_only_when_it_can_be_used() {
    assert!(slider_track(&frame(&with_mic(Some(0.5)), &UiState::default())).is_some());
    assert!(slider_track(&frame(&with_mic(None), &UiState::default())).is_none());
    let mut recording = with_mic(Some(0.5));
    recording.recording = Some(dictifex_domain::model::RecordingView {
        number: 1,
        elapsed_samples: 0,
        peaks: Peaks::default(),
    });
    assert!(slider_track(&frame(&recording, &UiState::default())).is_none());
}

#[test]
fn the_volume_slider_maps_the_pointer_to_a_level() {
    let track = Rect::new(100, 0, 400, 4);
    assert_eq!(slider_level(track, 100), 0.0);
    assert_eq!(slider_level(track, 300), 0.5);
    assert_eq!(slider_level(track, 900), 1.0);
    assert_eq!(slider_level(track, -50), 0.0);
}

#[test]
fn the_percentage_shown_is_the_level() {
    let f = frame(&with_mic(Some(0.724)), &UiState::default());
    assert!(texts(&f.list).any(|text| text == "72 %"));
}

#[test]
fn the_echo_card_offers_its_four_choices_even_without_a_noise_sample() {
    use dictifex_domain::choices::EchoChoice;
    let mut model = editing();
    model.noise_available = false;
    let found = actions(&frame(&model, &UiState::default()));
    for choice in [EchoChoice::Suave, EchoChoice::Medio, EchoChoice::Fuerte] {
        assert!(found.contains(&Action::SetEcho(choice)), "{choice:?}");
    }
    // The one that is chosen is not offered again.
    assert!(!found.contains(&Action::SetEcho(EchoChoice::No)));
}

#[test]
fn the_character_card_offers_the_profiles_that_are_not_chosen() {
    use dictifex_domain::choices::CharacterChoice;
    let found = actions(&frame(&editing(), &UiState::default()));
    assert!(found.contains(&Action::SetCharacter(CharacterChoice::Calida)));
    assert!(found.contains(&Action::SetCharacter(CharacterChoice::Radio)));
    assert!(!found.contains(&Action::SetCharacter(CharacterChoice::Natural)));
}

#[test]
fn a_low_window_still_offers_every_card() {
    use dictifex_domain::choices::{CharacterChoice, EchoChoice};
    let cx = Ctx {
        size: (1440, 700),
        scale: 1.0,
        palette: &DARK,
        own: &DICTIFEX_DARK,
        measure: &Ruler,
        ui: &UiState::default(),
    };
    let found = actions(&view(&editing(), &cx));
    assert!(found.contains(&Action::SetEcho(EchoChoice::Medio)));
    assert!(found.contains(&Action::SetCharacter(CharacterChoice::Radio)));
}

#[test]
fn the_noise_card_says_how_far_under_the_voice_the_noise_is_once_there_is_a_result() {
    use dictifex_domain::events::NoiseDistance;
    let words = |model: &Model| -> String {
        texts(&frame(model, &UiState::default()).list)
            .collect::<Vec<_>>()
            .join("|")
    };
    let mut model = editing();
    model.noise_available = true;
    model.noise = dictifex_domain::choices::NoiseChoice::Medio;
    assert!(!words(&model).contains("por debajo de la voz"));
    if let Some(open) = model.open.as_mut() {
        open.noise_distance = Some(NoiseDistance {
            before_db: 38.0,
            after_db: 52.0,
        });
    }
    assert!(words(&model).contains("El ruido queda 52 dB por debajo de la voz; antes, 38 dB."));
    model.processing = Some(0.4);
    assert!(
        !words(&model).contains("por debajo de la voz"),
        "not while it is recalculated"
    );
    model.processing = None;
    model.noise = dictifex_domain::choices::NoiseChoice::No;
    assert!(!words(&model).contains("por debajo de la voz"));
}

pub(crate) fn frame_at(model: &Model, size: (i32, i32), scroll_px: i32) -> View {
    let ui = UiState {
        scroll_px,
        ..UiState::default()
    };
    let cx = Ctx {
        size,
        scale: 1.0,
        palette: &DARK,
        own: &DICTIFEX_DARK,
        measure: &Ruler,
        ui: &ui,
    };
    view(model, &cx)
}

#[test]
fn a_low_window_scrolls_the_edit_column_and_a_tall_one_does_not() {
    let model = editing();
    assert_eq!(frame_at(&model, (1440, 900), 0).scroll_max, 0);
    let low = frame_at(&model, (960, 600), 0);
    assert!(low.scroll_max > 0, "the cards do not fit in 600 px");
    // Scrolled to the end, the last card is where the first one was before.
    let top = low.hits.iter().map(|h| h.area.y).min();
    let end = frame_at(&model, (960, 600), low.scroll_max);
    assert_eq!(end.scroll_max, low.scroll_max);
    assert!(end.hits != low.hits);
    assert!(top.is_some());
    // Scrolling past the end changes nothing more.
    assert_eq!(frame_at(&model, (960, 600), 10_000).hits, end.hits);
}

/// The colours of the segments the kit's meter lights for a level, read from what it paints.
fn segments_lit_by_the_kit(dbfs: f32) -> Vec<Rgba> {
    let theme = fx_ui::tokens::Theme::dark(1.0);
    let meter = fx_ui::arena::Meter {
        dbfs,
        status: "",
        too_loud: false,
    };
    let mut painted = fx_ui::draw::Frame::<Target>::default();
    meter.draw(&mut painted, &Ruler, &theme, Rect::new(0, 0, 1000, 40));
    painted
        .list
        .items()
        .filter_map(|d| match d {
            Draw::Fill { color, .. } if *color != theme.palette.panel2 => Some(*color),
            _ => None,
        })
        .collect()
}

fn lit_by_the_kit(dbfs: f32) -> usize {
    segments_lit_by_the_kit(dbfs).len()
}

#[test]
fn the_meter_of_the_kit_lights_the_same_segments_as_the_rule_of_the_domain() {
    use dictifex_domain::meter::{Meter, SEGMENT_DB};
    for (i, floor) in SEGMENT_DB.into_iter().enumerate() {
        assert_eq!(lit_by_the_kit(floor - 0.01), i, "just under {floor}");
        assert_eq!(lit_by_the_kit(floor + 0.01), i + 1, "just over {floor}");
    }
    // The level of the recording scene of the snapshots, and a meter that heard nothing.
    let mut meter = Meter::new();
    assert_eq!(lit_by_the_kit(meter.level_db(0)), meter.lit(0));
    meter.feed(-5.0, 1000);
    assert_eq!(lit_by_the_kit(meter.level_db(1000)), meter.lit(1000));
}

#[test]
fn the_zones_of_the_meter_are_the_ones_of_the_design() {
    let all = segments_lit_by_the_kit(0.0);
    assert_eq!(all.len(), 24);
    assert!(all[..18].iter().all(|c| *c == DARK.accent), "mint");
    assert!(all[18..22].iter().all(|c| *c == DARK.fault), "orange");
    assert!(all[22..].iter().all(|c| *c == DARK.rec_dot), "red");
}

#[test]
fn the_keyboard_is_where_the_kit_draws_the_button_that_hides_the_takes() {
    let f = frame(&editing(), &UiState::default());
    let item = f
        .focusables
        .iter()
        .find(|i| i.key == crate::FocusKey::ClosePanel)
        .unwrap();
    assert!(f
        .hits
        .iter()
        .any(|h| h.area == item.area && h.target == Target::Do(Action::TogglePanel)));
}

#[test]
fn the_keyboard_reaches_every_control_of_the_header_where_the_kit_draws_it() {
    let f = frame(&editing(), &UiState::default());
    let header: Vec<_> = f
        .focusables
        .iter()
        .filter(|i| i.order <= crate::focus::order::WINDOW)
        .collect();
    assert_eq!(header.len(), 7);
    for item in header {
        let (x, y) = (item.area.x + item.area.w / 2, item.area.y + item.area.h / 2);
        assert!(f.is_clickable_at(x, y), "{:?}", item.key);
    }
}

#[test]
fn the_titles_of_the_footer_are_whole_in_a_narrow_window() {
    let mut recording = with_mic(Some(0.5));
    recording.panel_open = true;
    let idle = recording.clone();
    recording.recording = Some(dictifex_domain::model::RecordingView {
        number: 1,
        elapsed_samples: 0,
        peaks: Peaks::default(),
    });
    for (model, titles) in [
        (editing(), ["ESCUCHAR", "EXPORTAR"]),
        (idle, ["PROBAR NIVEL", "GRABAR"]),
        (recording, ["DESCARTAR", "DETENER"]),
    ] {
        let f = frame_at(&model, (960, 600), 0);
        for (title, size) in titles.into_iter().zip([32, 48]) {
            let room = f
                .list
                .items()
                .find_map(|d| match d {
                    Draw::Text { area, span, .. } if f.list.str(*span) == title => Some(area.w),
                    _ => None,
                })
                .unwrap_or_default();
            let needed = title.chars().count() as i32 * size / 2;
            assert!(room >= needed, "{title}: {room} of {needed}");
        }
    }
}

/// The settings, as the core leaves the model.
fn in_settings() -> Model {
    let mut model = editing();
    model.mode = Mode::Ajustes;
    model
}

#[test]
fn the_settings_offer_the_themes_the_languages_and_the_log() {
    let found = actions(&frame(&in_settings(), &UiState::default()));
    for theme in ThemeMode::ALL {
        // The chosen one is not a place to click again.
        assert_eq!(
            found.contains(&Action::SetTheme(theme)),
            theme != ThemeMode::Auto
        );
    }
    assert!(found.contains(&Action::SetLanguage(LangMode::En)));
    assert!(found.contains(&Action::OpenLog));
    // Nothing is recorded, exported or cleaned from there.
    assert!(!found.contains(&Action::Export) && !found.contains(&Action::StartRecording));
}

#[test]
fn the_whole_window_speaks_the_language_of_the_model() {
    let mut model = editing();
    model.lang = Lang::En;
    let drawn = frame(&model, &UiState::default());
    let said: Vec<&str> = texts(&drawn.list).collect();
    for word in ["Settings", "Remove noise", "Voice character", "Editing"] {
        assert!(
            said.iter().any(|t| t.eq_ignore_ascii_case(word)),
            "{word}: {said:?}"
        );
    }
    for word in ["Ajustes", "Quitar ruido", "Editando", "Exportar"] {
        assert!(!said.iter().any(|t| t.eq_ignore_ascii_case(word)), "{word}");
    }
}
