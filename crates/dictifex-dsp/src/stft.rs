//! Short-time Fourier transform: Hann window of 2048 samples, hop of 512 (75 % overlap),
//! analysis and synthesis, with a perfect reconstruction of the same length as the input.

use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

/// Samples per frame.
pub const FRAME: usize = 2048;
/// Samples between the starts of two frames.
pub const HOP: usize = 512;
/// Sum of the squared Hann windows that overlap on each sample (4 frames at 75 %).
const WINDOW_POWER_SUM: f32 = 1.5;

/// What [`Stft::process`] calls on each frame: its index and its spectrum.
pub type Edit<'a> = dyn FnMut(usize, &mut [Complex<f32>]) -> Result<(), String> + 'a;

/// The planned transforms and the window, reused for every frame.
pub struct Stft {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
}

impl Default for Stft {
    fn default() -> Self {
        Self::new()
    }
}

impl Stft {
    /// Plans the transforms of [`FRAME`] points.
    pub fn new() -> Self {
        let mut planner = FftPlanner::new();
        let window = (0..FRAME)
            .map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / FRAME as f32).cos())
            .collect();
        Self {
            forward: planner.plan_fft_forward(FRAME),
            inverse: planner.plan_fft_inverse(FRAME),
            window,
        }
    }

    /// How many frames [`Stft::process`] visits for `len` samples.
    pub fn frame_count(len: usize) -> usize {
        (FRAME - HOP + len).saturating_sub(1) / HOP + 1
    }

    /// The spectrum (all [`FRAME`] bins) of the windowed `frame`, which is [`FRAME`] samples.
    pub fn analyze(&self, frame: &[f32], out: &mut [Complex<f32>]) {
        for ((o, x), w) in out.iter_mut().zip(frame).zip(&self.window) {
            *o = Complex::new(x * w, 0.0);
        }
        self.forward.process(out);
    }

    /// Analyses `input`, lets `edit(frame_index, spectrum)` change each spectrum and
    /// synthesises the result. The output has exactly the length of the input and is aligned
    /// with it; with an `edit` that does nothing it is the input (error below 1e-5).
    /// Stops at the first `Err` of `edit`.
    pub fn process(&self, input: &[f32], edit: &mut Edit) -> Result<Vec<f32>, String> {
        let pad = FRAME - HOP;
        let mut output = vec![0.0_f32; input.len()];
        let mut samples = vec![0.0_f32; FRAME];
        let mut spectrum = vec![Complex::new(0.0, 0.0); FRAME];
        let scale = 1.0 / (FRAME as f32 * WINDOW_POWER_SUM);
        for index in 0..Self::frame_count(input.len()) {
            // Position of the frame's first sample in the input (it may be before it).
            let start = (index * HOP) as isize - pad as isize;
            for (n, s) in samples.iter_mut().enumerate() {
                *s = sample_at(input, start + n as isize);
            }
            self.analyze(&samples, &mut spectrum);
            edit(index, &mut spectrum)?;
            self.inverse.process(&mut spectrum);
            for (n, bin) in spectrum.iter().enumerate() {
                let at = start + n as isize;
                if let Some(o) = usize::try_from(at).ok().and_then(|a| output.get_mut(a)) {
                    *o += bin.re * self.window[n] * scale;
                }
            }
        }
        Ok(output)
    }
}

/// `input[at]`, or silence outside of it.
fn sample_at(input: &[f32], at: isize) -> f32 {
    usize::try_from(at)
        .ok()
        .and_then(|a| input.get(a))
        .copied()
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{noise, sine};

    #[test]
    fn doing_nothing_returns_the_input_with_the_same_length() {
        let stft = Stft::new();
        for len in [0, 1, 511, 512, 5000, 48_000] {
            let input = noise(3, 0.5, len);
            let out = stft.process(&input, &mut |_, _| Ok(())).unwrap();
            assert_eq!(out.len(), len);
            let worst = input
                .iter()
                .zip(&out)
                .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
            assert!(worst < 1e-5, "len {len}: error {worst}");
        }
    }

    #[test]
    fn every_frame_is_visited_once_in_order() {
        let stft = Stft::new();
        let input = sine(48_000, 440.0, 0.3, 1.0);
        let mut seen = Vec::new();
        stft.process(&input, &mut |i, _| {
            seen.push(i);
            Ok(())
        })
        .unwrap();
        assert_eq!(
            seen,
            (0..Stft::frame_count(input.len())).collect::<Vec<_>>()
        );
    }

    #[test]
    fn an_error_from_the_edit_stops_the_process() {
        let stft = Stft::new();
        let result = stft.process(&[0.0; 4096], &mut |i, _| {
            if i == 2 {
                Err("stop".to_string())
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Err("stop".to_string()));
    }
}
