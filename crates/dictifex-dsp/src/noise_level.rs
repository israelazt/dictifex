//! The three strengths of "Quitar ruido" (decision D10).

/// The numbers a [`NoiseLevel`] stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gate {
    /// How much a noisy bin is turned down.
    pub reduction_db: f32,
    /// How far above the learned noise a bin must be to count as signal.
    pub sensitivity_db: f32,
}

/// How strongly the noise is removed. "No" is the absence of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseLevel {
    Suave,
    Medio,
    Fuerte,
}

impl NoiseLevel {
    /// The gate settings of this level.
    pub fn gate(self) -> Gate {
        let (reduction_db, sensitivity_db) = match self {
            Self::Suave => (6.0, 8.0),
            Self::Medio => (12.0, 8.0),
            Self::Fuerte => (20.0, 9.0),
        };
        Gate {
            reduction_db,
            sensitivity_db,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_has_the_numbers_of_the_decision() {
        assert_eq!(NoiseLevel::Suave.gate().reduction_db, 6.0);
        assert_eq!(NoiseLevel::Medio.gate().sensitivity_db, 8.0);
        assert_eq!(NoiseLevel::Suave.gate().sensitivity_db, 8.0);
        assert_eq!(NoiseLevel::Fuerte.gate().reduction_db, 20.0);
        assert_eq!(NoiseLevel::Fuerte.gate().sensitivity_db, 9.0);
    }
}
