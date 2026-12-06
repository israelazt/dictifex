//! The signal chain of Dictifex (high-pass, noise gate, compressor, loudness, limiter).
//! Pure functions over mono `f32` samples: no Windows, no threads, no disk, no clock.
#![forbid(unsafe_code)]

pub mod biquad;
pub mod level;
pub mod loudness;
pub mod silence;

#[cfg(test)]
mod testing;
