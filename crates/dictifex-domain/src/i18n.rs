//! The language and the theme: what the user chooses and what that means on this PC.

use serde::{Deserialize, Serialize};

/// A language the interface speaks. Spanish is the one of the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    En,
    #[default]
    Es,
}

impl Lang {
    /// The language of a Windows language id: Spanish for any Spanish, else English.
    pub fn from_langid(id: u16) -> Self {
        // The low ten bits are the primary language; 0x0A is Spanish.
        if id & 0x3ff == 0x0a {
            Self::Es
        } else {
            Self::En
        }
    }
}

/// The language chosen in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LangMode {
    /// The language of Windows.
    #[default]
    Auto,
    En,
    Es,
}

impl LangMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::En, Self::Es];

    pub fn resolve(self, system: Lang) -> Lang {
        match self {
            Self::Auto => system,
            Self::En => Lang::En,
            Self::Es => Lang::Es,
        }
    }
}

/// The theme chosen in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// What Windows says for applications.
    #[default]
    Auto,
    Dark,
    Light,
}

impl ThemeMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Dark, Self::Light];

    pub fn is_light(self, system_is_light: bool) -> bool {
        match self {
            Self::Auto => system_is_light,
            Self::Dark => false,
            Self::Light => true,
        }
    }
}

/// A sentence in each language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    pub es: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(es: &'static str, en: &'static str) -> Self {
        Self { es, en }
    }

    pub const fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Es => self.es,
            Lang::En => self.en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_windows_and_a_choice_does_not() {
        assert_eq!(LangMode::Auto.resolve(Lang::En), Lang::En);
        assert_eq!(LangMode::Es.resolve(Lang::En), Lang::Es);
        assert!(ThemeMode::Auto.is_light(true) && !ThemeMode::Auto.is_light(false));
        assert!(!ThemeMode::Dark.is_light(true) && ThemeMode::Light.is_light(false));
    }

    #[test]
    fn any_spanish_of_windows_is_spanish() {
        // Spain, Mexico, United States.
        for id in [0x0c0a, 0x080a, 0x540a] {
            assert_eq!(Lang::from_langid(id), Lang::Es);
        }
        for id in [0x0409, 0x040c, 0x0416] {
            assert_eq!(Lang::from_langid(id), Lang::En);
        }
    }
}
