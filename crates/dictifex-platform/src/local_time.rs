//! The time on the wall, from Windows. Copied from imperifex (crates/imperifex-platform/src/
//! local_time.rs), adapted: it gives the date too.

use dictifex_domain::local_date::LocalDateTime;
use dictifex_domain::ports::LocalTime;
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Debug, Default)]
pub struct WindowsLocalTime;

impl LocalTime for WindowsLocalTime {
    fn now(&self) -> LocalDateTime {
        // SAFETY: it only gives the time.
        let time = unsafe { GetLocalTime() };
        let small = |value: u16| u8::try_from(value).unwrap_or(0);
        LocalDateTime {
            year: i32::from(time.wYear),
            month: small(time.wMonth),
            day: small(time.wDay),
            hour: small(time.wHour),
            minute: small(time.wMinute),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_date_and_a_time_of_a_day() {
        let now = WindowsLocalTime.now();
        assert!(now.year >= 2024);
        assert!((1..=12).contains(&now.month) && (1..=31).contains(&now.day));
        assert!(now.hour < 24 && now.minute < 60);
    }
}
