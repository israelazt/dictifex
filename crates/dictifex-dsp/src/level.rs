//! Level measures in dBFS.

/// Floor used when a level is shown: silence is never printed as `-inf`.
pub const DISPLAY_FLOOR_DB: f32 = -120.0;

/// Amplitude (linear, 1.0 = full scale) in dB; zero is `f32::NEG_INFINITY`.
pub fn db(amplitude: f32) -> f32 {
    20.0 * amplitude.log10()
}

/// The highest absolute sample, in dBFS. Empty or silent audio is `-inf`.
pub fn peak_db(samples: &[f32]) -> f32 {
    db(samples.iter().fold(0.0_f32, |m, x| m.max(x.abs())))
}

/// The root-mean-square level, in dBFS. Empty or silent audio is `-inf`.
pub fn rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return f32::NEG_INFINITY;
    }
    let sum: f64 = samples.iter().map(|x| f64::from(*x).powi(2)).sum();
    db((sum / samples.len() as f64).sqrt() as f32)
}

/// A level ready to show: never below [`DISPLAY_FLOOR_DB`].
pub fn display_db(level: f32) -> f32 {
    level.max(DISPLAY_FLOOR_DB)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::sine;

    #[test]
    fn the_rms_of_a_full_scale_sine_is_minus_3_01_db() {
        let tone = sine(48_000, 1000.0, 1.0, 1.0);
        assert!((rms_db(&tone) + 3.01).abs() < 0.01, "{}", rms_db(&tone));
    }

    #[test]
    fn the_peak_of_a_half_scale_signal_is_minus_6_02_db() {
        assert!((peak_db(&[0.0, -0.5, 0.25]) + 6.02).abs() < 0.01);
    }

    #[test]
    fn silence_is_minus_infinity_and_displays_at_the_floor() {
        assert_eq!(rms_db(&[0.0; 10]), f32::NEG_INFINITY);
        assert_eq!(peak_db(&[]), f32::NEG_INFINITY);
        assert_eq!(rms_db(&[]), f32::NEG_INFINITY);
        assert_eq!(display_db(f32::NEG_INFINITY), DISPLAY_FLOOR_DB);
        assert_eq!(display_db(-20.0), -20.0);
    }
}
