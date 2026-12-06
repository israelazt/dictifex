//! What the app remembers by itself between runs (P11).

use serde::{Deserialize, Serialize};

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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mic_id: None,
            export_dir: None,
            panel_open: true,
            window_size: None,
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
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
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
