//! Noise removal with a profile: bins that do not rise above the learned noise are turned
//! down (decision D9).

use std::sync::atomic::{AtomicBool, Ordering};

use rustfft::num_complex::Complex;

use crate::noise_level::Gate;
use crate::stft::{Stft, FRAME, HOP};

/// The shortest noise sample that gives a usable profile.
const MIN_PROFILE_SECONDS: f32 = 0.4;
/// The mask falls with this time constant; it rises at once.
const RELEASE_SECONDS: f32 = 0.1;
/// The cancel flag is read every this many frames.
const CANCEL_EVERY: usize = 256;

/// The mean magnitude of every bin of the noise sample.
#[derive(Debug, Clone, PartialEq)]
pub struct NoiseProfile {
    magnitude: Vec<f32>,
}

impl NoiseProfile {
    /// Learns the noise of `sample`, which is audio at `rate` Hz.
    pub fn from(sample: &[f32], rate: u32) -> Result<Self, String> {
        if (sample.len() as f32) < MIN_PROFILE_SECONDS * rate as f32 || sample.len() < FRAME {
            return Err("la muestra de ruido es demasiado corta".to_string());
        }
        let stft = Stft::new();
        let mut spectrum = vec![Complex::new(0.0, 0.0); FRAME];
        let mut sum = vec![0.0_f64; FRAME];
        let mut frames = 0_u32;
        for frame in sample.windows(FRAME).step_by(HOP) {
            stft.analyze(frame, &mut spectrum);
            for (s, bin) in sum.iter_mut().zip(&spectrum) {
                *s += f64::from(bin.norm());
            }
            frames += 1;
        }
        Ok(Self {
            magnitude: sum.iter().map(|s| (s / f64::from(frames)) as f32).collect(),
        })
    }
}

/// Removes noise: how much to turn down and how far above the profile counts as signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralGate {
    pub reduction_db: f32,
    pub sensitivity_db: f32,
}

impl From<Gate> for SpectralGate {
    fn from(gate: Gate) -> Self {
        Self {
            reduction_db: gate.reduction_db,
            sensitivity_db: gate.sensitivity_db,
        }
    }
}

/// The gate over one frame at a time: what [`SpectralGate::process`] does to each spectrum, so
/// that the chain can apply it in the same pass as the echo removal.
pub(crate) struct GateFilter {
    floor_gain: f32,
    thresholds: Vec<f32>,
    fall: f32,
    previous: Vec<f32>,
    raw: Vec<f32>,
}

impl GateFilter {
    pub(crate) fn new(gate: &SpectralGate, profile: &NoiseProfile, rate: u32) -> Self {
        let floor_gain = 10f32.powf(-gate.reduction_db / 20.0);
        let factor = 10f32.powf(gate.sensitivity_db / 20.0);
        Self {
            floor_gain,
            thresholds: profile.magnitude.iter().map(|m| m * factor).collect(),
            fall: (-(HOP as f32) / (RELEASE_SECONDS * rate as f32)).exp(),
            previous: vec![floor_gain; FRAME],
            raw: vec![floor_gain; FRAME],
        }
    }

    /// Turns down the bins of `spectrum` (all [`FRAME`] of them) that do not rise above the noise.
    pub(crate) fn apply(&mut self, spectrum: &mut [Complex<f32>]) {
        let floor_gain = self.floor_gain;
        for ((r, bin), t) in self
            .raw
            .iter_mut()
            .zip(spectrum.iter())
            .zip(&self.thresholds)
        {
            *r = if bin.norm() >= *t { 1.0 } else { floor_gain };
        }
        let raw = &self.raw;
        for (k, (bin, held)) in spectrum.iter_mut().zip(&mut self.previous).enumerate() {
            let smooth = (raw[(k + FRAME - 1) % FRAME] + raw[k] + raw[(k + 1) % FRAME]) / 3.0;
            *held = smooth.max(*held * self.fall);
            *bin *= *held;
        }
    }
}

impl SpectralGate {
    /// The filter of a frame, for the chain to run in the same pass as the echo removal.
    pub(crate) fn filter(&self, profile: &NoiseProfile, rate: u32) -> GateFilter {
        GateFilter::new(self, profile, rate)
    }

    /// Cleans `input` (audio at `rate` Hz). `progress` gets values in 0..=1; `cancel`
    /// makes it return `Err` soon after it is set. The output has the input's length.
    pub fn process(
        &self,
        input: &[f32],
        rate: u32,
        profile: &NoiseProfile,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Vec<f32>, String> {
        let mut filter = GateFilter::new(self, profile, rate);
        let total = Stft::frame_count(input.len());
        let mut edit = |index: usize, spectrum: &mut [Complex<f32>]| {
            if index.is_multiple_of(CANCEL_EVERY) {
                if cancel.load(Ordering::Relaxed) {
                    return Err("cancelado".to_string());
                }
                progress(index as f32 / total as f32);
            }
            filter.apply(spectrum);
            Ok(())
        };
        let output = Stft::new().process(input, &mut edit)?;
        progress(1.0);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::rms_db;
    use crate::noise_level::NoiseLevel;
    use crate::testing::{noise, sine};

    const RATE: u32 = 48_000;

    /// 6 s of white noise at -50 dBFS rms with a -20 dBFS tone from 2 s to 4 s.
    fn scene() -> Vec<f32> {
        let amp = 10f32.powf(-50.0 / 20.0) * 3f32.sqrt();
        let mut audio = noise(5, amp, RATE as usize * 6);
        for (a, t) in audio[RATE as usize * 2..]
            .iter_mut()
            .zip(sine(RATE, 1000.0, 0.1, 2.0))
        {
            *a += t;
        }
        audio
    }

    fn clean(audio: &[f32], gate: SpectralGate) -> Vec<f32> {
        let profile = NoiseProfile::from(&audio[..RATE as usize], RATE).unwrap();
        gate.process(audio, RATE, &profile, &mut |_| {}, &AtomicBool::new(false))
            .unwrap()
    }

    /// Returns (noise reduction in dB over 4.5–6 s, change of the tone over 2.2–3.8 s).
    fn effect(level: NoiseLevel) -> (f32, f32) {
        let audio = scene();
        let out = clean(&audio, level.gate().into());
        let at = |s: f32| (s * RATE as f32) as usize;
        let drop = rms_db(&audio[at(4.5)..]) - rms_db(&out[at(4.5)..]);
        let tone = rms_db(&audio[at(2.2)..at(3.8)]) - rms_db(&out[at(2.2)..at(3.8)]);
        (drop, tone)
    }

    #[test]
    fn medio_lowers_the_noise_at_least_10_db_and_keeps_the_tone() {
        let (drop, tone) = effect(NoiseLevel::Medio);
        assert!(drop >= 10.0 && tone.abs() < 0.5, "drop {drop}, tone {tone}");
    }

    #[test]
    fn suave_lowers_at_least_5_db_and_fuerte_at_least_15_db() {
        let (suave, _) = effect(NoiseLevel::Suave);
        let (fuerte, _) = effect(NoiseLevel::Fuerte);
        assert!(
            suave >= 5.0 && fuerte >= 15.0,
            "suave {suave}, fuerte {fuerte}"
        );
    }

    #[test]
    fn no_reduction_returns_the_input() {
        let audio = scene();
        let gate = SpectralGate {
            reduction_db: 0.0,
            sensitivity_db: 6.0,
        };
        let out = clean(&audio, gate);
        let worst = audio
            .iter()
            .zip(&out)
            .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(worst < 1e-5, "{worst}");
    }

    #[test]
    fn the_length_is_kept_and_progress_reaches_one() {
        let audio = scene();
        let profile = NoiseProfile::from(&audio[..RATE as usize], RATE).unwrap();
        let mut last = 0.0;
        let out = SpectralGate::from(NoiseLevel::Medio.gate())
            .process(
                &audio,
                RATE,
                &profile,
                &mut |p| last = p,
                &AtomicBool::new(false),
            )
            .unwrap();
        assert_eq!(out.len(), audio.len());
        assert_eq!(last, 1.0);
    }

    #[test]
    fn a_cancelled_process_returns_an_error() {
        let audio = scene();
        let profile = NoiseProfile::from(&audio[..RATE as usize], RATE).unwrap();
        let result = SpectralGate::from(NoiseLevel::Medio.gate()).process(
            &audio,
            RATE,
            &profile,
            &mut |_| {},
            &AtomicBool::new(true),
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_noise_sample_shorter_than_0_4_seconds_is_refused() {
        let short = noise(1, 0.01, RATE as usize * 3 / 10);
        assert_eq!(
            NoiseProfile::from(&short, RATE),
            Err("la muestra de ruido es demasiado corta".to_string())
        );
    }
}
