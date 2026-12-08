//! What the app remembers by itself between runs (P11).

use serde::{Deserialize, Serialize};

use crate::i18n::{LangMode, ThemeMode};

/// The size of the first window, in logical pixels, when there is nothing saved.
pub const DEFAULT_WINDOW: (u32, u32) = (1440, 900);
/// The smallest the window can be.
pub const MIN_WINDOW: (u32, u32) = (960, 600);

/// The size the window opens with (decision C8): the last one, or the default, kept inside the
/// work area of the screen and never under the minimum.
pub fn initial_window(saved: Option<(u32, u32)>, work_area: (u32, u32)) -> (u32, u32) {
    let (width, height) = saved.unwrap_or(DEFAULT_WINDOW);
    (
        width.min(work_area.0).max(MIN_WINDOW.0),
        height.min(work_area.1).max(MIN_WINDOW.1),
    )
}

/// The settings; a file from an older version loads with the default of every new field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The microphone chosen last.
    pub mic_id: Option<String>,
    /// The folder of the last export.
    pub export_dir: Option<String>,
    /// Whether the takes panel is open.
    pub panel_open: bool,
    /// The last size of the window, in logical pixels.
    pub window_size: Option<(u32, u32)>,
    pub theme: ThemeMode,
    pub language: LangMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mic_id: None,
            export_dir: None,
            panel_open: true,
            window_size: None,
            theme: ThemeMode::Auto,
            language: LangMode::Auto,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip_through_json() {
        let settings = Settings {
            mic_id: Some("{0.0.1}".into()),
            export_dir: Some("C:\\Audio".into()),
            panel_open: false,
            window_size: Some((1440, 810)),
            theme: ThemeMode::Light,
            language: LangMode::En,
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }

    #[test]
    fn the_window_opens_at_the_saved_size_kept_inside_the_screen_and_over_the_minimum() {
        let screen = (1920, 1040);
        assert_eq!(initial_window(None, screen), (1440, 900));
        assert_eq!(initial_window(Some((1200, 700)), screen), (1200, 700));
        assert_eq!(initial_window(Some((3000, 2000)), screen), screen);
        assert_eq!(initial_window(Some((500, 300)), screen), MIN_WINDOW);
        assert_eq!(initial_window(None, (1366, 728)), (1366, 728));
        assert_eq!(
            initial_window(None, (800, 500)),
            MIN_WINDOW,
            "a tiny screen"
        );
    }

    #[test]
    fn an_old_file_without_a_field_gets_its_default() {
        let old: Settings = serde_json::from_str(r#"{"mic_id":"x"}"#).unwrap();
        assert_eq!(old.mic_id.as_deref(), Some("x"));
        assert!(old.panel_open);
        assert_eq!(
            serde_json::from_str::<Settings>("{}").unwrap(),
            Settings::default()
        );
    }
}
