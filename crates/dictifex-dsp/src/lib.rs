//! The signal chain of Dictifex (high-pass, noise gate, compressor, loudness, limiter).
//! Pure functions over mono `f32` samples: no Windows, no threads, no disk, no clock.
#![forbid(unsafe_code)]

pub mod biquad;
pub mod chain;
pub mod compressor;
pub mod dereverb;
pub mod eq;
pub mod level;
pub mod limiter;
pub mod loudness;
pub mod noise_level;
pub mod silence;
pub mod spectral_gate;
pub mod stft;
pub mod target;
pub mod voice;

#[cfg(test)]
mod testing;
