//! Synthetic audio for the tests of the core: no files, nothing random.

use std::f32::consts::TAU;

/// Uniform noise in `[-amp, amp]` from a fixed seed.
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

/// A voice-like signal: two tones that swell and fade three times a second.
pub fn voice(count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| {
            let t = i as f32 / 48_000.0;
            let envelope = 0.55 + 0.45 * (TAU * 3.0 * t).sin();
            envelope * (0.15 * (TAU * 150.0 * t).sin() + 0.08 * (TAU * 620.0 * t).sin())
        })
        .collect()
}
