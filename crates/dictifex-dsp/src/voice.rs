//! The character of the voice: the tone of a dynamic studio microphone such as the Shure SM7B,
//! reached from a condenser one. It is warmth in the lows, a rounder presence, less of the
//! brightness a condenser adds, and the sibilants (the "s") held back.
//!
//! "Natural" is the absence of a character: the voice is not touched.

use crate::compressor::Compression;
use crate::eq::Biquad;

/// How the voice is shaped. "Natural" is `None` where this is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Character {
    /// Warmer and softer, still natural.
    Calida,
    /// Dense and close, like a radio voice.
    Radio,
}

/// The numbers a [`Character`] stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    /// Lows added below 160 Hz (the proximity warmth).
    pub warmth_db: f32,
    /// Taken out around 300 Hz, where a close condenser gets boxy.
    pub box_cut_db: f32,
    /// Added around 3.5 kHz, wide: the presence of a dynamic microphone.
    pub presence_db: f32,
    /// Added above `air_hz` (negative: the air of a condenser is taken down).
    pub air_db: f32,
    /// Where the air starts.
    pub air_hz: f32,
    /// How much of the sibilance beyond its natural share is taken out, 0 to 1.
    pub de_ess: f32,
    /// The compression after the tone.
    pub compression: Compression,
}

impl Character {
    pub fn tone(self) -> Tone {
        match self {
            Self::Calida => Tone {
                warmth_db: 2.5,
                box_cut_db: -1.5,
                presence_db: 1.5,
                air_db: -3.0,
                air_hz: 9000.0,
                de_ess: 0.5,
                compression: crate::compressor::SOFT,
            },
            Self::Radio => Tone {
                warmth_db: 4.0,
                box_cut_db: -2.5,
                presence_db: 2.5,
                air_db: -7.0,
                air_hz: 7000.0,
                de_ess: 1.0,
                compression: Compression {
                    threshold_db: -30.0,
                    ratio: 4.0,
                    knee_db: 8.0,
                    attack_seconds: 0.006,
                    release_seconds: 0.100,
                },
            },
        }
    }
}

/// The sibilance band.
const ESS_HZ: f32 = 6500.0;
/// The band holds this share of the power (power ratio, band over everything) in a normal voice;
/// above it the "s" is too loud.
const ESS_SHARE: f32 = 0.12;
/// The most the band is turned down, in dB.
const MAX_REDUCTION_DB: f32 = 9.0;
/// Time constant of the level followers.
const FOLLOW_SECONDS: f32 = 0.004;
/// How fast the reduction lets go.
const RELEASE_SECONDS: f32 = 0.030;

impl Tone {
    /// Shapes `samples` (audio at `rate` Hz) in place: tone, then de-esser. For the chain, which
    /// compresses in between, the two steps are also separate.
    pub fn apply(&self, samples: &mut [f32], rate: u32) {
        self.equalize(samples, rate);
        self.de_ess(samples, rate);
    }

    /// The tone: warmth, the cut of the box, presence and less air.
    pub fn equalize(&self, samples: &mut [f32], rate: u32) {
        for mut filter in [
            Biquad::low_shelf(rate, 160.0, self.warmth_db),
            Biquad::peaking(rate, 300.0, 1.0, self.box_cut_db),
            Biquad::peaking(rate, 3500.0, 0.7, self.presence_db),
            Biquad::high_shelf(rate, self.air_hz, self.air_db),
        ] {
            filter.process(samples);
        }
    }

    /// Turns the sibilance band down when it holds more of the power than a normal voice does.
    /// It goes after the compressor, which would raise the "s" again.
    pub fn de_ess(&self, samples: &mut [f32], rate: u32) {
        if self.de_ess <= 0.0 {
            return;
        }
        let follow = 1.0 - (-1.0 / (FOLLOW_SECONDS * rate as f32)).exp();
        let release = 1.0 - (-1.0 / (RELEASE_SECONDS * rate as f32)).exp();
        let mut band = Biquad::band_pass(rate, ESS_HZ, 1.0);
        let (mut band_power, mut all_power, mut reduction_db) = (0.0_f32, 0.0_f32, 0.0_f32);
        for sample in samples {
            let in_band = band.tick(*sample);
            band_power += follow * (in_band * in_band - band_power);
            all_power += follow * (*sample * *sample - all_power);
            let share = band_power / (all_power + 1e-12);
            let wanted = if share > ESS_SHARE && all_power > 1e-9 {
                (15.0 * (share / ESS_SHARE).log10() * self.de_ess).min(MAX_REDUCTION_DB)
            } else {
                0.0
            };
            let speed = if wanted > reduction_db {
                follow
            } else {
                release
            };
            reduction_db += speed * (wanted - reduction_db);
            // Almost always there is nothing to turn down: no power to compute then.
            if reduction_db > 1e-3 {
                let kept = 10f32.powf(-reduction_db / 20.0);
                // Only the band is turned down: what is outside it stays as it was.
                *sample += (kept - 1.0) * in_band;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::rms_db;
    use crate::testing::{noise, sine};

    const RATE: u32 = 48_000;

    fn shaped(input: &[f32], character: Character) -> Vec<f32> {
        let mut out = input.to_vec();
        character.tone().apply(&mut out, RATE);
        out
    }

    /// How many dB the character adds to a sine of `hz`.
    fn change_at(hz: f32, character: Character) -> f32 {
        let input = sine(RATE, hz, 0.1, 2.0);
        let out = shaped(&input, character);
        let tail = RATE as usize;
        rms_db(&out[tail..]) - rms_db(&input[tail..])
    }

    #[test]
    fn both_characters_warm_the_lows_and_take_the_air_down() {
        for character in [Character::Calida, Character::Radio] {
            assert!(change_at(80.0, character) > 1.5, "{character:?} lows");
            assert!(change_at(16_000.0, character) < -2.0, "{character:?} air");
            assert!(
                change_at(1000.0, character).abs() < 1.0,
                "{character:?} middle"
            );
        }
    }

    #[test]
    fn radio_goes_further_than_calida() {
        assert!(change_at(80.0, Character::Radio) > change_at(80.0, Character::Calida));
        assert!(change_at(16_000.0, Character::Radio) < change_at(16_000.0, Character::Calida));
    }

    /// A voice-like tone at 200 Hz and a burst of sibilance (noise above 5 kHz) in the middle.
    fn voice_with_an_s() -> Vec<f32> {
        let mut audio = sine(RATE, 200.0, 0.15, 2.0);
        let mut hiss = noise(9, 0.25, RATE as usize / 4);
        let mut high = Biquad::band_pass(RATE, 6500.0, 1.0);
        high.process(&mut hiss);
        let start = RATE as usize;
        for (a, h) in audio[start..].iter_mut().zip(&hiss) {
            *a += h * 3.0;
        }
        audio
    }

    fn band_level(audio: &[f32]) -> f32 {
        let mut copy = audio.to_vec();
        Biquad::band_pass(RATE, 6500.0, 1.0).process(&mut copy);
        rms_db(&copy)
    }

    #[test]
    fn a_loud_s_is_turned_down_more_than_the_rest_of_the_voice() {
        let input = voice_with_an_s();
        let s = RATE as usize + 2000..RATE as usize + 10_000;
        let voice = RATE as usize / 4..RATE as usize / 2;
        let out = shaped(&input, Character::Radio);
        let s_drop = band_level(&input[s.clone()]) - band_level(&out[s]);
        let voice_change = rms_db(&input[voice.clone()]) - rms_db(&out[voice]);
        assert!(s_drop > 4.0, "the s only fell {s_drop} dB");
        assert!(
            voice_change.abs() < 3.0,
            "the voice changed {voice_change} dB"
        );
    }

    #[test]
    fn silence_stays_silent_and_the_length_does_not_change() {
        for len in [0, 1, 5000] {
            assert_eq!(shaped(&vec![0.0; len], Character::Radio), vec![0.0; len]);
        }
    }
}
