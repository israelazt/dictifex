//! Listening to the open take (D15, V14): play, pause, jump to a point, and change between the
//! original and the clean version at the same sample.

use std::sync::Arc;

use dictifex_domain::modes::Listen;
use dictifex_domain::ports::Player;

pub struct PlaybackService {
    player: Box<dyn Player>,
    rate: u32,
    original: Arc<[f32]>,
    clean: Option<Arc<[f32]>>,
    wanted: Listen,
    /// Where the head is while nothing plays.
    head: usize,
    playing: bool,
}

impl PlaybackService {
    pub fn new(player: Box<dyn Player>) -> Self {
        Self {
            player,
            rate: 48_000,
            original: Arc::from(Vec::new()),
            clean: None,
            wanted: Listen::default(),
            head: 0,
            playing: false,
        }
    }

    /// A take was opened: stops what was playing and puts the head at the start.
    pub fn load(
        &mut self,
        rate: u32,
        original: Arc<[f32]>,
        clean: Option<Arc<[f32]>>,
    ) -> Result<(), String> {
        self.player.pause();
        self.rate = rate;
        self.original = original;
        self.clean = clean;
        self.head = 0;
        self.playing = false;
        self.player.set_gains(0.0, 0.0);
        self.player
            .load(self.rate, Arc::clone(&self.original), self.clean.clone())
    }

    /// What really sounds: "Limpio" is the original until the clean version exists.
    pub fn source(&self) -> Listen {
        match (self.wanted, &self.clean) {
            (Listen::Limpio, None) => Listen::Original,
            (wanted, _) => wanted,
        }
    }

    /// What the user chose, which may be ahead of what sounds.
    pub fn wanted(&self) -> Listen {
        self.wanted
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The sample under the head.
    pub fn position(&self) -> usize {
        if self.playing {
            self.player.position()
        } else {
            self.head
        }
    }

    /// "Escuchar" and "Pausa": plays from the head, or pauses where it is.
    pub fn toggle(&mut self) -> Result<(), String> {
        if self.playing {
            self.head = self.player.position();
            self.player.pause();
            self.playing = false;
            Ok(())
        } else {
            self.player.play(self.head, self.source())?;
            self.playing = true;
            Ok(())
        }
    }

    /// Chooses what to listen to; if it is playing, it goes on from the same sample.
    pub fn listen(&mut self, wanted: Listen) {
        self.wanted = wanted;
        if self.playing {
            self.player.switch(self.source());
        }
    }

    /// The clean version arrived (or changed): it takes over at the same sample.
    /// `gains` are what the player adds to the original and to the clean version so that both
    /// sound equally loud.
    pub fn set_clean(&mut self, clean: Arc<[f32]>, gains: (f32, f32)) -> Result<(), String> {
        let at = self.position();
        let was_playing = self.playing;
        self.clean = Some(clean);
        self.player.set_gains(gains.0, gains.1);
        self.player
            .load(self.rate, Arc::clone(&self.original), self.clean.clone())?;
        self.head = at;
        self.playing = false;
        if was_playing {
            self.player.play(at, self.source())?;
            self.playing = true;
        }
        Ok(())
    }

    /// Moves the head; if it is playing, it keeps playing from there.
    pub fn seek(&mut self, sample: usize) -> Result<(), String> {
        let sample = sample.min(self.original.len());
        self.head = sample;
        if self.playing {
            self.player.play(sample, self.source())?;
        }
        Ok(())
    }

    /// Notices that the sound reached the end: it stops and the head goes back to the start.
    /// Returns `true` when that just happened.
    pub fn poll(&mut self) -> bool {
        if self.playing && !self.player.is_playing() {
            self.playing = false;
            self.head = 0;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakePlayer, PlayerCall};

    fn service(with_clean: bool) -> (PlaybackService, FakePlayer) {
        let fake = FakePlayer::default();
        let mut service = PlaybackService::new(Box::new(fake.clone()));
        let clean = with_clean.then(|| Arc::from(vec![0.0; 1000]));
        service
            .load(48_000, Arc::from(vec![0.0; 1000]), clean)
            .unwrap();
        (service, fake)
    }

    #[test]
    fn switching_while_playing_changes_the_source_and_keeps_the_position() {
        let (mut service, fake) = service(true);
        service.toggle().unwrap();
        fake.set_position(400);
        service.listen(Listen::Original);
        assert_eq!(service.position(), 400);
        assert_eq!(
            fake.calls().last(),
            Some(&PlayerCall::Switch(Listen::Original))
        );
        service.listen(Listen::Limpio);
        assert_eq!((service.position(), fake.source()), (400, Listen::Limpio));
        assert!(!fake
            .calls()
            .iter()
            .any(|c| matches!(c, PlayerCall::Play { from, .. } if *from == 400)));
    }

    #[test]
    fn reaching_the_end_pauses_and_returns_the_head_to_the_start() {
        let (mut service, fake) = service(true);
        service.toggle().unwrap();
        fake.set_position(999);
        assert!(!service.poll());
        fake.finish_playing();
        assert!(service.poll());
        assert_eq!((service.is_playing(), service.position()), (false, 0));
        assert!(!service.poll());
    }

    #[test]
    fn seeking_while_playing_keeps_playing_from_there() {
        let (mut service, fake) = service(true);
        service.toggle().unwrap();
        service.seek(250).unwrap();
        assert!(service.is_playing());
        assert_eq!(
            fake.calls().last(),
            Some(&PlayerCall::Play {
                from: 250,
                source: Listen::Limpio
            })
        );
        service.seek(5000).unwrap();
        assert_eq!(
            fake.calls().last(),
            Some(&PlayerCall::Play {
                from: 1000,
                source: Listen::Limpio
            })
        );
    }

    #[test]
    fn pausing_remembers_where_the_head_was_and_playing_resumes_there() {
        let (mut service, fake) = service(true);
        service.toggle().unwrap();
        fake.set_position(300);
        service.toggle().unwrap();
        assert_eq!((service.is_playing(), service.position()), (false, 300));
        service.toggle().unwrap();
        assert_eq!(
            fake.calls().last(),
            Some(&PlayerCall::Play {
                from: 300,
                source: Listen::Limpio
            })
        );
    }

    #[test]
    fn without_a_clean_version_the_original_sounds_until_it_arrives() {
        let (mut service, fake) = service(false);
        assert_eq!(
            (service.wanted(), service.source()),
            (Listen::Limpio, Listen::Original)
        );
        service.toggle().unwrap();
        fake.set_position(500);
        service
            .set_clean(Arc::from(vec![0.0; 1000]), (0.0, 0.0))
            .unwrap();
        assert!(service.is_playing());
        assert_eq!(service.source(), Listen::Limpio);
        assert_eq!(
            fake.calls().last(),
            Some(&PlayerCall::Play {
                from: 500,
                source: Listen::Limpio
            })
        );
    }

    #[test]
    fn the_clean_version_brings_the_gains_that_equal_the_loudness_and_a_new_take_resets_them() {
        let (mut service, fake) = service(false);
        service
            .set_clean(Arc::from(vec![0.0; 1000]), (25.0, -3.0))
            .unwrap();
        assert!(fake.calls().contains(&PlayerCall::SetGains {
            original_db: 25.0,
            clean_db: -3.0
        }));
        service
            .load(48_000, Arc::from(vec![0.0; 100]), None)
            .unwrap();
        assert_eq!(
            fake.calls().iter().rev().find_map(|call| match call {
                PlayerCall::SetGains {
                    original_db,
                    clean_db,
                } => Some((*original_db, *clean_db)),
                _ => None,
            }),
            Some((0.0, 0.0))
        );
    }

    #[test]
    fn the_clean_version_arriving_while_paused_keeps_the_head() {
        let (mut service, _) = service(false);
        service.seek(123).unwrap();
        service
            .set_clean(Arc::from(vec![0.0; 1000]), (0.0, 0.0))
            .unwrap();
        assert_eq!((service.is_playing(), service.position()), (false, 123));
    }

    #[test]
    fn a_player_that_cannot_play_is_an_error_and_nothing_sounds() {
        let (mut service, fake) = service(true);
        fake.fail_next("sin salida de audio");
        assert!(service.toggle().is_err());
        assert!(!service.is_playing());
    }
}
