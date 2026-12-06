//! The level meter of the record mode (D6): 24 segments that fall at 20 dB per second, and
//! the sentence about the recent peak.

use std::collections::VecDeque;

/// Segments of the meter.
pub const SEGMENTS: usize = 24;
/// The level above which each segment is lit, in dBFS.
pub const SEGMENT_DB: [f32; SEGMENTS] = [
    -48.0, -46.0, -44.0, -42.0, -40.0, -38.0, -36.0, -34.0, -32.0, -30.0, -28.0, -26.0, -24.0,
    -22.0, -20.0, -18.0, -16.0, -14.0, -12.0, -9.75, -7.5, -5.25, -3.0, -1.5,
];
/// How fast the lit segments fall.
const FALL_DB_PER_SECOND: f32 = 20.0;
/// How long a peak counts as recent.
const RECENT_MS: u64 = 1500;
/// Below this level the status is fine.
const NEAR_LIMIT_DB: f32 = -12.0;
/// Above this level the status is too loud.
const TOO_LOUD_DB: f32 = -3.0;

/// The colour zone of a segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterZone {
    Mint,
    Orange,
    Red,
}

/// The zone of segment `index` (0 to 23).
pub fn zone(index: usize) -> MeterZone {
    match index {
        0..=17 => MeterZone::Mint,
        18..=21 => MeterZone::Orange,
        _ => MeterZone::Red,
    }
}

/// What the text next to the meter says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterStatus {
    Correct,
    NearLimit,
    TooLoud,
}

/// The status for the highest recent peak, in dBFS.
pub fn meter_status(recent_max_db: f32) -> MeterStatus {
    if recent_max_db > TOO_LOUD_DB {
        MeterStatus::TooLoud
    } else if recent_max_db >= NEAR_LIMIT_DB {
        MeterStatus::NearLimit
    } else {
        MeterStatus::Correct
    }
}

/// The meter: it gets the peak of each block of audio and says what is lit.
#[derive(Debug, Clone)]
pub struct Meter {
    level_db: f32,
    at_ms: u64,
    recent: VecDeque<(u64, f32)>,
}

impl Default for Meter {
    fn default() -> Self {
        Self::new()
    }
}

impl Meter {
    pub fn new() -> Self {
        Self {
            level_db: f32::NEG_INFINITY,
            at_ms: 0,
            recent: VecDeque::new(),
        }
    }

    /// The shown level at `now_ms`: the last one, fallen since then.
    pub fn level_db(&self, now_ms: u64) -> f32 {
        let seconds = now_ms.saturating_sub(self.at_ms) as f32 / 1000.0;
        self.level_db - FALL_DB_PER_SECOND * seconds
    }

    /// A new peak (dBFS) measured at `now_ms`; times only go forward.
    pub fn feed(&mut self, peak_db: f32, now_ms: u64) {
        self.level_db = peak_db.max(self.level_db(now_ms));
        self.at_ms = now_ms;
        self.recent.push_back((now_ms, peak_db));
        while self
            .recent
            .front()
            .is_some_and(|(at, _)| now_ms.saturating_sub(*at) > RECENT_MS)
        {
            self.recent.pop_front();
        }
    }

    /// How many segments are lit at `now_ms`.
    pub fn lit(&self, now_ms: u64) -> usize {
        let level = self.level_db(now_ms);
        SEGMENT_DB
            .iter()
            .filter(|threshold| level >= **threshold)
            .count()
    }

    /// The highest peak of the last 1.5 seconds (`-inf` when there is none).
    pub fn recent_max(&self, now_ms: u64) -> f32 {
        self.recent
            .iter()
            .filter(|(at, _)| now_ms.saturating_sub(*at) <= RECENT_MS)
            .fold(f32::NEG_INFINITY, |m, (_, peak)| m.max(*peak))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_24_thresholds_and_their_zones_are_the_ones_of_the_design() {
        assert_eq!(SEGMENT_DB.len(), 24);
        assert_eq!(SEGMENT_DB[0], -48.0);
        assert_eq!(SEGMENT_DB[17], -14.0);
        assert_eq!(&SEGMENT_DB[18..], &[-12.0, -9.75, -7.5, -5.25, -3.0, -1.5]);
        assert!(SEGMENT_DB.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(zone(0), MeterZone::Mint);
        assert_eq!(zone(17), MeterZone::Mint);
        assert_eq!(zone(18), MeterZone::Orange);
        assert_eq!(zone(21), MeterZone::Orange);
        assert_eq!(zone(22), MeterZone::Red);
        assert_eq!(zone(23), MeterZone::Red);
    }

    #[test]
    fn a_fresh_meter_is_dark() {
        let meter = Meter::new();
        assert_eq!(meter.lit(0), 0);
        assert_eq!(meter.recent_max(0), f32::NEG_INFINITY);
    }

    #[test]
    fn a_peak_lights_the_segments_below_it() {
        let mut meter = Meter::new();
        meter.feed(-6.0, 0);
        assert_eq!(meter.lit(0), 21);
        meter.feed(0.0, 10);
        assert_eq!(meter.lit(10), 24);
    }

    #[test]
    fn without_signal_the_level_falls_20_db_per_second() {
        let mut meter = Meter::new();
        meter.feed(-6.0, 1000);
        assert!((meter.level_db(1500) + 16.0).abs() < 1e-4);
        assert_eq!(meter.lit(1500), 17);
        assert_eq!(meter.lit(3200), 0);
    }

    #[test]
    fn a_lower_peak_does_not_pull_the_level_down_faster_than_the_fall() {
        let mut meter = Meter::new();
        meter.feed(-6.0, 0);
        meter.feed(-60.0, 100);
        assert!((meter.level_db(100) + 8.0).abs() < 1e-4);
    }

    #[test]
    fn the_recent_max_forgets_a_peak_after_a_second_and_a_half() {
        let mut meter = Meter::new();
        meter.feed(-2.0, 0);
        meter.feed(-30.0, 1000);
        assert_eq!(meter.recent_max(1500), -2.0);
        assert_eq!(meter.recent_max(1501), -30.0);
        meter.feed(-40.0, 3000);
        assert_eq!(meter.recent_max(3000), -40.0);
    }

    #[test]
    fn the_status_changes_at_its_borders() {
        assert_eq!(meter_status(-12.01), MeterStatus::Correct);
        assert_eq!(meter_status(-12.0), MeterStatus::NearLimit);
        assert_eq!(meter_status(-3.0), MeterStatus::NearLimit);
        assert_eq!(meter_status(-2.99), MeterStatus::TooLoud);
        assert_eq!(meter_status(f32::NEG_INFINITY), MeterStatus::Correct);
    }
}
