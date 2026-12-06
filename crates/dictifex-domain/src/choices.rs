//! What the user picks for each take: how much noise to remove and where the audio goes.
//! The signal chain turns them into numbers; this crate only knows their names and words.

use serde::{Deserialize, Serialize};

use crate::texts::{edit, summary};

/// How much noise to remove (the "Quitar ruido" card).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoiseChoice {
    No,
    Suave,
    #[default]
    Medio,
    Fuerte,
}

impl NoiseChoice {
    pub const ALL: [Self; 4] = [Self::No, Self::Suave, Self::Medio, Self::Fuerte];

    /// The text of its button.
    pub fn label(self) -> &'static str {
        match self {
            Self::No => edit::NOISE_NO,
            Self::Suave => edit::NOISE_SOFT,
            Self::Medio => edit::NOISE_MEDIUM,
            Self::Fuerte => edit::NOISE_STRONG,
        }
    }

    /// The words of the footer summary.
    pub fn summary(self) -> &'static str {
        match self {
            Self::No => summary::NOISE_NONE,
            Self::Suave => summary::NOISE_SOFT,
            Self::Medio => summary::NOISE_MEDIUM,
            Self::Fuerte => summary::NOISE_STRONG,
        }
    }

    /// Whether this choice removes anything.
    pub fn removes_noise(self) -> bool {
        self != Self::No
    }
}

/// Where the audio is going (the "Volumen" card).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeChoice {
    #[default]
    VozEnOff,
    Video,
    Emision,
}

impl VolumeChoice {
    pub const ALL: [Self; 3] = [Self::VozEnOff, Self::Video, Self::Emision];

    /// The text of its button.
    pub fn label(self) -> &'static str {
        match self {
            Self::VozEnOff => edit::TARGET_VOICE,
            Self::Video => edit::TARGET_VIDEO,
            Self::Emision => edit::TARGET_BROADCAST,
        }
    }

    /// The sentence that explains it.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::VozEnOff => edit::TARGET_VOICE_EXPLAINED,
            Self::Video => edit::TARGET_VIDEO_EXPLAINED,
            Self::Emision => edit::TARGET_BROADCAST_EXPLAINED,
        }
    }

    /// The words of the footer summary.
    pub fn summary(self) -> &'static str {
        match self {
            Self::VozEnOff => summary::FOR_VOICE,
            Self::Video => summary::FOR_VIDEO,
            Self::Emision => summary::FOR_BROADCAST,
        }
    }

    /// The integrated loudness it asks for, in LUFS.
    pub fn lufs(self) -> f32 {
        match self {
            Self::VozEnOff => -16.0,
            Self::Video => -14.0,
            Self::Emision => -23.0,
        }
    }
}

/// The footer summary, like "Ruido medio, volumen para voz en off".
pub fn footer_summary(noise: NoiseChoice, volume: VolumeChoice) -> String {
    edit::summary(noise.summary(), volume.summary())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_medio_and_voz_en_off() {
        assert_eq!(NoiseChoice::default(), NoiseChoice::Medio);
        assert_eq!(VolumeChoice::default(), VolumeChoice::VozEnOff);
    }

    #[test]
    fn each_choice_has_its_label_and_loudness() {
        let labels: Vec<_> = NoiseChoice::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels, ["No", "Suave", "Medio", "Fuerte"]);
        let loudness: Vec<_> = VolumeChoice::ALL.iter().map(|c| c.lufs()).collect();
        assert_eq!(loudness, [-16.0, -14.0, -23.0]);
        assert!(!NoiseChoice::No.removes_noise());
        assert!(NoiseChoice::Suave.removes_noise());
    }

    #[test]
    fn the_footer_summary_joins_both_choices() {
        assert_eq!(
            footer_summary(NoiseChoice::Medio, VolumeChoice::VozEnOff),
            "Ruido medio, volumen para voz en off"
        );
        assert_eq!(
            footer_summary(NoiseChoice::No, VolumeChoice::Emision),
            "Sin quitar ruido, volumen para emisión"
        );
    }

    #[test]
    fn the_names_in_json_are_stable() {
        assert_eq!(
            serde_json::to_string(&NoiseChoice::Medio).unwrap(),
            "\"medio\""
        );
        assert_eq!(
            serde_json::to_string(&VolumeChoice::VozEnOff).unwrap(),
            "\"voz_en_off\""
        );
    }
}
