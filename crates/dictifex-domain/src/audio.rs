//! Mono audio in memory and a stretch of it.

use std::sync::Arc;

/// Mono audio: `rate` samples per second, each in `-1.0..=1.0`.
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    pub rate: u32,
    pub samples: Arc<[f32]>,
}

impl Audio {
    pub fn new(rate: u32, samples: Vec<f32>) -> Self {
        Self {
            rate,
            samples: samples.into(),
        }
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// A stretch of samples: `start` is in, `end` is out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SampleRange {
    pub start: usize,
    pub end: usize,
}

impl SampleRange {
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl From<std::ops::Range<usize>> for SampleRange {
    fn from(range: std::ops::Range<usize>) -> Self {
        Self {
            start: range.start,
            end: range.end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_knows_its_length() {
        let range = SampleRange::from(10..25);
        assert_eq!(range.len(), 15);
        assert!(!range.is_empty());
        assert!(SampleRange { start: 5, end: 3 }.is_empty());
    }

    #[test]
    fn audio_clones_share_the_samples() {
        let audio = Audio::new(48_000, vec![0.0; 10]);
        let copy = audio.clone();
        assert!(Arc::ptr_eq(&audio.samples, &copy.samples));
        assert_eq!(copy.len(), 10);
    }
}
