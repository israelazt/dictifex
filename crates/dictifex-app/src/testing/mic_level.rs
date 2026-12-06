//! An input volume that the test programs, and a record of what it was asked to set.

use std::sync::{Arc, Mutex};

use dictifex_domain::ports::MicLevel;

#[derive(Default)]
struct State {
    level: Option<f32>,
    broken: bool,
    sets: Vec<(String, f32)>,
}

#[derive(Clone, Default)]
pub struct FakeMicLevel(Arc<Mutex<State>>);

impl FakeMicLevel {
    pub fn at(level: f32) -> Self {
        let fake = Self::default();
        fake.0.lock().unwrap().level = Some(level);
        fake
    }

    /// The system stops answering about the volume.
    pub fn break_it(&self) {
        self.0.lock().unwrap().broken = true;
    }

    /// Someone moves the slider in the sound settings.
    pub fn move_outside(&self, level: f32) {
        self.0.lock().unwrap().level = Some(level);
    }

    pub fn sets(&self) -> Vec<(String, f32)> {
        self.0.lock().unwrap().sets.clone()
    }
}

impl MicLevel for FakeMicLevel {
    fn get(&self, _: &str) -> Result<f32, String> {
        let state = self.0.lock().unwrap();
        match (state.broken, state.level) {
            (false, Some(level)) => Ok(level),
            _ => Err("sin volumen".to_string()),
        }
    }

    fn set(&mut self, mic_id: &str, level: f32) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        if state.broken {
            return Err("sin volumen".to_string());
        }
        state.level = Some(level);
        state.sets.push((mic_id.to_string(), level));
        Ok(())
    }
}
