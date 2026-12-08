//! Probe 0.1 of Luminifex's `DICTIFEX_PLAN.md`: the clean audio must have as many samples as
//! the original and no shift (±1 sample). An editor places both files at the same time, so a
//! shifted voice would not match the lips.

use std::sync::atomic::AtomicBool;

use dictifex_dsp::chain::{self, ChainSettings};
use dictifex_dsp::dereverb::EchoLevel;
use dictifex_dsp::noise_level::NoiseLevel;
use dictifex_dsp::target::Target;
use dictifex_dsp::voice::Character;

const RATE: u32 = 48_000;
const SECONDS: usize = 10;
const CLICK_AT: usize = 240_000;
/// How far around the click the two signals are compared.
const WINDOW: usize = 2048;

/// Pink noise (Paul Kellet's filter over fixed-seed white noise) at about `db` dBFS RMS.
fn pink_noise(db: f32, count: usize) -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let (mut b0, mut b1, mut b2) = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut out: Vec<f32> = (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let white = (state >> 11) as f32 / (1u64 << 52) as f32 - 1.0;
            b0 = 0.99765 * b0 + white * 0.099_046;
            b1 = 0.963 * b1 + white * 0.296_516_4;
            b2 = 0.57 * b2 + white * 1.052_691_3;
            b0 + b1 + b2 + white * 0.1848
        })
        .collect();
    let rms = (out.iter().map(|x| x * x).sum::<f32>() / count as f32).sqrt();
    let gain = 10f32.powf(db / 20.0) / rms;
    out.iter_mut().for_each(|x| *x *= gain);
    out
}

/// The lag, in samples, at which `output` best matches `input` around the click.
fn lag_at_the_click(input: &[f32], output: &[f32]) -> isize {
    let from = CLICK_AT - WINDOW;
    let to = CLICK_AT + WINDOW;
    let score = |lag: isize| -> f32 {
        (from..to)
            .map(|i| input[i] * output[(i as isize + lag) as usize])
            .sum()
    };
    (-(WINDOW as isize)..=WINDOW as isize)
        .max_by(|a, b| score(*a).abs().total_cmp(&score(*b).abs()))
        .unwrap()
}

#[test]
fn every_combination_keeps_the_length_and_the_place_of_the_sound() {
    let mut input = pink_noise(-50.0, RATE as usize * SECONDS);
    input[CLICK_AT] = 0.9;
    let sample = input[..RATE as usize].to_vec();
    let noises = [
        None,
        Some(NoiseLevel::Suave),
        Some(NoiseLevel::Medio),
        Some(NoiseLevel::Fuerte),
    ];
    let echoes = [
        None,
        Some(EchoLevel::Suave),
        Some(EchoLevel::Medio),
        Some(EchoLevel::Fuerte),
    ];
    let voices = [None, Some(Character::Calida), Some(Character::Radio)];
    let mut shifted = Vec::new();
    for noise in noises {
        for echo in echoes {
            for character in voices {
                let settings = ChainSettings {
                    noise,
                    echo,
                    character,
                    target: Target::Video,
                };
                let out = chain::run(
                    &input,
                    RATE,
                    &settings,
                    Some(&sample),
                    &mut |_| {},
                    &AtomicBool::new(false),
                )
                .unwrap()
                .samples;
                assert_eq!(out.len(), input.len(), "{settings:?}");
                let lag = lag_at_the_click(&input, &out);
                if lag.abs() > 1 {
                    shifted.push((noise, echo, character, lag));
                }
            }
        }
    }
    assert!(shifted.is_empty(), "shifted: {shifted:?}");
}
