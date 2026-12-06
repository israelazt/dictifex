//! Deterministic synthetic signals for the tests: no files, no real randomness.

use std::f32::consts::TAU;

/// A sine of `freq` Hz and peak `amp`, lasting `seconds`.
pub fn sine(rate: u32, freq: f32, amp: f32, seconds: f32) -> Vec<f32> {
    let n = (rate as f32 * seconds) as usize;
    (0..n)
        .map(|i| amp * (TAU * freq * i as f32 / rate as f32).sin())
        .collect()
}

/// Uniform white noise in `[-amp, amp]` from a fixed-seed xorshift.
pub fn noise(seed: u64, amp: f32, count: usize) -> Vec<f32> {
    let mut state = seed.max(1);
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            amp * ((state >> 11) as f32 / (1u64 << 52) as f32 - 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_noise_within_range() {
        let a = noise(7, 0.1, 1000);
        assert_eq!(a, noise(7, 0.1, 1000));
        assert!(a.iter().all(|x| x.abs() <= 0.1));
    }
}
