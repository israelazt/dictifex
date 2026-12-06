//! Where the audio is going: the loudness each destination asks for (decision D14), and the
//! gains that make the original and the clean version sound equally loud when they are compared
//! (decision C3).

use crate::loudness::Loudness;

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

/// The loudest the original is made when it is listened to, as a sample peak.
const LISTEN_PEAK_DB: f32 = -1.0;
/// The most the original is raised when it is listened to.
const LISTEN_MAX_GAIN_DB: f32 = 30.0;

/// What the player adds to each version so that both sound equally loud (decision C3). The
/// export is not touched by it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbGains {
    pub original_db: f32,
    pub clean_db: f32,
}

/// The listening gains: the original goes up as far as it can without its sample peak passing
/// -1 dBFS (and by 30 dB at most); if that does not reach the loudness of the clean version,
/// the clean version comes down to meet it.
pub fn ab_gains(before: &Loudness, after_lufs: f32) -> AbGains {
    if !before.integrated_lufs.is_finite() || !after_lufs.is_finite() {
        return AbGains {
            original_db: 0.0,
            clean_db: 0.0,
        };
    }
    let wanted = after_lufs - before.integrated_lufs;
    let headroom = LISTEN_PEAK_DB - before.sample_peak_db;
    let original_db = wanted.min(headroom).min(LISTEN_MAX_GAIN_DB);
    let clean_db = (before.integrated_lufs + original_db - after_lufs).min(0.0);
    AbGains {
        original_db,
        clean_db,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(lufs: f32, peak_db: f32) -> Loudness {
        Loudness {
            integrated_lufs: lufs,
            true_peak_db: peak_db,
            sample_peak_db: peak_db,
        }
    }

    fn gains(lufs: f32, peak_db: f32, after: f32) -> (f32, f32) {
        let g = ab_gains(&heard(lufs, peak_db), after);
        (g.original_db, g.clean_db)
    }

    #[test]
    fn a_quiet_take_is_raised_to_the_clean_one_and_a_loud_one_brings_the_clean_down() {
        assert_eq!(gains(-44.0, -26.0, -16.0), (25.0, -3.0));
        let (original, clean) = gains(-20.7, -1.0, -16.0);
        assert!(original.abs() < 1e-4 && (clean + 4.7).abs() < 1e-4);
        assert_eq!(gains(-12.0, -3.0, -16.0), (-4.0, 0.0));
    }

    #[test]
    fn both_versions_end_equally_loud() {
        for (lufs, peak) in [(-44.0, -26.0), (-20.7, -1.0), (-12.0, -3.0), (-30.0, -10.0)] {
            let g = ab_gains(&heard(lufs, peak), -16.0);
            let original = lufs + g.original_db;
            let clean = -16.0 + g.clean_db;
            assert!(
                (original - clean).abs() < 1e-3,
                "{lufs}: {original} {clean}"
            );
        }
    }

    #[test]
    fn silence_is_left_alone() {
        assert_eq!(
            gains(f32::NEG_INFINITY, f32::NEG_INFINITY, -16.0),
            (0.0, 0.0)
        );
        assert_eq!(gains(-30.0, -10.0, f32::NEG_INFINITY), (0.0, 0.0));
    }

    #[test]
    fn each_destination_has_its_loudness() {
        assert_eq!(Target::VozEnOff.lufs(), -16.0);
        assert_eq!(Target::Video.lufs(), -14.0);
        assert_eq!(Target::Emision.lufs(), -23.0);
    }
}
