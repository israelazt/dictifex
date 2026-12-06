//! A second-order high-pass filter (RBJ cookbook), used to remove rumble and DC.

use std::f64::consts::PI;

/// Quality factor of a Butterworth response: `1/√2`.
pub const BUTTERWORTH_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A second-order high-pass filter in transposed direct form II.
#[derive(Debug, Clone)]
pub struct HighPass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl HighPass {
    /// A high-pass at `cutoff_hz` for audio at `rate` Hz, with quality `q`.
    pub fn new(rate: u32, cutoff_hz: f32, q: f64) -> Self {
        let w0 = 2.0 * PI * f64::from(cutoff_hz) / f64::from(rate);
        let alpha = w0.sin() / (2.0 * q);
        let cos = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + cos) / 2.0 / a0,
            b1: -(1.0 + cos) / a0,
            b2: (1.0 + cos) / 2.0 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Filters `samples` in place, continuing from the state left by the previous call.
    pub fn process(&mut self, samples: &mut [f32]) {
        for sample in samples {
            let x = f64::from(*sample);
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            *sample = y as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::rms_db;
    use crate::testing::sine;

    const RATE: u32 = 48_000;

    fn filtered(freq: f32, amp: f32) -> (Vec<f32>, Vec<f32>) {
        let input = sine(RATE, freq, amp, 2.0);
        let mut out = input.clone();
        HighPass::new(RATE, 80.0, BUTTERWORTH_Q).process(&mut out);
        (input, out)
    }

    #[test]
    fn a_20_hz_tone_drops_at_least_20_db() {
        let (input, out) = filtered(20.0, 0.5);
        let tail = RATE as usize / 2;
        let drop = rms_db(&input[tail..]) - rms_db(&out[tail..]);
        assert!(drop >= 20.0, "drop was {drop} dB");
    }

    #[test]
    fn a_1_khz_tone_changes_less_than_a_tenth_of_a_db() {
        let (input, out) = filtered(1000.0, 0.5);
        let tail = RATE as usize / 2;
        let change = (rms_db(&input[tail..]) - rms_db(&out[tail..])).abs();
        assert!(change < 0.1, "change was {change} dB");
    }

    #[test]
    fn a_constant_offset_is_gone_after_one_second() {
        let mut out = vec![0.5_f32; RATE as usize * 2];
        HighPass::new(RATE, 80.0, BUTTERWORTH_Q).process(&mut out);
        let worst = out[RATE as usize..]
            .iter()
            .fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(worst < 0.001, "residual was {worst}");
    }

    #[test]
    fn processing_in_pieces_equals_processing_at_once() {
        let input = sine(RATE, 300.0, 0.4, 0.5);
        let mut whole = input.clone();
        HighPass::new(RATE, 80.0, BUTTERWORTH_Q).process(&mut whole);
        let mut pieces = input;
        let mut filter = HighPass::new(RATE, 80.0, BUTTERWORTH_Q);
        for chunk in pieces.chunks_mut(1000) {
            filter.process(chunk);
        }
        assert_eq!(whole, pieces);
    }
}
