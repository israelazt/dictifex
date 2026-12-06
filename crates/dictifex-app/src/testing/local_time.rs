//! A local time that says what the test sets.

use std::sync::{Arc, Mutex};

use dictifex_domain::local_date::LocalDateTime;
use dictifex_domain::ports::LocalTime;

#[derive(Clone)]
pub struct FakeLocalTime(Arc<Mutex<LocalDateTime>>);

impl FakeLocalTime {
    pub fn at(time: LocalDateTime) -> Self {
        Self(Arc::new(Mutex::new(time)))
    }

    pub fn set(&self, time: LocalDateTime) {
        *self.0.lock().unwrap() = time;
    }
}

impl LocalTime for FakeLocalTime {
    fn now(&self) -> LocalDateTime {
        *self.0.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_the_time_that_was_set() {
        let time = LocalDateTime {
            year: 2026,
            month: 12,
            day: 5,
            hour: 10,
            minute: 24,
        };
        let fake = FakeLocalTime::at(time);
        assert_eq!(fake.now(), time);
        let later = LocalDateTime { hour: 11, ..time };
        fake.set(later);
        assert_eq!(fake.now(), later);
    }
}
