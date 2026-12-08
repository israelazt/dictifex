//! What the user picks for each take: how much noise to remove and where the audio goes.
//! The signal chain turns them into numbers; this crate only knows their names and words.

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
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
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::No => edit::NOISE_NO.get(lang),
            Self::Suave => edit::NOISE_SOFT.get(lang),
            Self::Medio => edit::NOISE_MEDIUM.get(lang),
            Self::Fuerte => edit::NOISE_STRONG.get(lang),
        }
    }

    /// The words of the footer summary.
    pub fn summary(self, lang: Lang) -> &'static str {
        match self {
            Self::No => summary::NOISE_NONE.get(lang),
            Self::Suave => summary::NOISE_SOFT.get(lang),
            Self::Medio => summary::NOISE_MEDIUM.get(lang),
            Self::Fuerte => summary::NOISE_STRONG.get(lang),
        }
    }

    /// Whether this choice removes anything.
    pub fn removes_noise(self) -> bool {
        self != Self::No
    }
}

/// How much echo of the room to remove (the "Quitar eco" card). It starts off: the voice is not
/// touched unless the user asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EchoChoice {
    #[default]
    No,
    Suave,
    Medio,
    Fuerte,
}

impl EchoChoice {
    pub const ALL: [Self; 4] = [Self::No, Self::Suave, Self::Medio, Self::Fuerte];

    /// The text of its button (the same words as the noise strengths).
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::No => edit::NOISE_NO.get(lang),
            Self::Suave => edit::NOISE_SOFT.get(lang),
            Self::Medio => edit::NOISE_MEDIUM.get(lang),
            Self::Fuerte => edit::NOISE_STRONG.get(lang),
        }
    }

    /// The words of the footer summary; empty when nothing is removed.
    pub fn summary(self, lang: Lang) -> &'static str {
        match self {
            Self::No => "",
            Self::Suave => summary::ECHO_SOFT.get(lang),
            Self::Medio => summary::ECHO_MEDIUM.get(lang),
            Self::Fuerte => summary::ECHO_STRONG.get(lang),
        }
    }

    pub fn removes_echo(self) -> bool {
        self != Self::No
    }
}

/// The tone of the voice: as it was recorded, warmer, or like a radio voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterChoice {
    #[default]
    Natural,
    Calida,
    Radio,
}

impl CharacterChoice {
    pub const ALL: [Self; 3] = [Self::Natural, Self::Calida, Self::Radio];

    /// The text of its button.
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Natural => edit::CHARACTER_NATURAL.get(lang),
            Self::Calida => edit::CHARACTER_WARM.get(lang),
            Self::Radio => edit::CHARACTER_RADIO.get(lang),
        }
    }

    /// The sentence that explains it.
    pub fn explanation(self, lang: Lang) -> &'static str {
        match self {
            Self::Natural => edit::CHARACTER_NATURAL_EXPLAINED.get(lang),
            Self::Calida => edit::CHARACTER_WARM_EXPLAINED.get(lang),
            Self::Radio => edit::CHARACTER_RADIO_EXPLAINED.get(lang),
        }
    }

    /// The words of the footer summary; empty when the voice is not shaped.
    pub fn summary(self, lang: Lang) -> &'static str {
        match self {
            Self::Natural => "",
            Self::Calida => summary::CHARACTER_WARM.get(lang),
            Self::Radio => summary::CHARACTER_RADIO.get(lang),
        }
    }

    pub fn shapes_voice(self) -> bool {
        self != Self::Natural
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
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::VozEnOff => edit::TARGET_VOICE.get(lang),
            Self::Video => edit::TARGET_VIDEO.get(lang),
            Self::Emision => edit::TARGET_BROADCAST.get(lang),
        }
    }

    /// The sentence that explains it.
    pub fn explanation(self, lang: Lang) -> &'static str {
        match self {
            Self::VozEnOff => edit::TARGET_VOICE_EXPLAINED.get(lang),
            Self::Video => edit::TARGET_VIDEO_EXPLAINED.get(lang),
            Self::Emision => edit::TARGET_BROADCAST_EXPLAINED.get(lang),
        }
    }

    /// The words of the footer summary.
    pub fn summary(self, lang: Lang) -> &'static str {
        match self {
            Self::VozEnOff => summary::FOR_VOICE.get(lang),
            Self::Video => summary::FOR_VIDEO.get(lang),
            Self::Emision => summary::FOR_BROADCAST.get(lang),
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
pub fn footer_summary(
    lang: Lang,
    noise: NoiseChoice,
    echo: EchoChoice,
    character: CharacterChoice,
    volume: VolumeChoice,
) -> String {
    let parts: Vec<&str> = [
        noise.summary(lang),
        echo.summary(lang),
        character.summary(lang),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect();
    edit::summary_of(lang, &parts, volume.summary(lang))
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
        let labels: Vec<_> = NoiseChoice::ALL.iter().map(|c| c.label(Lang::Es)).collect();
        assert_eq!(labels, ["No", "Suave", "Medio", "Fuerte"]);
        let loudness: Vec<_> = VolumeChoice::ALL.iter().map(|c| c.lufs()).collect();
        assert_eq!(loudness, [-16.0, -14.0, -23.0]);
        assert!(!NoiseChoice::No.removes_noise());
        assert!(NoiseChoice::Suave.removes_noise());
    }

    #[test]
    fn the_footer_summary_joins_the_choices_that_do_something() {
        let summary = |n, e, c, v| footer_summary(Lang::Es, n, e, c, v);
        use CharacterChoice::{Natural, Radio};
        assert_eq!(
            summary(
                NoiseChoice::Medio,
                EchoChoice::No,
                Natural,
                VolumeChoice::VozEnOff
            ),
            "Ruido medio, volumen para voz en off"
        );
        assert_eq!(
            summary(
                NoiseChoice::Medio,
                EchoChoice::Suave,
                Radio,
                VolumeChoice::VozEnOff
            ),
            "Ruido medio, eco suave, voz de radio, volumen para voz en off"
        );
        assert_eq!(
            summary(
                NoiseChoice::No,
                EchoChoice::No,
                Natural,
                VolumeChoice::Emision
            ),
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
