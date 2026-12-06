//! Where the audio is going: the loudness each destination asks for (decision D14).

/// The highest true peak allowed in every destination, in dBTP.
pub const TRUE_PEAK_MAX: f32 = -1.0;

/// A destination and its integrated loudness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    VozEnOff,
    Video,
    Emision,
}

impl Target {
    /// The integrated loudness to reach, in LUFS.
    pub fn lufs(self) -> f32 {
        match self {
            Self::VozEnOff => -16.0,
            Self::Video => -14.0,
            Self::Emision => -23.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_destination_has_its_loudness() {
        assert_eq!(Target::VozEnOff.lufs(), -16.0);
        assert_eq!(Target::Video.lufs(), -14.0);
        assert_eq!(Target::Emision.lufs(), -23.0);
    }
}
