//! The local date and time of a recording, and the phrase that says when it was made.

use crate::i18n::Lang;

/// A local date and time, down to the minute.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct LocalDateTime {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
}

const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
fn days_since_epoch(year: i32, month: u8, day: u8) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let month_shifted = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * month_shifted + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

impl LocalDateTime {
    fn day_number(&self) -> i64 {
        days_since_epoch(self.year, self.month, self.day)
    }

    /// `10:24`, 24-hour clock with two digits of minutes.
    fn clock(&self) -> String {
        format!("{}:{:02}", self.hour, self.minute)
    }

    /// `a las 10:24`, or `a la 1:05` for the hour one.
    fn at_clock(&self) -> String {
        let article = if self.hour == 1 { "a la" } else { "a las" };
        format!("{article} {}", self.clock())
    }
}

/// `today at 10:24`, `yesterday at 10:24`, `on 3 December at 10:24` (same year) or
/// `on 3 December 2025 at 10:24`.
fn recorded_in_english(now: LocalDateTime, at: LocalDateTime) -> String {
    let when = format!("at {}", at.clock());
    let month = MONTHS_EN[usize::from(at.month.clamp(1, 12)) - 1];
    match now.day_number() - at.day_number() {
        0 => format!("today {when}"),
        1 => format!("yesterday {when}"),
        _ if now.year == at.year => format!("on {} {month} {when}", at.day),
        _ => format!("on {} {month} {} {when}", at.day, at.year),
    }
}

/// How long ago a recording was made, said for the subtitle of a take:
/// `hoy a las 10:24`, `ayer a las 10:24`, `el 3 de diciembre a las 10:24` (same year) or
/// `el 3 de diciembre de 2025 a las 10:24`.
pub fn recorded_phrase(lang: Lang, now: LocalDateTime, at: LocalDateTime) -> String {
    if lang == Lang::En {
        return recorded_in_english(now, at);
    }
    let when = at.at_clock();
    let month = MONTHS[usize::from(at.month.clamp(1, 12)) - 1];
    match now.day_number() - at.day_number() {
        0 => format!("hoy {when}"),
        1 => format!("ayer {when}"),
        _ if now.year == at.year => format!("el {} de {month} {when}", at.day),
        _ => format!("el {} de {month} de {} {when}", at.day, at.year),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> LocalDateTime {
        LocalDateTime {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    #[test]
    fn the_same_day_says_hoy() {
        let now = date(2026, 12, 5, 18, 0);
        assert_eq!(
            recorded_phrase(Lang::Es, now, date(2026, 12, 5, 10, 24)),
            "hoy a las 10:24"
        );
    }

    #[test]
    fn the_day_before_says_ayer_even_across_midnight_and_month_ends() {
        assert_eq!(
            recorded_phrase(Lang::Es, date(2026, 12, 5, 0, 1), date(2026, 12, 4, 23, 59)),
            "ayer a las 23:59"
        );
        assert_eq!(
            recorded_phrase(Lang::Es, date(2026, 3, 1, 9, 0), date(2026, 2, 28, 10, 24)),
            "ayer a las 10:24"
        );
        assert_eq!(
            recorded_phrase(Lang::Es, date(2027, 1, 1, 9, 0), date(2026, 12, 31, 10, 5)),
            "ayer a las 10:05"
        );
    }

    #[test]
    fn the_same_year_names_the_day_and_the_month() {
        let now = date(2026, 12, 5, 18, 0);
        assert_eq!(
            recorded_phrase(Lang::Es, now, date(2026, 12, 3, 10, 24)),
            "el 3 de diciembre a las 10:24"
        );
    }

    #[test]
    fn another_year_adds_the_year() {
        let now = date(2026, 12, 5, 18, 0);
        assert_eq!(
            recorded_phrase(Lang::Es, now, date(2025, 12, 3, 10, 24)),
            "el 3 de diciembre de 2025 a las 10:24"
        );
    }

    #[test]
    fn the_hour_one_says_a_la() {
        let now = date(2026, 12, 5, 18, 0);
        assert_eq!(
            recorded_phrase(Lang::Es, now, date(2026, 12, 5, 1, 5)),
            "hoy a la 1:05"
        );
    }

    #[test]
    fn a_leap_day_counts_as_a_day() {
        assert_eq!(
            recorded_phrase(Lang::Es, date(2028, 3, 1, 9, 0), date(2028, 2, 29, 8, 0)),
            "ayer a las 8:00"
        );
    }

    #[test]
    fn it_is_said_in_english_too() {
        let now = date(2026, 12, 8, 12, 0);
        let said = |at| recorded_phrase(Lang::En, now, at);
        assert_eq!(said(date(2026, 12, 8, 10, 24)), "today at 10:24");
        assert_eq!(said(date(2026, 12, 7, 1, 5)), "yesterday at 1:05");
        assert_eq!(said(date(2026, 12, 3, 9, 0)), "on 3 December at 9:00");
        assert_eq!(said(date(2025, 1, 2, 9, 0)), "on 2 January 2025 at 9:00");
    }
}
