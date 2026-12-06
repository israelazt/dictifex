//! A look-ahead peak limiter (decision D12). It sees the peak 5 ms before it comes, so the
//! gain goes down in a straight line and no peak passes the ceiling.

use std::collections::VecDeque;

/// How far ahead the limiter looks.
const LOOKAHEAD_SECONDS: f32 = 0.005;
/// Time constant with which the gain comes back after a peak.
const RELEASE_SECONDS: f32 = 0.080;

/// Limits `samples` so that no sample goes above `ceiling_db` (dBFS). The output has the
/// length of the input and is aligned with it.
pub fn limit(samples: &[f32], rate: u32, ceiling_db: f32) -> Vec<f32> {
    let ceiling = 10f32.powf(ceiling_db / 20.0);
    let lookahead = ((rate as f32 * LOOKAHEAD_SECONDS) as usize).max(1);
    let release = 1.0 - (-1.0 / (RELEASE_SECONDS * rate as f32)).exp();
    let needed = |i: usize| match samples.get(i) {
        Some(x) if x.abs() > ceiling => ceiling / x.abs(),
        _ => 1.0,
    };
    let mut ahead = Ahead::new(lookahead);
    let mut smoother = Smoother::new(lookahead + 1);
    let mut gain = 1.0_f32;
    let mut out = Vec::with_capacity(samples.len());
    for (i, x) in samples.iter().enumerate() {
        let floor = ahead.minimum(i, &needed);
        let wanted = smoother.push(floor);
        gain = if wanted < gain {
            wanted
        } else {
            gain + release * (wanted - gain)
        };
        out.push(x * gain);
    }
    out
}

/// The minimum of `needed(j)` for `j` in `i..=i + lookahead`, with a monotonic queue.
struct Ahead {
    lookahead: usize,
    next: usize,
    queue: VecDeque<(usize, f32)>,
}

impl Ahead {
    fn new(lookahead: usize) -> Self {
        Self {
            lookahead,
            next: 0,
            queue: VecDeque::new(),
        }
    }

    /// Call with consecutive `i` starting at 0.
    fn minimum(&mut self, i: usize, needed: &dyn Fn(usize) -> f32) -> f32 {
        while self.next <= i + self.lookahead {
            let value = needed(self.next);
            while self.queue.back().is_some_and(|(_, v)| *v >= value) {
                self.queue.pop_back();
            }
            self.queue.push_back((self.next, value));
            self.next += 1;
        }
        while self.queue.front().is_some_and(|(j, _)| *j < i) {
            self.queue.pop_front();
        }
        self.queue.front().map_or(1.0, |(_, v)| *v)
    }
}

/// A moving average over the last `size` values (fewer at the start).
struct Smoother {
    size: usize,
    values: VecDeque<f32>,
    sum: f64,
}

impl Smoother {
    fn new(size: usize) -> Self {
        Self {
            size,
            values: VecDeque::with_capacity(size + 1),
            sum: 0.0,
        }
    }

    fn push(&mut self, value: f32) -> f32 {
        self.values.push_back(value);
        self.sum += f64::from(value);
        if self.values.len() > self.size {
            self.sum -= self.values.pop_front().map_or(0.0, f64::from);
        }
        (self.sum / self.values.len() as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::peak_db;
    use crate::testing::sine;

    const RATE: u32 = 48_000;

    #[test]
    fn a_train_of_loud_impulses_never_passes_the_ceiling() {
        let mut audio = vec![0.0_f32; RATE as usize];
        for i in (1000..audio.len()).step_by(4800) {
            audio[i] = 2.0;
        }
        let out = limit(&audio, RATE, -1.5);
        assert_eq!(out.len(), audio.len());
        assert!(peak_db(&out) <= -1.5 + 1e-3, "{}", peak_db(&out));
        assert!(peak_db(&out) > -1.6, "the peak should land on the ceiling");
    }

    #[test]
    fn a_loud_sine_is_held_under_the_ceiling() {
        let out = limit(&sine(RATE, 440.0, 1.5, 1.0), RATE, -1.5);
        assert!(peak_db(&out) <= -1.5 + 1e-3, "{}", peak_db(&out));
    }

    #[test]
    fn a_signal_under_the_ceiling_comes_out_identical_and_aligned() {
        let audio = sine(RATE, 440.0, 0.5, 0.5);
        let out = limit(&audio, RATE, -1.5);
        let worst = audio
            .iter()
            .zip(&out)
            .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(worst < 1e-6, "{worst}");
    }

    #[test]
    fn the_gain_comes_back_after_a_peak() {
        let mut audio = vec![0.3_f32; RATE as usize * 2];
        audio[1000] = 3.0;
        let out = limit(&audio, RATE, -1.5);
        assert!((out[RATE as usize * 2 - 1] - 0.3).abs() < 0.01);
    }

    #[test]
    fn nothing_in_nothing_out() {
        assert!(limit(&[], RATE, -1.5).is_empty());
    }
}
