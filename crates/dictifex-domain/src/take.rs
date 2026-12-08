//! One take of the project and what the panel says about it.

use crate::i18n::Lang;

use serde::{Deserialize, Serialize};

use crate::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use crate::local_date::LocalDateTime;
use crate::texts::{edit, panel};

/// What the last export of a take used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportInfo {
    pub volume: VolumeChoice,
}

/// A recording. The file never changes; the name can.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Take {
    /// Identifies the take; it is its number and is never used again.
    pub id: u32,
    pub number: u32,
    /// The name the user sees; it does not name any file.
    pub name: String,
    /// The WAV file inside the takes folder, like `toma-0001.wav`.
    pub file: String,
    pub duration_samples: u64,
    pub recorded_at: LocalDateTime,
    pub noise: NoiseChoice,
    pub echo: EchoChoice,
    pub character: CharacterChoice,
    pub volume: VolumeChoice,
    pub last_export: Option<ExportInfo>,
}

impl Default for Take {
    fn default() -> Self {
        Self {
            id: 0,
            number: 0,
            name: String::new(),
            file: String::new(),
            duration_samples: 0,
            recorded_at: LocalDateTime {
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
            },
            noise: NoiseChoice::default(),
            echo: EchoChoice::default(),
            character: CharacterChoice::default(),
            volume: VolumeChoice::default(),
            last_export: None,
        }
    }
}

/// What the panel says under the name of a take (P8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeStatus {
    Editing,
    Unprocessed,
    Cleaned(VolumeChoice),
}

impl TakeStatus {
    pub fn text(self, lang: Lang) -> String {
        match self {
            Self::Editing => panel::EDITING.get(lang).to_string(),
            Self::Unprocessed => panel::UNPROCESSED.get(lang).to_string(),
            Self::Cleaned(volume) => panel::cleaned(lang, &edit::lufs(volume.lufs())),
        }
    }
}
