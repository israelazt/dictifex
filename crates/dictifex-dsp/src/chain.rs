//! The whole "Limpio" chain: high-pass, noise removal, echo removal, a reference level
//! ([`REFERENCE_LUFS`], decision C1), the tone of the voice, compressor, de-esser, gain to the
//! target loudness and true-peak limiter. The voice is brought to the reference level before it
//! is coloured, so the same settings sound the same at any recording level.

use std::sync::atomic::{AtomicBool, Ordering};

use rustfft::num_complex::Complex;

use crate::biquad::{HighPass, BUTTERWORTH_Q};
use crate::compressor::{Compression, Compressor, SOFT};
use crate::dereverb::EchoLevel;
use crate::limiter::limit;
use crate::loudness::{integrated_lufs, levels, measure, true_peak_db, Loudness};
use crate::noise_level::NoiseLevel;
use crate::spectral_gate::{NoiseProfile, SpectralGate};
use crate::stft::Stft;
use crate::target::{Target, TRUE_PEAK_MAX};
use crate::voice::Character;

/// Cut-off of the always-on high-pass filter.
const HIGH_PASS_HZ: f32 = 80.0;
/// The loudness the voice is brought to before the tone and the compressor (decision C1): their
/// thresholds are relative to it, not to how close the speaker was to the microphone.
pub const REFERENCE_LUFS: f32 = -23.0;
/// The most the gain may add, in total from the input to the output (the reference level and the
/// final gain together).
const MAX_GAIN_DB: f32 = 30.0;
/// The limiter's first ceiling, in dBFS of sample.
const FIRST_CEILING_DB: f32 = -1.5;
/// How many times the ceiling is lowered to bring the true peak under the maximum.
const PEAK_PASSES: usize = 3;
/// A loudness this close to the target (in LU) is not corrected.
const LOUDNESS_TOLERANCE: f32 = 0.5;
/// Samples handled between two looks at the cancel flag.
const CHUNK: usize = 48_000;
/// Frames of the transform between two looks at the cancel flag.
const CANCEL_EVERY: usize = 256;

/// What the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainSettings {
    /// `None` leaves the noise as it is.
    pub noise: Option<NoiseLevel>,
    /// `None` leaves the room as it is.
    pub echo: Option<EchoLevel>,
    /// `None` leaves the tone of the voice as it is.
    pub character: Option<Character>,
    pub target: Target,
}

/// The cleaned audio and how it was measured.
#[derive(Debug, Clone)]
pub struct ChainOutput {
    pub samples: Vec<f32>,
    /// The input, before the chain.
    pub before: Loudness,
    /// The output.
    pub after: Loudness,
    /// The audio was so quiet that the gain stopped at the maximum.
    pub gain_capped: bool,
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("cancelado".to_string())
    } else {
        Ok(())
    }
}

/// Runs the chain over `input` at `rate` Hz. `noise_sample` is the audio the noise is
/// learned from; it is needed when `settings.noise` is set. `progress` gets 0..=1.
pub fn run(
    input: &[f32],
    rate: u32,
    settings: &ChainSettings,
    noise_sample: Option<&[f32]>,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<ChainOutput, String> {
    let before = measure(input, rate)?;
    let mut audio = input.to_vec();
    HighPass::new(rate, HIGH_PASS_HZ, BUTTERWORTH_Q).process(&mut audio);
    progress(0.05);
    check(cancel)?;
    let sample = || noise_sample.ok_or("falta la muestra de ruido");
    audio = match (settings.noise, settings.echo) {
        // Both work on the spectrum, so one pass of the transform does for the two.
        (Some(noise), Some(echo)) => {
            remove_noise_and_echo(&audio, rate, (noise, echo), sample()?, progress, cancel)?
        }
        (Some(noise), None) => remove_noise(&audio, rate, noise, sample()?, progress, cancel)?,
        (None, Some(echo)) => {
            echo.reverb()
                .process(&audio, rate, &mut |p| progress(0.40 + 0.30 * p), cancel)?
        }
        (None, None) => audio,
    };
    let pre_db = reference_gain(&audio, rate)?;
    if pre_db != 0.0 {
        scale(&mut audio, pre_db);
    }
    let tone = settings.character.map(Character::tone);
    if let Some(tone) = &tone {
        tone.equalize(&mut audio, rate);
    }
    let compression = tone.as_ref().map_or(SOFT, |tone| tone.compression);
    compress(&mut audio, rate, compression, progress, cancel)?;
    if let Some(tone) = &tone {
        tone.de_ess(&mut audio, rate);
    }
    let (samples, after, gain_capped) =
        level_and_limit(audio, rate, settings.target, pre_db, cancel)?;
    progress(1.0);
    Ok(ChainOutput {
        samples,
        before,
        after,
        gain_capped,
    })
}

/// The gain that takes `audio` to the reference level, 0 when its loudness cannot be measured.
fn reference_gain(audio: &[f32], rate: u32) -> Result<f32, String> {
    let heard = integrated_lufs(audio, rate)?;
    if !heard.is_finite() {
        return Ok(0.0);
    }
    Ok((REFERENCE_LUFS - heard).clamp(-MAX_GAIN_DB, MAX_GAIN_DB))
}

/// Stage 2, from 5 % to 40 % of the progress (the echo, if asked, takes up to 70 %).
fn remove_noise(
    audio: &[f32],
    rate: u32,
    level: NoiseLevel,
    sample: &[f32],
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<Vec<f32>, String> {
    let profile = noise_profile(sample, rate)?;
    let gate = SpectralGate::from(level.gate());
    gate.process(
        audio,
        rate,
        &profile,
        &mut |p| progress(0.05 + 0.35 * p),
        cancel,
    )
}

/// Stages 2 and 3 in one pass of the transform, from 5 % to 70 % of the progress: the noise is
/// turned down and then the echo, on the same spectrum of each frame.
fn remove_noise_and_echo(
    audio: &[f32],
    rate: u32,
    (noise, echo): (NoiseLevel, EchoLevel),
    sample: &[f32],
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<Vec<f32>, String> {
    let profile = noise_profile(sample, rate)?;
    let mut gate = SpectralGate::from(noise.gate()).filter(&profile, rate);
    let mut room = echo.reverb().filter(rate);
    let total = Stft::frame_count(audio.len());
    let mut edit = |index: usize, spectrum: &mut [Complex<f32>]| {
        if index.is_multiple_of(CANCEL_EVERY) {
            check(cancel)?;
            progress(0.05 + 0.65 * index as f32 / total as f32);
        }
        gate.apply(spectrum);
        room.apply(index, spectrum);
        Ok(())
    };
    Stft::new().process(audio, &mut edit)
}

/// What the noise sounds like, learned from `sample` (after the same high-pass as the audio).
fn noise_profile(sample: &[f32], rate: u32) -> Result<NoiseProfile, String> {
    let mut filtered = sample.to_vec();
    HighPass::new(rate, HIGH_PASS_HZ, BUTTERWORTH_Q).process(&mut filtered);
    NoiseProfile::from(&filtered, rate)
}

/// Stage 3, from 70 % to 80 % of the progress.
fn compress(
    audio: &mut [f32],
    rate: u32,
    compression: Compression,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut compressor = Compressor::with(rate, compression);
    let total = audio.len().max(1) as f32;
    let mut done = 0;
    for chunk in audio.chunks_mut(CHUNK) {
        check(cancel)?;
        compressor.process(chunk);
        done += chunk.len();
        progress(0.70 + 0.10 * done as f32 / total);
    }
    Ok(())
}

/// Stages 4 and 5: gain to the target, then the limiter, then one correction if the
/// limiter took the loudness off the target. `pre_db` is what the reference level already
/// added. Returns the audio, its measure and whether the total gain was capped.
fn level_and_limit(
    mut audio: Vec<f32>,
    rate: u32,
    target: Target,
    pre_db: f32,
    cancel: &AtomicBool,
) -> Result<(Vec<f32>, Loudness, bool), String> {
    let (heard_lufs, heard_peak_db) = levels(&audio, rate)?;
    // Below the absolute gate of BS.1770 (-70 LUFS) the loudness is -inf: that is
    // "too quiet to measure", unlike exact silence, which is left alone.
    let wanted = if heard_lufs.is_finite() {
        target.lufs() - heard_lufs
    } else if heard_peak_db.is_finite() {
        f32::INFINITY
    } else {
        let silent = measure(&audio, rate)?;
        return Ok((audio, silent, false));
    };
    let max_gain_db = MAX_GAIN_DB - pre_db.max(0.0);
    let gain_db = wanted.min(max_gain_db);
    // In place from here on: a long take has hundreds of megabytes in each copy.
    scale(&mut audio, gain_db);
    check(cancel)?;
    let mut output = limit_true_peak(&audio, rate)?;
    let mut after = measure(&output, rate)?;
    let missing = target.lufs() - after.integrated_lufs;
    if missing.abs() > LOUDNESS_TOLERANCE && after.integrated_lufs.is_finite() {
        let extra = missing.min(max_gain_db - gain_db).max(-gain_db);
        check(cancel)?;
        drop(output);
        scale(&mut audio, extra);
        output = limit_true_peak(&audio, rate)?;
        after = measure(&output, rate)?;
    }
    Ok((output, after, pre_db + wanted > MAX_GAIN_DB))
}

fn scale(audio: &mut [f32], gain_db: f32) {
    let gain = 10f32.powf(gain_db / 20.0);
    audio.iter_mut().for_each(|x| *x *= gain);
}

/// Limits `audio` and lowers the ceiling by the excess until the true peak is under the maximum.
fn limit_true_peak(audio: &[f32], rate: u32) -> Result<Vec<f32>, String> {
    let mut ceiling = FIRST_CEILING_DB;
    let mut output = limit(audio, rate, ceiling);
    for _ in 0..PEAK_PASSES {
        let excess = true_peak_db(&output, rate)? - TRUE_PEAK_MAX;
        if excess <= 0.0 {
            break;
        }
        ceiling -= excess;
        drop(output);
        output = limit(audio, rate, ceiling);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::rms_db;
    use crate::testing::{noise, sine};

    const RATE: u32 = 48_000;

    fn scaled(audio: &[f32], gain_db: f32) -> Vec<f32> {
        let mut out = audio.to_vec();
        scale(&mut out, gain_db);
        out
    }

    /// A 1 kHz sine that measures `lufs`, with a few loud clicks to give the limiter work.
    fn input_at(lufs: f32) -> Vec<f32> {
        let amp = 10f32.powf((lufs + 3.0) / 20.0);
        let mut audio = sine(RATE, 1000.0, amp, 6.0);
        for i in (RATE as usize..audio.len()).step_by(RATE as usize) {
            audio[i] = (audio[i] * 2.5).clamp(-0.9, 0.9);
        }
        audio
    }

    fn settings(noise: Option<NoiseLevel>, target: Target) -> ChainSettings {
        ChainSettings {
            noise,
            echo: None,
            character: None,
            target,
        }
    }

    fn run_simple(audio: &[f32], settings: &ChainSettings, sample: Option<&[f32]>) -> ChainOutput {
        run(
            audio,
            RATE,
            settings,
            sample,
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap()
    }

    #[test]
    fn every_target_is_reached_within_half_a_lu_and_under_the_true_peak_maximum() {
        for target in [Target::VozEnOff, Target::Video, Target::Emision] {
            for lufs in [-35.0, -25.0, -10.0] {
                let out = run_simple(&input_at(lufs), &settings(None, target), None);
                let got = out.after.integrated_lufs;
                assert!(
                    (got - target.lufs()).abs() <= 0.5,
                    "{target:?} from {lufs}: {got}"
                );
                assert!(
                    out.after.true_peak_db <= -1.0,
                    "{target:?} from {lufs}: {:?}",
                    out.after
                );
                assert!(!out.gain_capped);
            }
        }
    }

    #[test]
    fn the_length_is_kept_with_or_without_noise_removal() {
        let audio = input_at(-25.0);
        let sample = &audio[..RATE as usize];
        let without = run_simple(&audio, &settings(None, Target::VozEnOff), None);
        let with = run_simple(
            &audio,
            &settings(Some(NoiseLevel::Medio), Target::VozEnOff),
            Some(sample),
        );
        assert_eq!(without.samples.len(), audio.len());
        assert_eq!(with.samples.len(), audio.len());
    }

    #[test]
    fn medio_lowers_the_leading_noise_at_least_10_db_against_no_removal() {
        let amp = 10f32.powf(-50.0 / 20.0) * 3f32.sqrt();
        let mut audio = noise(9, amp, RATE as usize * 2);
        audio.extend(input_at(-25.0));
        let sample = audio[..RATE as usize].to_vec();
        let plain = run_simple(&audio, &settings(None, Target::VozEnOff), None);
        let clean = run_simple(
            &audio,
            &settings(Some(NoiseLevel::Medio), Target::VozEnOff),
            Some(&sample),
        );
        let range = RATE as usize / 2..RATE as usize * 3 / 2;
        let drop = rms_db(&plain.samples[range.clone()]) - rms_db(&clean.samples[range]);
        assert!(drop >= 10.0, "{drop}");
    }

    #[test]
    fn noise_and_echo_together_lower_the_noise_as_much_as_the_noise_alone_and_keep_the_length() {
        let amp = 10f32.powf(-50.0 / 20.0) * 3f32.sqrt();
        let mut audio = noise(9, amp, RATE as usize * 2);
        audio.extend(input_at(-25.0));
        let sample = audio[..RATE as usize].to_vec();
        let alone = ChainSettings {
            noise: Some(NoiseLevel::Medio),
            ..settings(None, Target::VozEnOff)
        };
        let both = ChainSettings {
            echo: Some(EchoLevel::Medio),
            ..alone
        };
        let range = RATE as usize / 2..RATE as usize * 3 / 2;
        let level = |s: &ChainSettings| {
            let out = run_simple(&audio, s, Some(&sample)).samples;
            assert_eq!(out.len(), audio.len());
            rms_db(&out[range.clone()])
        };
        assert!(
            level(&both) <= level(&alone) + 0.5,
            "the echo removal must not bring the noise back"
        );
    }

    #[test]
    fn a_very_quiet_input_caps_the_gain() {
        let out = run_simple(&input_at(-70.0), &settings(None, Target::VozEnOff), None);
        assert!(out.gain_capped);
        assert!(out.after.integrated_lufs < Target::VozEnOff.lufs() - 5.0);
    }

    #[test]
    fn noise_removal_without_a_sample_is_an_error() {
        let result = run(
            &input_at(-25.0),
            RATE,
            &settings(Some(NoiseLevel::Suave), Target::Video),
            None,
            &mut |_| {},
            &AtomicBool::new(false),
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_cancelled_run_returns_an_error() {
        let result = run(
            &input_at(-25.0),
            RATE,
            &settings(None, Target::Video),
            None,
            &mut |_| {},
            &AtomicBool::new(true),
        );
        assert!(result.is_err());
    }

    #[test]
    fn progress_never_goes_back_and_ends_at_one() {
        let mut seen = Vec::new();
        run(
            &input_at(-25.0),
            RATE,
            &settings(None, Target::Video),
            None,
            &mut |p| seen.push(p),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert_eq!(seen.last(), Some(&1.0));
    }

    /// Bursts of a 300 Hz sine, 0.5 s each, alternating between two levels 12 dB apart, scaled
    /// so the whole measures `lufs`. Returns the audio and the centre of each burst.
    fn bursts_at(lufs: f32) -> (Vec<f32>, Vec<std::ops::Range<usize>>) {
        let burst = RATE as usize / 2;
        let mut audio = Vec::new();
        let mut centres = Vec::new();
        for i in 0..8 {
            let amp = if i % 2 == 0 { 0.2 } else { 0.05 };
            audio.extend(sine(RATE, 300.0, amp, 0.5));
            centres.push(i * burst + burst / 4..i * burst + burst * 3 / 4);
        }
        let heard = measure(&audio, RATE).unwrap().integrated_lufs;
        (scaled(&audio, lufs - heard), centres)
    }

    /// How much louder the loud bursts come out than the quiet ones, in dB.
    fn burst_spread(character: Option<Character>, lufs: f32) -> f32 {
        let (audio, centres) = bursts_at(lufs);
        let settings = ChainSettings {
            character,
            ..settings(None, Target::VozEnOff)
        };
        let out = run_simple(&audio, &settings, None).samples;
        let level = |parity: usize| {
            let sum: f32 = centres
                .iter()
                .enumerate()
                .filter(|(i, _)| i % 2 == parity)
                .map(|(_, r)| rms_db(&out[r.clone()]))
                .sum();
            sum / 4.0
        };
        level(0) - level(1)
    }

    #[test]
    fn the_same_voice_is_compressed_the_same_at_any_recording_level() {
        for character in [Some(Character::Radio), None] {
            let far = burst_spread(character, -44.0);
            let near = burst_spread(character, -20.0);
            assert!((far - near).abs() <= 0.5, "{character:?}: {far} and {near}");
            assert!(
                far < 12.0,
                "{character:?}: the compressor did not act ({far})"
            );
        }
    }

    #[test]
    fn silence_stays_silent() {
        let out = run_simple(&[0.0; 48_000], &settings(None, Target::Video), None);
        assert!(out.samples.iter().all(|x| *x == 0.0));
    }
}
