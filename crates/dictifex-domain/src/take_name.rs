//! The rules for the name of a take (P4).

use crate::texts::name_error;

/// The longest name, in characters.
pub const MAX_CHARS: usize = 60;
/// Characters a file name cannot have; the name is also the suggested file name.
const FORBIDDEN: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Why a name is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    Forbidden,
    Taken,
}

impl NameError {
    /// What to tell the user.
    pub fn text(self) -> &'static str {
        match self {
            Self::Empty => name_error::EMPTY,
            Self::TooLong => name_error::TOO_LONG,
            Self::Forbidden => name_error::FORBIDDEN,
            Self::Taken => name_error::TAKEN,
        }
    }
}

/// The name to keep, or why not. `others` are the names of the other takes; a name that only
/// differs in capitals from one of them is refused.
pub fn validate<'a>(
    name: &str,
    others: impl IntoIterator<Item = &'a str>,
) -> Result<String, NameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().count() > MAX_CHARS {
        return Err(NameError::TooLong);
    }
    if name.contains(FORBIDDEN) {
        return Err(NameError::Forbidden);
    }
    let lower = name.to_lowercase();
    if others
        .into_iter()
        .any(|other| other.to_lowercase() == lower)
    {
        return Err(NameError::Taken);
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spaces_at_the_ends_are_cut() {
        assert_eq!(validate("  Mi toma  ", []), Ok("Mi toma".to_string()));
    }

    #[test]
    fn an_empty_name_is_refused() {
        assert_eq!(validate("   ", []), Err(NameError::Empty));
    }

    #[test]
    fn sixty_characters_pass_and_sixty_one_do_not() {
        assert!(validate(&"a".repeat(60), []).is_ok());
        assert_eq!(validate(&"a".repeat(61), []), Err(NameError::TooLong));
        assert!(validate(&"é".repeat(60), []).is_ok());
    }

    #[test]
    fn each_forbidden_character_is_refused() {
        for c in FORBIDDEN {
            assert_eq!(
                validate(&format!("a{c}b"), []),
                Err(NameError::Forbidden),
                "{c}"
            );
        }
    }

    #[test]
    fn a_name_in_use_is_refused_whatever_its_capitals() {
        assert_eq!(
            validate("toma 1", ["Toma 1", "Toma 2"]),
            Err(NameError::Taken)
        );
        assert_eq!(
            validate("Toma 3", ["Toma 1", "Toma 2"]),
            Ok("Toma 3".to_string())
        );
    }

    #[test]
    fn every_error_has_its_text() {
        assert_eq!(NameError::Empty.text(), "El nombre no puede estar vacío");
        assert_eq!(NameError::Taken.text(), "Ya hay una toma con ese nombre");
    }
}
