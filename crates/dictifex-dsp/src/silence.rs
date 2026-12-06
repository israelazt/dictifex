//! Finds the noise sample: the first stretch of silence of a take (decision D11).

use std::ops::Range;

use crate::level::rms_db;

/// Length of each analysis window.
const WINDOW_MS: usize = 10;
/// A silent window is at most this far above the floor.
const ABOVE_FLOOR_DB: f32 = 6.0;
/// A silent window is also never louder than this.
const ABSOLUTE_MAX_DB: f32 = -40.0;
/// The shortest silence that is worth learning from.
const MIN_RUN_MS: usize = 300;
/// The sample never lasts more than this.
const MAX_SAMPLE_MS: usize = 3000;
/// Taken off the end of the run so the sample never touches the start of the voice.
const TAIL_MARGIN_MS: usize = 50;

/// The samples of the first silence of `samples`, or `None` when there is not one.
pub fn first_silence(samples: &[f32], rate: u32) -> Option<Range<usize>> {
    let window = rate as usize * WINDOW_MS / 1000;
    if window == 0 || samples.len() < window {
        return None;
    }
    let levels: Vec<f32> = samples.chunks_exact(window).map(rms_db).collect();
    let threshold = (floor_db(&levels) + ABOVE_FLOOR_DB).min(ABSOLUTE_MAX_DB);
    let min_run = MIN_RUN_MS / WINDOW_MS;
    let (first, count) = first_run(&levels, threshold, min_run)?;
    let start = first * window;
    let end = (first + count) * window - rate as usize * TAIL_MARGIN_MS / 1000;
    let end = end.min(start + rate as usize * MAX_SAMPLE_MS / 1000);
    (end > start).then_some(start..end)
}

/// The 10th percentile of the window levels.
fn floor_db(levels: &[f32]) -> f32 {
    let mut sorted = levels.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[(sorted.len() - 1) / 10]
}

/// Index and length of the first run of at least `min_run` windows at or below `threshold`.
fn first_run(levels: &[f32], threshold: f32, min_run: usize) -> Option<(usize, usize)> {
    let mut start = 0;
    let mut count = 0;
    for (i, level) in levels.iter().enumerate() {
        if *level <= threshold {
            if count == 0 {
                start = i;
            }
            count += 1;
        } else {
            if count >= min_run {
                return Some((start, count));
            }
            count = 0;
        }
    }
    (count >= min_run).then_some((start, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{noise, sine};

    const RATE: u32 = 48_000;

    /// White noise whose RMS is `db` dBFS (uniform noise has rms = amp / √3).
    fn hush(db: f32, seconds: f32) -> Vec<f32> {
        let amp = 10f32.powf(db / 20.0) * 3f32.sqrt();
        noise(11, amp, (RATE as f32 * seconds) as usize)
    }

    fn tone(seconds: f32) -> Vec<f32> {
        sine(RATE, 1000.0, 0.1, seconds)
    }

    fn secs(range: Range<usize>) -> (f32, f32) {
        (
            range.start as f32 / RATE as f32,
            range.end as f32 / RATE as f32,
        )
    }

    #[test]
    fn a_silence_at_the_start_is_found_minus_the_tail_margin() {
        let audio = [hush(-60.0, 2.0), tone(3.0)].concat();
        let (a, b) = secs(first_silence(&audio, RATE).unwrap());
        assert!(a.abs() < 0.01 && (b - 1.95).abs() < 0.01, "{a} {b}");
    }

    #[test]
    fn a_silence_after_some_voice_is_found_there() {
        let audio = [tone(4.0), hush(-60.0, 2.0), tone(2.0)].concat();
        let (a, b) = secs(first_silence(&audio, RATE).unwrap());
        assert!((a - 4.0).abs() < 0.01 && (b - 5.95).abs() < 0.01, "{a} {b}");
    }

    #[test]
    fn the_sample_never_lasts_more_than_three_seconds() {
        let audio = [hush(-60.0, 6.0), tone(2.0)].concat();
        let (a, b) = secs(first_silence(&audio, RATE).unwrap());
        assert!(a.abs() < 0.01 && (b - 3.0).abs() < 0.01, "{a} {b}");
    }

    #[test]
    fn a_pause_of_0_2_seconds_is_not_enough() {
        let audio = [tone(3.0), hush(-60.0, 0.2), tone(3.0)].concat();
        assert_eq!(first_silence(&audio, RATE), None);
    }

    #[test]
    fn half_a_second_of_silence_before_the_voice_is_enough() {
        let audio = [hush(-70.0, 0.45), tone(3.0)].concat();
        let (a, b) = secs(first_silence(&audio, RATE).unwrap());
        assert!(a.abs() < 0.01 && (b - 0.4).abs() < 0.01, "{a} {b}");
    }

    #[test]
    fn noise_louder_than_minus_40_dbfs_is_not_silence() {
        assert_eq!(first_silence(&hush(-30.0, 10.0), RATE), None);
    }

    #[test]
    fn nothing_or_too_little_audio_has_no_silence() {
        assert_eq!(first_silence(&[], RATE), None);
        assert_eq!(first_silence(&[0.0; 100], RATE), None);
    }
}
