//! A list of microphones that the test programs.

use std::sync::{Arc, Mutex};

use dictifex_domain::ports::{MicInfo, Microphones};

#[derive(Clone)]
pub struct FakeMicrophones(Arc<Mutex<Result<Vec<MicInfo>, String>>>);

impl FakeMicrophones {
    pub fn with(mics: Vec<MicInfo>) -> Self {
        Self(Arc::new(Mutex::new(Ok(mics))))
    }

    pub fn fail_with(&self, message: &str) {
        *self.0.lock().unwrap() = Err(message.to_string());
    }

    pub fn set(&self, mics: Vec<MicInfo>) {
        *self.0.lock().unwrap() = Ok(mics);
    }
}

impl Microphones for FakeMicrophones {
    fn list(&self) -> Result<Vec<MicInfo>, String> {
        self.0.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mic(id: &str) -> MicInfo {
        MicInfo {
            id: id.into(),
            name: id.into(),
            is_default: id == "a",
        }
    }

    #[test]
    fn it_lists_what_was_programmed_and_can_fail() {
        let fake = FakeMicrophones::with(vec![mic("a"), mic("b")]);
        assert_eq!(fake.list().unwrap().len(), 2);
        fake.set(vec![]);
        assert!(fake.list().unwrap().is_empty());
        fake.fail_with("sin dispositivos");
        assert_eq!(fake.list(), Err("sin dispositivos".to_string()));
    }
}
