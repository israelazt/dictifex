//! Times the whole chain over 10 minutes of synthetic "voice": pink-ish noise modulated at
//! 3 Hz plus white noise at -55 dBFS, with 2 s of silence at the start.
//! Run with `cargo run --release -p dictifex-dsp --example chain_bench`.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use dictifex_dsp::chain::{run, ChainSettings};
use dictifex_dsp::dereverb::EchoLevel;
use dictifex_dsp::noise_level::NoiseLevel;
use dictifex_dsp::target::Target;
use dictifex_dsp::voice::Character;

const RATE: u32 = 48_000;
const MINUTES: usize = 10;

/// Ten minutes of synthetic voice with 2 s of silence at the start.
fn synthetic_voice() -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut uniform = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f32 / (1u64 << 52) as f32 - 1.0
    };
    let floor = 10f32.powf(-55.0 / 20.0) * 3f32.sqrt();
    let silence = RATE as usize * 2;
    let mut pink = 0.0_f32;
    (0..RATE as usize * 60 * MINUTES)
        .map(|i| {
            let white = uniform();
            pink = 0.97 * pink + 0.03 * white;
            let envelope = 0.5 + 0.5 * (std::f32::consts::TAU * 3.0 * i as f32 / RATE as f32).sin();
            let voice = if i < silence {
                0.0
            } else {
                8.0 * pink * envelope
            };
            voice + floor * uniform()
        })
        .collect()
}

/// One case: the chain over ten minutes, timed.
fn time_case(name: &str, audio: &[f32], settings: &ChainSettings) {
    let silence = RATE as usize * 2;
    let started = Instant::now();
    let out = run(
        audio,
        RATE,
        settings,
        Some(&audio[..silence - RATE as usize / 2]),
        &mut |_| {},
        &AtomicBool::new(false),
    );
    let seconds = started.elapsed().as_secs_f32();
    match out {
        Ok(o) => println!(
            "{name:<34} {seconds:>5.2} s  ({:.1} LUFS, {:.1} dBTP)",
            o.after.integrated_lufs, o.after.true_peak_db
        ),
        Err(e) => println!("{name}: error {e}"),
    }
}

fn main() {
    let audio = synthetic_voice();
    let base = ChainSettings {
        noise: Some(NoiseLevel::Medio),
        echo: None,
        character: None,
        target: Target::VozEnOff,
    };
    println!("{MINUTES} min, release:");
    time_case("noise (Medio)", &audio, &base);
    let echo = ChainSettings {
        echo: Some(EchoLevel::Medio),
        ..base
    };
    time_case("noise + echo (Medio)", &audio, &echo);
    let warm = ChainSettings {
        character: Some(Character::Calida),
        ..echo
    };
    time_case("noise + echo + Calida", &audio, &warm);
    let radio = ChainSettings {
        character: Some(Character::Radio),
        ..echo
    };
    time_case("noise + echo + Radio", &audio, &radio);
}
