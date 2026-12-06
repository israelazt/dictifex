//! Times as the interface writes them: `m:ss`, and `h:mm:ss` from one hour.

/// Whole seconds in `samples` at `rate` Hz, truncated (0:42 is 42.0 to 42.999 s).
fn whole_seconds(samples: u64, rate: u32) -> u64 {
    samples / u64::from(rate.max(1))
}

/// Seconds rounded up.
fn ceil_seconds(samples: u64, rate: u32) -> u64 {
    samples.div_ceil(u64::from(rate.max(1)))
}

fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{}:{seconds:02}", minutes)
    }
}

/// The length or position `samples` as `m:ss` (`h:mm:ss` from one hour), truncating.
pub fn short(samples: u64, rate: u32) -> String {
    clock(whole_seconds(samples, rate))
}

/// A stretch for the noise explanation: start truncated and end rounded up, as `0:00 a 0:03`.
pub fn interval(start: u64, end: u64, rate: u32) -> String {
    format!(
        "{} a {}",
        clock(whole_seconds(start, rate)),
        clock(ceil_seconds(end, rate))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn at(seconds: f64) -> u64 {
        (seconds * f64::from(RATE)) as u64
    }

    #[test]
    fn short_truncates_and_switches_to_hours_at_3600_seconds() {
        assert_eq!(short(0, RATE), "0:00");
        assert_eq!(short(at(59.9), RATE), "0:59");
        assert_eq!(short(at(60.0), RATE), "1:00");
        assert_eq!(short(at(42.999), RATE), "0:42");
        assert_eq!(short(at(3599.0), RATE), "59:59");
        assert_eq!(short(at(3600.0), RATE), "1:00:00");
        assert_eq!(short(at(3725.0), RATE), "1:02:05");
    }

    #[test]
    fn an_interval_truncates_the_start_and_rounds_the_end_up() {
        assert_eq!(interval(0, at(2.0), RATE), "0:00 a 0:02");
        assert_eq!(interval(0, at(1.9), RATE), "0:00 a 0:02");
        assert_eq!(interval(at(4.5), at(5.9), RATE), "0:04 a 0:06");
    }
}
