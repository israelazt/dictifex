use crate::testing::Rig;
use dictifex_domain::action::Action;
use dictifex_domain::i18n::{Lang, LangMode, ThemeMode};
use dictifex_domain::modes::Mode;

#[test]
fn the_settings_close_the_microphone_and_record_opens_it_again() {
    let mut rig = Rig::new();
    assert!(rig.capture.is_open());
    rig.act(Action::SetMode(Mode::Ajustes));
    assert_eq!(rig.core.model().mode, Mode::Ajustes);
    assert!(!rig.capture.is_open());
    rig.act(Action::StartRecording);
    assert!(rig.core.model().recording.is_none());
    rig.act(Action::SetMode(Mode::Grabar));
    assert!(rig.capture.is_open());
}

#[test]
fn the_settings_are_not_opened_while_recording() {
    let mut rig = Rig::new();
    rig.act(Action::StartRecording);
    rig.act(Action::SetMode(Mode::Ajustes));
    assert_eq!(rig.core.model().mode, Mode::Grabar);
}

#[test]
fn the_language_changes_at_once_and_auto_goes_back_to_windows() {
    let mut rig = Rig::new();
    assert_eq!(rig.core.model().language, LangMode::Auto);
    assert_eq!(rig.core.model().lang, Lang::Es);
    rig.act(Action::SetLanguage(LangMode::En));
    assert_eq!(rig.core.model().lang, Lang::En);
    rig.act(Action::TestLevel);
    let notice = rig.core.model().toast.clone().expect("a notice");
    assert_eq!(notice.text, "Speak for a few seconds and watch the level");
    rig.act(Action::SetLanguage(LangMode::Auto));
    assert_eq!(rig.core.model().lang, Lang::Es);
}

#[test]
fn half_a_screen_hides_the_takes_and_does_not_change_what_is_remembered() {
    let mut rig = Rig::new();
    assert!(rig.core.model().panel_open);
    rig.act(Action::SetNarrow(true));
    assert!(!rig.core.model().panel_open);
    rig.act(Action::TogglePanel);
    // The same shape again does not close what was just opened.
    rig.act(Action::SetNarrow(true));
    assert!(rig.core.model().panel_open);
    rig.act(Action::TogglePanel);
    rig.act(Action::SetNarrow(false));
    assert!(rig.core.model().panel_open);
    assert!(rig.store.settings().panel_open);
}

#[test]
fn the_theme_and_the_language_are_remembered() {
    let mut rig = Rig::new();
    rig.act(Action::SetTheme(ThemeMode::Light));
    rig.act(Action::SetLanguage(LangMode::En));
    let saved = rig.store.settings();
    assert_eq!(
        (saved.theme, saved.language),
        (ThemeMode::Light, LangMode::En)
    );
    assert_eq!(rig.core.model().theme, ThemeMode::Light);
}

#[test]
fn a_take_recorded_in_english_is_named_in_english() {
    let mut rig = Rig::new();
    rig.act(Action::SetLanguage(LangMode::En));
    rig.act(Action::StartRecording);
    rig.speak(&vec![0.1; 48_000]);
    rig.act(Action::StopRecording);
    let model = rig.core.model();
    assert_eq!(model.takes[0].name, "Take 1");
    let open = model.open.as_ref().expect("the take opens");
    assert!(
        open.subtitle.contains("recorded today at"),
        "{}",
        open.subtitle
    );
    rig.act(Action::SetMode(Mode::Ajustes));
    rig.act(Action::SetLanguage(LangMode::Es));
    let open = rig.core.model().open.as_ref().expect("still open");
    assert!(open.subtitle.contains("grabada hoy"), "{}", open.subtitle);
}
