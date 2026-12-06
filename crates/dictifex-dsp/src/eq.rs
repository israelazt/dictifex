//! Second-order filters of the RBJ cookbook for the tone of the voice: peaking bell, low and high
//! shelves, and a band-pass for the de-esser.

use std::f64::consts::PI;

/// A second-order filter in transposed direct form II.
#[derive(Debug, Clone)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn from(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// `(cos w0, alpha)` for a frequency and a quality factor.
    fn angle(rate: u32, hz: f32, q: f64) -> (f64, f64) {
        let w0 = 2.0 * PI * f64::from(hz) / f64::from(rate);
        (w0.cos(), w0.sin() / (2.0 * q))
    }

    /// A bell at `hz`: `gain_db` more (or less) around it.
    pub fn peaking(rate: u32, hz: f32, q: f64, gain_db: f32) -> Self {
        let a = 10f64.powf(f64::from(gain_db) / 40.0);
        let (cos, alpha) = Self::angle(rate, hz, q);
        Self::from(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }

    /// Everything below `hz` gets `gain_db`.
    pub fn low_shelf(rate: u32, hz: f32, gain_db: f32) -> Self {
        Self::shelf(rate, hz, gain_db, false)
    }

    /// Everything above `hz` gets `gain_db`.
    pub fn high_shelf(rate: u32, hz: f32, gain_db: f32) -> Self {
        Self::shelf(rate, hz, gain_db, true)
    }

    fn shelf(rate: u32, hz: f32, gain_db: f32, high: bool) -> Self {
        let a = 10f64.powf(f64::from(gain_db) / 40.0);
        let (cos, alpha) = Self::angle(rate, hz, std::f64::consts::FRAC_1_SQRT_2);
        let beam = 2.0 * a.sqrt() * alpha;
        if high {
            Self::from(
                [
                    a * ((a + 1.0) + (a - 1.0) * cos + beam),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - beam),
                ],
                [
                    (a + 1.0) - (a - 1.0) * cos + beam,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - beam,
                ],
            )
        } else {
            Self::from(
                [
                    a * ((a + 1.0) - (a - 1.0) * cos + beam),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - beam),
                ],
                [
                    (a + 1.0) + (a - 1.0) * cos + beam,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - beam,
                ],
            )
        }
    }

    /// Only the band around `hz` goes through (constant 0 dB peak).
    pub fn band_pass(rate: u32, hz: f32, q: f64) -> Self {
        let (cos, alpha) = Self::angle(rate, hz, q);
        Self::from([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    pub fn tick(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y as f32
    }

    /// Filters `samples` in place.
    pub fn process(&mut self, samples: &mut [f32]) {
        for sample in samples {
            *sample = self.tick(*sample);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::rms_db;
    use crate::testing::sine;

    const RATE: u32 = 48_000;

    /// How many dB `filter` adds to a sine of `hz`.
    fn gain_at(mut filter: Biquad, hz: f32) -> f32 {
        let input = sine(RATE, hz, 0.3, 2.0);
        let mut out = input.clone();
        filter.process(&mut out);
        let tail = RATE as usize;
        rms_db(&out[tail..]) - rms_db(&input[tail..])
    }

    #[test]
    fn a_bell_adds_its_gain_at_its_centre_and_nothing_far_away() {
        let bell = || Biquad::peaking(RATE, 3000.0, 1.0, 4.0);
        assert!((gain_at(bell(), 3000.0) - 4.0).abs() < 0.2);
        assert!(gain_at(bell(), 100.0).abs() < 0.2);
        let cut = Biquad::peaking(RATE, 300.0, 1.0, -3.0);
        assert!((gain_at(cut, 300.0) + 3.0).abs() < 0.2);
    }

    #[test]
    fn a_low_shelf_lifts_the_lows_and_leaves_the_highs() {
        let shelf = || Biquad::low_shelf(RATE, 200.0, 3.0);
        assert!((gain_at(shelf(), 40.0) - 3.0).abs() < 0.3);
        assert!(gain_at(shelf(), 5000.0).abs() < 0.2);
    }

    #[test]
    fn a_high_shelf_cuts_the_highs_and_leaves_the_lows() {
        let shelf = || Biquad::high_shelf(RATE, 8000.0, -5.0);
        assert!((gain_at(shelf(), 18_000.0) + 5.0).abs() < 0.5);
        assert!(gain_at(shelf(), 500.0).abs() < 0.2);
    }

    #[test]
    fn a_band_pass_keeps_its_band_and_drops_the_rest() {
        let band = || Biquad::band_pass(RATE, 6500.0, 1.0);
        assert!(gain_at(band(), 6500.0).abs() < 0.3);
        assert!(gain_at(band(), 300.0) < -20.0);
    }
}
