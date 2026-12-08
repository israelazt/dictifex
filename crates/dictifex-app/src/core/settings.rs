//! The settings mode: the theme and the language.

use dictifex_domain::i18n::{LangMode, ThemeMode};
use dictifex_domain::modes::Mode;

use super::Core;

impl Core {
    /// Shows the settings. Nothing listens or records while they are open.
    pub(super) fn enter_settings_mode(&mut self) {
        self.capture.close();
        self.playback_stop();
        self.model.playing = false;
        self.model.mode = Mode::Ajustes;
    }

    pub(super) fn set_theme(&mut self, theme: ThemeMode) {
        self.settings.theme = theme;
        self.save_settings();
        self.show_look();
    }

    pub(super) fn set_language(&mut self, language: LangMode) {
        self.settings.language = language;
        self.save_settings();
        self.show_look();
    }

    /// Puts the theme and the language in the model, and says again, in that language, what the
    /// model holds already written.
    pub(super) fn show_look(&mut self) {
        self.model.theme = self.settings.theme;
        self.model.language = self.settings.language;
        self.model.lang = self.settings.language.resolve(self.system_lang);
        self.project.lang = self.model.lang;
        let open = self.model.open.as_ref().map(|o| o.id);
        let subtitle = open
            .and_then(|id| self.project.take(id))
            .map(|take| self.subtitle(take));
        if let (Some(view), Some(subtitle)) = (self.model.open.as_mut(), subtitle) {
            view.subtitle = subtitle;
        }
        // A notice or a refused name in the other language does not stay.
        self.model.toast = None;
        self.model.renaming = None;
    }
}
