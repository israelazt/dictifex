use std::path::PathBuf;

use crate::testing::{signals, FakeStore, FakeTakeFiles, PlayerCall, Rig, NOW};
use dictifex_domain::action::Action;
use dictifex_domain::choices::{EchoChoice, NoiseChoice, VolumeChoice};
use dictifex_domain::modes::{Listen, Mode};
use dictifex_domain::ports::CaptureEvent;
use dictifex_domain::project::Project;
use dictifex_domain::take::TakeStatus;

/// 10 s of a take: 2 s of quiet noise, then 8 s of a "voice".
fn ten_seconds() -> Vec<f32> {
    let mut audio = signals::noise(3, 0.0017, 48_000 * 2);
    audio.extend(signals::voice(48_000 * 8));
    audio
}

/// A project with `n` takes whose files hold 3 s each, the last recorded the latest.
fn project_with_takes(n: u32) -> (FakeStore, FakeTakeFiles) {
    let files = FakeTakeFiles::default();
    let mut project = Project::default();
    for i in 0..n {
        let at = dictifex_domain::local_date::LocalDateTime {
            hour: 8 + i as u8,
            ..NOW
        };
        let take = project.new_take(at, 144_000);
        files.add_file(
            &format!("Proyecto/Tomas/{}", take.file),
            ten_seconds()[..144_000].to_vec(),
        );
    }
    (FakeStore::with_project(project), files)
}

/// Opens without takes and records 10 s with a silence at the start.
fn record_the_first_take(rig: &mut Rig) {
    assert_eq!(rig.core.model().mode, Mode::Grabar);
    assert_eq!(rig.core.model().next_number, 1);
    assert!(rig.capture.is_open());
    rig.act(Action::StartRecording);
    rig.speak(&ten_seconds());
    assert_eq!(
        rig.core.model().recording.as_ref().unwrap().elapsed_samples,
        480_000
    );
    rig.act(Action::StopRecording);
}

/// The edit mode on "Toma 1", with a noise sample from 0:00 to about 0:02.
fn check_the_edit_mode(rig: &Rig) {
    let model = rig.core.model();
    assert_eq!(model.mode, Mode::Editar);
    assert_eq!(model.toast.as_ref().unwrap().text, "Toma 1 guardada");
    assert_eq!(model.open.as_ref().unwrap().name, "Toma 1");
    assert_eq!(
        model.open.as_ref().unwrap().subtitle,
        "0:10, grabada hoy a las 10:24"
    );
    let range = model.noise_range.expect("the take has a silence");
    assert_eq!(range.start, 0);
    assert!((90_000..=96_000).contains(&range.end), "{range:?}");
    assert_eq!(
        (model.noise, model.volume),
        (NoiseChoice::Medio, VolumeChoice::VozEnOff)
    );
    assert!(!rig.capture.is_open());
}

/// Listens, switches to Original and back to Limpio.
fn listen_and_switch(rig: &mut Rig) {
    rig.wait_for_clean();
    rig.act(Action::TogglePlay);
    assert!(rig.core.model().playing);
    rig.act(Action::SetListen(Listen::Original));
    rig.act(Action::SetListen(Listen::Limpio));
    let switches: Vec<_> = rig
        .player
        .calls()
        .into_iter()
        .filter(|c| matches!(c, PlayerCall::Switch(_)))
        .collect();
    assert_eq!(
        switches,
        vec![
            PlayerCall::Switch(Listen::Original),
            PlayerCall::Switch(Listen::Limpio)
        ]
    );
}

/// Exports and checks the notice, the file and the status of the take.
fn export_and_check(rig: &mut Rig) {
    rig.dialog
        .answer(Some(PathBuf::from("C:/Audio/Toma 1.wav")));
    rig.act(Action::Export);
    assert_eq!(
        rig.core.model().toast.as_ref().unwrap().text,
        "Exportado: Toma 1.wav"
    );
    assert_eq!(
        rig.exporter.written(),
        vec![(PathBuf::from("C:/Audio/Toma 1.wav"), 480_000)]
    );
    let take = rig.store.project().takes[0].clone();
    assert_eq!(
        Project::status(&take, None).text(dictifex_domain::i18n::Lang::Es),
        "Limpia, \u{2212}16 LUFS"
    );
    // The original is written once, when it is recorded, and never again.
    let writes = rig
        .files
        .calls()
        .iter()
        .filter(|c| c.starts_with("begin"))
        .count();
    assert_eq!(writes, 1);
}

#[test]
fn the_manual_test_of_the_plan_runs_against_the_fakes() {
    let mut rig = Rig::new();
    record_the_first_take(&mut rig);
    check_the_edit_mode(&rig);
    listen_and_switch(&mut rig);
    export_and_check(&mut rig);
}

#[test]
fn with_takes_the_app_opens_edit_mode_on_the_latest() {
    let (store, files) = project_with_takes(3);
    let rig = Rig::with(store, files);
    let model = rig.core.model();
    assert_eq!(model.mode, Mode::Editar);
    assert_eq!(model.open.as_ref().unwrap().id, 3);
    assert_eq!(model.takes.len(), 3);
    assert_eq!(model.takes[2].status, TakeStatus::Editing);
    assert_eq!(model.takes[0].status, TakeStatus::Unprocessed);
}

#[test]
fn discarding_leaves_no_take_and_keeps_the_number() {
    let mut rig = Rig::new();
    rig.act(Action::StartRecording);
    rig.speak(&ten_seconds()[..48_000]);
    rig.act(Action::DiscardRecording);
    let model = rig.core.model();
    assert_eq!(
        (model.mode, model.next_number, model.takes.len()),
        (Mode::Grabar, 1, 0)
    );
    assert_eq!(model.toast.as_ref().unwrap().text, "Toma descartada");
    assert!(model.recording.is_none() && rig.files.paths().is_empty());
}

#[test]
fn a_microphone_lost_while_recording_saves_the_take_and_says_so() {
    let mut rig = Rig::new();
    rig.act(Action::StartRecording);
    rig.speak(&ten_seconds()[..96_000]);
    rig.capture.push(CaptureEvent::Lost("desconectado".into()));
    rig.advance(10);
    let model = rig.core.model();
    assert_eq!(
        model.toast.as_ref().unwrap().text,
        "Micrófono desconectado. La toma se guardó"
    );
    assert_eq!(
        (model.mode, model.takes.len(), model.mic.clone()),
        (Mode::Editar, 1, None)
    );
}

#[test]
fn notices_go_away_after_2_4_seconds() {
    let mut rig = Rig::new();
    rig.act(Action::TestLevel);
    assert_eq!(
        rig.core.model().toast.as_ref().unwrap().text,
        "Habla unos segundos y mira el nivel"
    );
    rig.advance(2300);
    assert!(rig.core.model().toast.is_some());
    rig.advance(200);
    assert!(rig.core.model().toast.is_none());
}

#[test]
fn renaming_follows_the_rules_and_the_open_take_changes_its_name() {
    let (store, files) = project_with_takes(2);
    let mut rig = Rig::with(store, files);
    rig.act(Action::StartRename(1));
    rig.act(Action::CommitRename("toma 2".into()));
    assert_eq!(
        rig.core.model().renaming.as_ref().unwrap().error.as_deref(),
        Some("Ya hay una toma con ese nombre")
    );
    rig.act(Action::CommitRename("Intro".into()));
    assert!(rig.core.model().renaming.is_none());
    assert_eq!(rig.core.model().takes[0].name, "Intro");
    rig.act(Action::StartRename(2));
    rig.act(Action::CommitRename("Final".into()));
    assert_eq!(rig.core.model().open.as_ref().unwrap().name, "Final");
    assert!(rig
        .files
        .calls()
        .iter()
        .all(|c| c.starts_with("read") || c.starts_with("recover")));
}

#[test]
fn deleting_asks_first_moves_the_file_and_opens_the_next_take() {
    let (store, files) = project_with_takes(2);
    let mut rig = Rig::with(store, files);
    rig.act(Action::AskDelete(2));
    assert_eq!(rig.core.model().confirm_delete, Some(2));
    rig.act(Action::CancelDelete);
    assert_eq!(rig.core.model().takes.len(), 2);
    rig.act(Action::AskDelete(2));
    rig.act(Action::ConfirmDelete);
    let model = rig.core.model();
    assert_eq!(model.takes.len(), 1);
    assert_eq!(model.open.as_ref().unwrap().id, 1);
    assert_eq!(model.toast.as_ref().unwrap().text, "Toma 2 borrada");
    assert!(rig.files.file("Proyecto/Papelera/toma-0002.wav").is_some());
    rig.act(Action::AskDelete(1));
    rig.act(Action::ConfirmDelete);
    assert_eq!(rig.core.model().mode, Mode::Grabar);
    assert_eq!(rig.core.model().next_number, 3);
}

#[test]
fn the_panel_state_is_remembered() {
    let mut rig = Rig::new();
    assert!(rig.core.model().panel_open);
    rig.act(Action::TogglePanel);
    assert!(!rig.core.model().panel_open);
    assert!(!rig.store.settings().panel_open);
}

#[test]
fn changing_the_options_waits_150_ms_and_exporting_waits_for_the_result() {
    let (store, files) = project_with_takes(1);
    let mut rig = Rig::with(store, files);
    rig.wait_for_clean();
    rig.act(Action::SetNoise(NoiseChoice::Fuerte));
    rig.act(Action::SetVolume(VolumeChoice::Video));
    assert_eq!(rig.store.project().takes[0].volume, VolumeChoice::Video);
    rig.dialog.answer(Some(PathBuf::from("C:/Audio/a.wav")));
    rig.act(Action::Export);
    assert!(
        rig.exporter.written().is_empty(),
        "it waits for the new calculation"
    );
    rig.advance(150);
    let started = std::time::Instant::now();
    while rig.exporter.written().is_empty() && started.elapsed().as_secs() < 60 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.advance(1);
    }
    assert_eq!(rig.exporter.written().len(), 1);
    assert_eq!(
        rig.store.project().takes[0].last_export.unwrap().volume,
        VolumeChoice::Video
    );
}

#[test]
fn the_remembered_microphone_is_chosen_and_a_new_choice_is_saved() {
    let mut rig = Rig::new();
    assert_eq!(rig.core.model().mic.as_deref(), Some("rode"));
    rig.act(Action::SelectMic("nope".into()));
    assert_eq!(rig.store.settings().mic_id, None);
    rig.act(Action::SelectMic("rode".into()));
    assert_eq!(rig.store.settings().mic_id.as_deref(), Some("rode"));
}

#[test]
fn the_input_volume_is_read_when_the_record_mode_opens_and_set_on_request() {
    let mut rig = Rig::new();
    assert_eq!(rig.core.model().mic_level, Some(0.5));
    rig.act(Action::SetMicLevel(0.8));
    assert_eq!(rig.core.model().mic_level, Some(0.8));
    assert_eq!(rig.level.sets(), vec![("rode".to_string(), 0.8)]);
    rig.act(Action::SetMicLevel(7.0));
    assert_eq!(rig.core.model().mic_level, Some(1.0));
    rig.act(Action::SetMicLevel(f32::NAN));
    assert_eq!(rig.level.sets().len(), 2);
}

#[test]
fn the_input_volume_cannot_be_moved_while_recording() {
    let mut rig = Rig::new();
    rig.act(Action::StartRecording);
    rig.act(Action::SetMicLevel(0.9));
    assert!(rig.level.sets().is_empty());
    assert_eq!(rig.core.model().mic_level, Some(0.5));
}

#[test]
fn a_slider_moved_in_the_sound_settings_is_followed() {
    let mut rig = Rig::new();
    rig.level.move_outside(0.25);
    rig.advance(500);
    assert_eq!(rig.core.model().mic_level, Some(0.5));
    rig.advance(1000);
    assert_eq!(rig.core.model().mic_level, Some(0.25));
}

#[test]
fn a_system_that_does_not_say_the_volume_leaves_no_slider_and_changes_nothing() {
    let mut rig = Rig::new();
    rig.level.break_it();
    rig.advance(1500);
    assert_eq!(rig.core.model().mic_level, None);
    rig.act(Action::SetMicLevel(0.9));
    assert!(rig.level.sets().is_empty());
}

#[test]
fn a_quiet_take_says_so_when_it_is_saved_and_a_normal_one_does_not() {
    let tone = |amplitude: f32| -> Vec<f32> {
        (0..48_000)
            .map(|i| amplitude * (i as f32 * 0.1).sin())
            .collect()
    };
    let mut quiet = Rig::new();
    quiet.act(Action::StartRecording);
    quiet.speak(&tone(0.03));
    quiet.act(Action::StopRecording);
    let text = quiet.core.model().toast.as_ref().unwrap().text.clone();
    assert!(
        text.contains("Toma 1 guardada") && text.contains("Nivel bajo"),
        "{text}"
    );
    let mut normal = Rig::new();
    normal.act(Action::StartRecording);
    normal.speak(&tone(0.5));
    normal.act(Action::StopRecording);
    assert_eq!(
        normal.core.model().toast.as_ref().unwrap().text,
        "Toma 1 guardada"
    );
}

#[test]
fn the_echo_choice_is_kept_in_the_take_and_asks_for_a_new_clean_version() {
    let mut rig = Rig::new();
    record_the_first_take(&mut rig);
    rig.wait_for_clean();
    assert_eq!(rig.core.model().echo, EchoChoice::No);
    rig.act(Action::SetEcho(EchoChoice::Medio));
    assert_eq!(rig.core.model().echo, EchoChoice::Medio);
    assert_eq!(rig.store.project().takes[0].echo, EchoChoice::Medio);
    assert_eq!(
        dictifex_domain::choices::footer_summary(
            dictifex_domain::i18n::Lang::Es,
            rig.core.model().noise,
            rig.core.model().echo,
            rig.core.model().character,
            rig.core.model().volume
        ),
        "Ruido medio, eco medio, volumen para voz en off"
    );
    rig.act(Action::SetEcho(EchoChoice::No));
    assert_eq!(rig.store.project().takes[0].echo, EchoChoice::No);
}

#[test]
fn the_echo_can_be_removed_from_a_take_that_has_no_silence() {
    let mut rig = Rig::new();
    rig.act(Action::StartRecording);
    let loud: Vec<f32> = (0..96_000).map(|i| 0.4 * (i as f32 * 0.1).sin()).collect();
    rig.speak(&loud);
    rig.act(Action::StopRecording);
    assert!(!rig.core.model().noise_available);
    rig.act(Action::SetEcho(EchoChoice::Suave));
    assert_eq!(rig.core.model().echo, EchoChoice::Suave);
}

#[test]
fn the_character_of_the_voice_is_kept_in_the_take_and_named_in_the_summary() {
    use dictifex_domain::choices::CharacterChoice;
    let mut rig = Rig::new();
    record_the_first_take(&mut rig);
    rig.wait_for_clean();
    assert_eq!(rig.core.model().character, CharacterChoice::Natural);
    rig.act(Action::SetCharacter(CharacterChoice::Radio));
    assert_eq!(rig.core.model().character, CharacterChoice::Radio);
    assert_eq!(
        rig.store.project().takes[0].character,
        CharacterChoice::Radio
    );
    let model = rig.core.model();
    assert_eq!(
        dictifex_domain::choices::footer_summary(
            dictifex_domain::i18n::Lang::Es,
            model.noise,
            model.echo,
            model.character,
            model.volume
        ),
        "Ruido medio, voz de radio, volumen para voz en off"
    );
}

#[test]
fn the_player_gets_the_gains_that_make_the_original_and_the_clean_version_equally_loud() {
    let mut rig = Rig::new();
    record_the_first_take(&mut rig);
    rig.wait_for_clean();
    let gains: Vec<(f32, f32)> = rig
        .player
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            PlayerCall::SetGains {
                original_db,
                clean_db,
            } => Some((original_db, clean_db)),
            _ => None,
        })
        .collect();
    // The first are the ones of opening the take (none), the last are the calculation's.
    assert_eq!(gains.first(), Some(&(0.0, 0.0)));
    let (original_db, clean_db) = *gains.last().unwrap();
    assert!(
        original_db.is_finite() && original_db <= 30.0,
        "{original_db}"
    );
    assert!(clean_db.is_finite() && clean_db <= 0.0, "{clean_db}");
}

#[test]
fn a_failure_of_the_disk_while_recording_ends_in_edit_with_the_notice_and_no_more_writing() {
    let mut rig = Rig::new();
    rig.files.append_failing_at(50);
    rig.act(Action::StartRecording);
    for _ in 0..50 {
        rig.speak(&ten_seconds()[..480]);
    }
    let model = rig.core.model();
    assert_eq!(
        model.toast.as_ref().unwrap().text,
        "No se pudo seguir grabando. La toma se guardó hasta aquí."
    );
    assert_eq!((model.mode, model.takes.len()), (Mode::Editar, 1));
    assert!(model.recording.is_none());
    // Whatever the microphone still gives is not written anywhere.
    for _ in 0..20 {
        rig.speak(&ten_seconds()[..480]);
    }
    assert_eq!(
        rig.files.appends(),
        50,
        "nothing was written after the failure"
    );
}

#[test]
fn a_take_that_is_slow_to_read_shows_its_title_at_once_and_its_wave_when_it_arrives() {
    let mut rig = Rig::new();
    record_the_first_take(&mut rig);
    rig.act(Action::SetMode(Mode::Grabar));
    rig.files.hold_reads();
    rig.act(Action::OpenTake(1));
    let model = rig.core.model();
    assert_eq!(model.mode, Mode::Editar);
    assert!(model.loading && model.open.is_some());
    assert!(model.open.as_ref().unwrap().peaks.is_empty(), "no wave yet");
    rig.files.release_reads();
    rig.wait_for_load();
    let model = rig.core.model();
    assert!(!model.loading);
    assert!(
        !model.open.as_ref().unwrap().peaks.is_empty(),
        "the wave arrived"
    );
    assert!(model.noise_available, "and the silence was found");
}

#[test]
fn opening_another_take_while_one_is_being_read_keeps_only_the_last() {
    let mut rig = Rig::new();
    record_the_first_take(&mut rig);
    rig.act(Action::SetMode(Mode::Grabar));
    rig.act(Action::StartRecording);
    rig.speak(&ten_seconds()[..96_000]);
    rig.act(Action::StopRecording);
    rig.act(Action::SetMode(Mode::Grabar));
    rig.files.hold_reads();
    rig.act(Action::OpenTake(1));
    rig.act(Action::OpenTake(2));
    rig.files.release_reads();
    rig.wait_for_load();
    assert_eq!(rig.core.model().open.as_ref().unwrap().id, 2);
}

#[test]
fn the_size_the_window_closed_at_is_saved_and_comes_back() {
    let mut rig = Rig::new();
    assert_eq!(rig.core.saved_window_size(), None);
    rig.act(Action::WindowClosed { size: (1200, 700) });
    assert_eq!(rig.core.saved_window_size(), Some((1200, 700)));
    assert_eq!(rig.store.settings().window_size, Some((1200, 700)));
}
