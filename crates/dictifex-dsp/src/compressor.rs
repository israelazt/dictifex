//! A soft compressor that evens out loud and quiet phrases without being noticed
//! (decision D13). It adds no make-up gain: the loudness stage sets the level.

/// Time constant of the level detector.
const DETECTOR_SECONDS: f32 = 0.010;

/// What a compressor does: where it starts, how much it holds back and how fast it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Compression {
    /// Level above which the compressor starts to work, in dBFS of a sine's peak.
    pub threshold_db: f32,
    /// Input change in dB per 1 dB of output change above the threshold.
    pub ratio: f32,
    /// Width of the soft transition around the threshold.
    pub knee_db: f32,
    /// How fast the gain goes down when the level rises.
    pub attack_seconds: f32,
    /// How fast the gain comes back when the level falls.
    pub release_seconds: f32,
}

/// The soft compression that is always on (decision D13).
pub const SOFT: Compression = Compression {
    threshold_db: -24.0,
    ratio: 3.0,
    knee_db: 6.0,
    attack_seconds: 0.010,
    release_seconds: 0.120,
};

/// 10 * log10: power ratio to dB.
const LOG10_TO_DB: f32 = 10.0;
/// dB to nepers (ln 10 / 20): `exp(db * DB_TO_NEPER)` is the amplitude ratio.
const DB_TO_NEPER: f32 = std::f32::consts::LN_10 / 20.0;

/// The compressor with its running state, so audio can be fed in pieces.
#[derive(Debug, Clone)]
pub struct Compressor {
    settings: Compression,
    mean_square: f32,
    reduction_db: f32,
    detector: f32,
    attack: f32,
    release: f32,
}

/// One-pole coefficient for a time constant at `rate` Hz.
fn coefficient(seconds: f32, rate: u32) -> f32 {
    1.0 - (-1.0 / (seconds * rate as f32)).exp()
}

impl Compression {
    /// How many dB the gain must go down for a detected `level_db`.
    fn reduction_for(&self, level_db: f32) -> f32 {
        let over = level_db - self.threshold_db;
        let slope = 1.0 - 1.0 / self.ratio;
        if 2.0 * over < -self.knee_db {
            0.0
        } else if 2.0 * over.abs() <= self.knee_db {
            slope * (over + self.knee_db / 2.0).powi(2) / (2.0 * self.knee_db)
        } else {
            slope * over
        }
    }
}

impl Compressor {
    /// The soft compressor for audio at `rate` Hz.
    pub fn new(rate: u32) -> Self {
        Self::with(rate, SOFT)
    }

    /// A compressor that does what `settings` say.
    pub fn with(rate: u32, settings: Compression) -> Self {
        Self {
            settings,
            mean_square: 0.0,
            reduction_db: 0.0,
            detector: coefficient(DETECTOR_SECONDS, rate),
            attack: coefficient(settings.attack_seconds, rate),
            release: coefficient(settings.release_seconds, rate),
        }
    }

    /// Compresses `samples` in place.
    pub fn process(&mut self, samples: &mut [f32]) {
        for sample in samples {
            self.mean_square += self.detector * (*sample * *sample - self.mean_square);
            // Scaled by 2 so that a sine reads as its peak level.
            let level_db = LOG10_TO_DB * (2.0 * self.mean_square + 1e-12).log10();
            let wanted = self.settings.reduction_for(level_db);
            let coefficient = if wanted > self.reduction_db {
                self.attack
            } else {
                self.release
            };
            self.reduction_db += coefficient * (wanted - self.reduction_db);
            *sample *= (-self.reduction_db * DB_TO_NEPER).exp();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::peak_db;
    use crate::testing::sine;

    const RATE: u32 = 48_000;

    fn steady_peak(amp_db: f32) -> f32 {
        let mut tone = sine(RATE, 1000.0, 10f32.powf(amp_db / 20.0), 3.0);
        Compressor::new(RATE).process(&mut tone);
        peak_db(&tone[RATE as usize * 2..])
    }

    #[test]
    fn a_loud_sine_is_brought_down_by_the_ratio() {
        let out = steady_peak(-6.0);
        assert!((out + 18.0).abs() < 0.5, "{out}");
    }

    #[test]
    fn a_quiet_sine_does_not_change() {
        let out = steady_peak(-40.0);
        assert!((out + 40.0).abs() < 0.1, "{out}");
    }

    #[test]
    fn a_sine_inside_the_knee_changes_a_little() {
        let out = steady_peak(-24.0);
        assert!(out < -24.0 && out > -26.0, "{out}");
    }

    #[test]
    fn feeding_in_pieces_equals_feeding_at_once() {
        let input = sine(RATE, 300.0, 0.5, 1.0);
        let mut whole = input.clone();
        Compressor::new(RATE).process(&mut whole);
        let mut pieces = input;
        let mut compressor = Compressor::new(RATE);
        for chunk in pieces.chunks_mut(777) {
            compressor.process(chunk);
        }
        assert_eq!(whole, pieces);
    }
}
