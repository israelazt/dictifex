//! Echo removal: the late part of the reverberation of a room is estimated from what was heard a
//! moment before, bin by bin, and taken out (spectral subtraction of the late reverberation, after
//! Lebart and Habets).
//!
//! The tail of a room fades at a steady rate (its RT60: the time to fall 60 dB). So the power that
//! is still sounding in a bin 64 ms after an earlier frame is, at most, that frame's power faded by
//! the same amount; whatever the bin has beyond that is new sound. What is not new is turned down.

use std::sync::atomic::{AtomicBool, Ordering};

use rustfft::num_complex::Complex;

use crate::stft::{Stft, FRAME, HOP};

/// Frames between the sound and the tail it leaves: 6 × 10.7 ms, longer than one window.
const DELAY_FRAMES: usize = 6;
/// How fast the gain of a bin may fall (decision C2): it rises at once and falls with this time
/// constant, so a bin does not flicker between frames (musical noise).
const RELEASE_SECONDS: f32 = 0.05;
/// The cancel flag is read every this many frames.
const CANCEL_EVERY: usize = 256;

/// How strongly the echo is removed. "No" is the absence of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoLevel {
    Suave,
    Medio,
    Fuerte,
}

/// The numbers an [`EchoLevel`] stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reverb {
    /// The room that is assumed: seconds to fall 60 dB.
    pub rt60_seconds: f32,
    /// How much of the estimated tail is taken out (1.0 is all of it).
    pub strength: f32,
    /// The most a bin is turned down, in dB.
    pub reduction_db: f32,
}

impl EchoLevel {
    pub fn reverb(self) -> Reverb {
        let (rt60_seconds, strength, reduction_db) = match self {
            Self::Suave => (0.4, 1.0, 6.0),
            Self::Medio => (0.5, 1.2, 10.0),
            Self::Fuerte => (0.65, 1.5, 12.0),
        };
        Reverb {
            rt60_seconds,
            strength,
            reduction_db,
        }
    }
}

/// The echo removal over one frame at a time: what [`Reverb::process`] does to each spectrum, so
/// that the chain can apply it in the same pass as the noise removal.
pub(crate) struct EchoFilter {
    fade: f32,
    floor: f32,
    strength: f32,
    /// `None` leaves the gain of each frame as it came (to compare in the tests).
    fall: Option<f32>,
    history: Vec<Vec<f32>>,
    power: Vec<f32>,
    gain: Vec<f32>,
}

impl EchoFilter {
    pub(crate) fn new(reverb: &Reverb, rate: u32, release_seconds: Option<f32>) -> Self {
        let hop_seconds = HOP as f32 / rate as f32;
        let half = FRAME / 2;
        Self {
            // Power left after DELAY_FRAMES hops of a tail that falls 60 dB in rt60 seconds.
            fade: 10f32.powf(-6.0 * DELAY_FRAMES as f32 * hop_seconds / reverb.rt60_seconds),
            floor: 10f32.powf(-reverb.reduction_db / 20.0),
            strength: reverb.strength,
            fall: release_seconds.map(|seconds| (-hop_seconds / seconds).exp()),
            history: vec![vec![0.0_f32; half + 1]; DELAY_FRAMES + 1],
            power: vec![0.0_f32; half + 1],
            gain: vec![1.0_f32; half + 1],
        }
    }

    /// Turns down what is only the tail of an earlier sound in the frame number `index`.
    pub(crate) fn apply(&mut self, index: usize, spectrum: &mut [Complex<f32>]) {
        let half = FRAME / 2;
        for (p, bin) in self.power.iter_mut().zip(spectrum.iter()) {
            *p = bin.norm_sqr();
        }
        // The tail that is still sounding: the power of DELAY_FRAMES ago, faded.
        let earlier = &self.history[(index + 1) % (DELAY_FRAMES + 1)];
        for (k, g) in self.gain.iter_mut().enumerate() {
            let now = smoothed(&self.power, k);
            let late = self.fade * smoothed(earlier, k) * self.strength;
            let kept = if now > 0.0 { 1.0 - late / now } else { 1.0 };
            let raw = kept.max(self.floor * self.floor).sqrt();
            // `g` still holds the gain of the frame before.
            *g = self.fall.map_or(raw, |fall| raw.max(*g * fall));
        }
        for (k, bin) in spectrum.iter_mut().enumerate() {
            *bin *= self.gain[if k <= half { k } else { FRAME - k }];
        }
        // What was heard is remembered before it was turned down: the tail is of the sound.
        self.history[index % (DELAY_FRAMES + 1)].copy_from_slice(&self.power);
    }
}

impl Reverb {
    /// Removes the echo of `input` (audio at `rate` Hz). The output has the input's length.
    pub fn process(
        &self,
        input: &[f32],
        rate: u32,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Vec<f32>, String> {
        self.process_with(Some(RELEASE_SECONDS), input, rate, progress, cancel)
    }

    /// [`Reverb::process`] with the release of the gain chosen.
    fn process_with(
        &self,
        release_seconds: Option<f32>,
        input: &[f32],
        rate: u32,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Vec<f32>, String> {
        let total = Stft::frame_count(input.len());
        let mut filter = EchoFilter::new(self, rate, release_seconds);
        let mut edit = |index: usize, spectrum: &mut [Complex<f32>]| {
            if index.is_multiple_of(CANCEL_EVERY) {
                if cancel.load(Ordering::Relaxed) {
                    return Err("cancelado".to_string());
                }
                progress(index as f32 / total as f32);
            }
            filter.apply(index, spectrum);
            Ok(())
        };
        let output = Stft::new().process(input, &mut edit)?;
        progress(1.0);
        Ok(output)
    }

    /// The filter of a frame, with the release of [`Reverb::process`].
    pub(crate) fn filter(&self, rate: u32) -> EchoFilter {
        EchoFilter::new(self, rate, Some(RELEASE_SECONDS))
    }
}

/// The power of bin `k` averaged with its two neighbours.
fn smoothed(power: &[f32], k: usize) -> f32 {
    let before = power[k.saturating_sub(1)];
    let after = power[(k + 1).min(power.len() - 1)];
    (before + power[k] + after) / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::rms_db;
    use crate::testing::{noise, sine};

    const RATE: u32 = 48_000;

    fn run(input: &[f32], level: EchoLevel) -> Vec<f32> {
        level
            .reverb()
            .process(input, RATE, &mut |_| {}, &AtomicBool::new(false))
            .unwrap()
    }

    /// 0.4 s of noise (the voice), then a tail of noise that falls 60 dB in 0.5 s.
    fn room() -> Vec<f32> {
        let mut audio = noise(3, 0.3, (RATE as f32 * 0.4) as usize);
        let tail = noise(4, 0.3, RATE as usize);
        audio.extend(tail.iter().enumerate().map(|(n, x)| {
            let seconds = n as f32 / RATE as f32;
            x * 10f32.powf(-3.0 * seconds / 0.5)
        }));
        audio
    }

    fn at(seconds: f32) -> usize {
        (seconds * RATE as f32) as usize
    }

    /// (tail level change in dB, voice level change in dB).
    fn effect(level: EchoLevel) -> (f32, f32) {
        let audio = room();
        let out = run(&audio, level);
        let tail = rms_db(&audio[at(0.55)..at(0.75)]) - rms_db(&out[at(0.55)..at(0.75)]);
        let voice = rms_db(&audio[at(0.1)..at(0.35)]) - rms_db(&out[at(0.1)..at(0.35)]);
        (tail, voice)
    }

    #[test]
    fn the_tail_of_a_room_is_turned_down_and_the_voice_is_not() {
        for level in [EchoLevel::Suave, EchoLevel::Medio, EchoLevel::Fuerte] {
            let (tail, voice) = effect(level);
            assert!(tail > 2.0, "{level:?}: the tail only fell {tail} dB");
            assert!(voice < 2.5, "{level:?}: the voice fell {voice} dB");
        }
    }

    #[test]
    fn a_stronger_level_takes_out_more() {
        let suave = effect(EchoLevel::Suave).0;
        let medio = effect(EchoLevel::Medio).0;
        let fuerte = effect(EchoLevel::Fuerte).0;
        assert!(suave < medio && medio < fuerte, "{suave} {medio} {fuerte}");
    }

    /// The spread of the level of a steady noise in windows of 10 ms, in dB.
    fn flutter(release_seconds: Option<f32>) -> f32 {
        let hiss = noise(7, 10f32.powf(-30.0 / 20.0) * 3f32.sqrt(), RATE as usize * 2);
        let out = EchoLevel::Medio
            .reverb()
            .process_with(
                release_seconds,
                &hiss,
                RATE,
                &mut |_| {},
                &AtomicBool::new(false),
            )
            .unwrap();
        let levels: Vec<f32> = out[at(0.5)..at(1.5)].chunks(at(0.01)).map(rms_db).collect();
        let mean = levels.iter().sum::<f32>() / levels.len() as f32;
        (levels.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / levels.len() as f32).sqrt()
    }

    #[test]
    fn the_gain_of_the_echo_removal_does_not_flutter_on_a_steady_noise() {
        let smooth = flutter(Some(RELEASE_SECONDS));
        let raw = flutter(None);
        assert!(
            smooth < raw,
            "{smooth} dB with the release, {raw} dB without"
        );
    }

    #[test]
    fn a_steady_sound_has_no_tail_to_take_out() {
        let tone = sine(RATE, 440.0, 0.3, 2.0);
        let out = run(&tone, EchoLevel::Medio);
        let change = rms_db(&tone[at(0.5)..]) - rms_db(&out[at(0.5)..]);
        assert!(change.abs() < 1.5, "a steady tone changed {change} dB");
    }

    #[test]
    fn the_output_has_the_length_of_the_input_and_silence_stays_silent() {
        for len in [0, 1, 1000, 30_000] {
            assert_eq!(run(&vec![0.0; len], EchoLevel::Fuerte), vec![0.0; len]);
        }
    }

    #[test]
    fn cancelling_stops_it() {
        let cancel = AtomicBool::new(true);
        let result = EchoLevel::Medio
            .reverb()
            .process(&room(), RATE, &mut |_| {}, &cancel);
        assert_eq!(result, Err("cancelado".to_string()));
    }
}
