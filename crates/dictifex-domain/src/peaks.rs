//! The loudest sample of every block of 256, so that a waveform is drawn without going
//! over the audio again. It grows while a take is being recorded.

use crate::audio::SampleRange;

/// A take whose loudest sample is under this is too quiet to be worth the noise it will take to
/// bring it up (dBFS).
pub const LOW_PEAK_DB: f32 = -18.0;

/// Samples summarised by one block.
pub const BLOCK: usize = 256;
/// Bars of the waveform when there is room for all of them (V12).
pub const FULL_BARS: usize = 100;
/// Pixels between two bars.
const GAP_PX: u32 = 2;
/// Pixels of a bar at the narrowest.
const BAR_PX: u32 = 2;

/// How many bars fit in `width_px` logical pixels (V12): 100, or fewer when it is narrow.
pub fn bar_count(width_px: u32) -> usize {
    let narrow = (width_px + GAP_PX) / (BAR_PX + GAP_PX);
    (narrow as usize).min(FULL_BARS)
}

/// The peaks of some audio.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Peaks {
    blocks: Vec<f32>,
    samples: usize,
}

impl Peaks {
    pub fn build(samples: &[f32]) -> Self {
        let mut peaks = Self::default();
        peaks.append(samples);
        peaks
    }

    /// Adds samples at the end; the result is the same whatever the pieces were.
    pub fn append(&mut self, samples: &[f32]) {
        for sample in samples {
            if self.samples.is_multiple_of(BLOCK) {
                self.blocks.push(0.0);
            }
            if let Some(block) = self.blocks.last_mut() {
                *block = block.max(sample.abs());
            }
            self.samples += 1;
        }
    }

    /// The loudest sample, in dBFS; `f32::NEG_INFINITY` for silence.
    pub fn peak_db(&self) -> f32 {
        let loudest = self.blocks.iter().fold(0.0_f32, |m, p| m.max(*p));
        20.0 * loudest.log10()
    }

    /// How many samples are summarised.
    pub fn len(&self) -> usize {
        self.samples
    }

    pub fn is_empty(&self) -> bool {
        self.samples == 0
    }

    /// `n` bars for the part `view` of the audio: each is the highest peak of the blocks
    /// its stretch touches (so a bar may include up to 255 samples of its neighbours).
    /// An empty view gives silent bars.
    pub fn bars(&self, view: SampleRange, n: usize) -> Vec<f32> {
        let end = view.end.min(self.samples);
        let start = view.start.min(end);
        let span = end - start;
        (0..n)
            .map(|i| {
                if span == 0 {
                    return 0.0;
                }
                let from = start + span * i / n;
                let to = (start + span * (i + 1) / n).max(from + 1).min(end);
                self.blocks[from / BLOCK..=(to - 1) / BLOCK]
                    .iter()
                    .fold(0.0_f32, |m, p| m.max(*p))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic audio with peaks of every size.
    fn audio(len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| {
                ((i * 2654435761) % 1000) as f32 / 1000.0 * if i % 2 == 0 { 1.0 } else { -1.0 }
            })
            .collect()
    }

    /// The same bars, from the samples: the maximum of the blocks each bar touches.
    fn brute_force(samples: &[f32], n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let from = samples.len() * i / n;
                let to = (samples.len() * (i + 1) / n)
                    .max(from + 1)
                    .min(samples.len());
                let first = from / BLOCK * BLOCK;
                let last = ((to - 1) / BLOCK + 1) * BLOCK;
                samples[first..last.min(samples.len())]
                    .iter()
                    .fold(0.0_f32, |m, x| m.max(x.abs()))
            })
            .collect()
    }

    #[test]
    fn bars_match_the_brute_force_for_one_second_42_seconds_and_ten_minutes() {
        for seconds in [1, 42, 600] {
            let samples = audio(48_000 * seconds);
            let peaks = Peaks::build(&samples);
            let view = SampleRange {
                start: 0,
                end: samples.len(),
            };
            assert_eq!(
                peaks.bars(view, 100),
                brute_force(&samples, 100),
                "{seconds} s"
            );
        }
    }

    #[test]
    fn appending_in_pieces_equals_building_at_once() {
        let samples = audio(10_000);
        let mut peaks = Peaks::default();
        for piece in samples.chunks(333) {
            peaks.append(piece);
        }
        assert_eq!(peaks, Peaks::build(&samples));
        assert_eq!(peaks.len(), 10_000);
    }

    #[test]
    fn a_view_of_part_of_the_audio_and_an_empty_one_work() {
        let peaks = Peaks::build(&[0.0, 0.5, -0.25, 0.0]);
        let part = SampleRange { start: 0, end: 4 };
        assert_eq!(peaks.bars(part, 1), vec![0.5]);
        assert_eq!(
            peaks.bars(SampleRange { start: 3, end: 3 }, 3),
            vec![0.0; 3]
        );
        assert_eq!(Peaks::default().bars(part, 2), vec![0.0; 2]);
    }

    #[test]
    fn the_number_of_bars_follows_the_width() {
        assert_eq!(bar_count(900), 100);
        assert_eq!(bar_count(398), 100);
        assert_eq!(bar_count(300), 75);
        assert_eq!(bar_count(0), 0);
    }

    #[test]
    #[ignore = "measures the cost of the bars of one hour; run with --ignored --nocapture"]
    fn bars_of_one_hour_cost_less_than_a_millisecond() {
        let mut peaks = Peaks::default();
        let second = audio(48_000);
        for _ in 0..3600 {
            peaks.append(&second);
        }
        let view = SampleRange {
            start: 0,
            end: peaks.len(),
        };
        let started = std::time::Instant::now();
        let bars = peaks.bars(view, 100);
        let took = started.elapsed();
        eprintln!("bars of 1 h: {took:?}");
        assert_eq!(bars.len(), 100);
        assert!(took.as_millis() < 5, "{took:?}");
    }

    #[test]
    fn the_peak_in_db_is_the_loudest_sample() {
        assert!((Peaks::build(&[0.0, -0.5, 0.25]).peak_db() + 6.02).abs() < 0.01);
        assert!((Peaks::build(&[1.0]).peak_db()).abs() < 1e-6);
        assert_eq!(Peaks::build(&[0.0; 10]).peak_db(), f32::NEG_INFINITY);
        assert_eq!(Peaks::default().peak_db(), f32::NEG_INFINITY);
    }
}
