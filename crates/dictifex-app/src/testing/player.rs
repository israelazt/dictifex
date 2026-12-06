//! A player that records what it was asked and lets the test move its position.

use std::sync::{Arc, Mutex};

use dictifex_domain::modes::Listen;
use dictifex_domain::ports::Player;

/// One call made to the player.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCall {
    Load {
        rate: u32,
        original: usize,
        clean: Option<usize>,
    },
    Play {
        from: usize,
        source: Listen,
    },
    Pause,
    Switch(Listen),
    SetGains {
        original_db: f32,
        clean_db: f32,
    },
}

#[derive(Default)]
struct State {
    calls: Vec<PlayerCall>,
    position: usize,
    playing: bool,
    source: Listen,
    fail_next: Option<String>,
}

#[derive(Clone, Default)]
pub struct FakePlayer(Arc<Mutex<State>>);

impl FakePlayer {
    pub fn calls(&self) -> Vec<PlayerCall> {
        self.0.lock().unwrap().calls.clone()
    }

    /// Moves the position, as the sound card would while playing.
    pub fn set_position(&self, position: usize) {
        self.0.lock().unwrap().position = position;
    }

    /// The sound ends by itself.
    pub fn finish_playing(&self) {
        self.0.lock().unwrap().playing = false;
    }

    pub fn source(&self) -> Listen {
        self.0.lock().unwrap().source
    }

    pub fn fail_next(&self, message: &str) {
        self.0.lock().unwrap().fail_next = Some(message.to_string());
    }
}

impl Player for FakePlayer {
    fn load(
        &mut self,
        rate: u32,
        original: Arc<[f32]>,
        clean: Option<Arc<[f32]>>,
    ) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        if let Some(message) = state.fail_next.take() {
            return Err(message);
        }
        state.calls.push(PlayerCall::Load {
            rate,
            original: original.len(),
            clean: clean.map(|c| c.len()),
        });
        state.position = 0;
        state.playing = false;
        Ok(())
    }

    fn play(&mut self, from_sample: usize, source: Listen) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        if let Some(message) = state.fail_next.take() {
            return Err(message);
        }
        state.calls.push(PlayerCall::Play {
            from: from_sample,
            source,
        });
        state.position = from_sample;
        state.playing = true;
        state.source = source;
        Ok(())
    }

    fn pause(&mut self) {
        let mut state = self.0.lock().unwrap();
        state.calls.push(PlayerCall::Pause);
        state.playing = false;
    }

    fn switch(&mut self, source: Listen) {
        let mut state = self.0.lock().unwrap();
        state.calls.push(PlayerCall::Switch(source));
        state.source = source;
    }

    fn set_gains(&mut self, original_db: f32, clean_db: f32) {
        let mut state = self.0.lock().unwrap();
        state.calls.push(PlayerCall::SetGains {
            original_db,
            clean_db,
        });
    }

    fn position(&self) -> usize {
        self.0.lock().unwrap().position
    }

    fn is_playing(&self) -> bool {
        self.0.lock().unwrap().playing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_records_calls_and_follows_play_pause_and_switch() {
        let mut fake = FakePlayer::default();
        fake.load(48_000, vec![0.0; 10].into(), None).unwrap();
        fake.play(4, Listen::Limpio).unwrap();
        fake.set_position(6);
        fake.switch(Listen::Original);
        assert_eq!(
            (fake.position(), fake.is_playing(), fake.source()),
            (6, true, Listen::Original)
        );
        fake.pause();
        assert!(!fake.is_playing());
        assert_eq!(
            fake.calls()[0],
            PlayerCall::Load {
                rate: 48_000,
                original: 10,
                clean: None
            }
        );
        assert_eq!(fake.calls().len(), 4);
    }

    #[test]
    fn a_programmed_failure_happens_once() {
        let mut fake = FakePlayer::default();
        fake.fail_next("sin salida de audio");
        assert!(fake.play(0, Listen::Original).is_err());
        assert!(fake.play(0, Listen::Original).is_ok());
    }
}
