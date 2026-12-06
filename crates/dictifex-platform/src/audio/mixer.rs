//! What the speakers are given, sample by sample, with no system in it: the take being played,
//! the original or the clean version, and the 10 ms crossfade when the source changes (D15).
//! The render thread only asks it to `fill` the buffer of the device.

#![cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "only the Windows player uses it; the tests run everywhere"
    )
)]

use std::sync::Arc;

use dictifex_domain::modes::Listen;

/// A crossfade in progress.
struct Fade {
    from: Listen,
    done: usize,
    total: usize,
}

pub struct Mixer {
    rate: u32,
    original: Arc<[f32]>,
    clean: Option<Arc<[f32]>>,
    /// What was heard last (or is about to be): `Limpio` without a clean version is `Original`.
    heard: Listen,
    position: usize,
    playing: bool,
    fade: Option<Fade>,
    /// What each version is multiplied by (linear), to hear both equally loud.
    original_gain: f32,
    clean_gain: f32,
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            rate: 48_000,
            original: Arc::from(Vec::new()),
            clean: None,
            heard: Listen::Original,
            position: 0,
            playing: false,
            fade: None,
            original_gain: 1.0,
            clean_gain: 1.0,
        }
    }

    /// The gains of listening, in dB, of the original and of the clean version.
    pub fn set_gains(&mut self, original_db: f32, clean_db: f32) {
        self.original_gain = 10f32.powf(original_db / 20.0);
        self.clean_gain = 10f32.powf(clean_db / 20.0);
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// New audio. The position stays where it was (as far as the new audio reaches), and so
    /// does playing.
    pub fn load(&mut self, rate: u32, original: Arc<[f32]>, clean: Option<Arc<[f32]>>) {
        self.rate = rate;
        self.position = self.position.min(original.len());
        self.original = original;
        self.clean = clean;
        self.fade = None;
    }

    /// The source that really sounds for what was asked.
    fn effective(&self, source: Listen) -> Listen {
        match source {
            Listen::Limpio if self.clean.is_some() => Listen::Limpio,
            _ => Listen::Original,
        }
    }

    fn begin_fade(&mut self, to: Listen) {
        if self.playing && to != self.heard {
            self.fade = Some(Fade {
                from: self.heard,
                done: 0,
                total: (self.rate as usize / 100).max(1),
            });
        }
        self.heard = to;
    }

    pub fn play(&mut self, from_sample: usize, source: Listen) {
        let to = self.effective(source);
        self.begin_fade(to);
        self.position = from_sample.min(self.original.len());
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.playing = false;
        self.fade = None;
    }

    /// The same sample, another source.
    pub fn switch(&mut self, source: Listen) {
        let to = self.effective(source);
        self.begin_fade(to);
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    fn sample(&self, source: Listen, index: usize) -> f32 {
        let (from, gain) = match source {
            Listen::Limpio => (
                self.clean.as_deref().unwrap_or(&self.original),
                self.clean_gain,
            ),
            Listen::Original => (&self.original[..], self.original_gain),
        };
        from.get(index).copied().unwrap_or(0.0) * gain
    }

    /// Writes mono samples to `out`: the take while it plays, silence otherwise. Reaching the
    /// end stops the playing.
    pub fn fill(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            if !self.playing || self.position >= self.original.len() {
                self.playing = false;
                *slot = 0.0;
                continue;
            }
            let now = self.sample(self.heard, self.position);
            let fading = self.fade.as_mut().map(|fade| {
                let state = (fade.from, fade.done as f32 / fade.total as f32);
                fade.done += 1;
                state
            });
            *slot = match fading {
                Some((from, t)) => self.sample(from, self.position) * (1.0 - t) + now * t,
                None => now,
            };
            if self.fade.as_ref().is_some_and(|f| f.done >= f.total) {
                self.fade = None;
            }
            self.position += 1;
        }
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(value: f32, len: usize) -> Arc<[f32]> {
        Arc::from(vec![value; len])
    }

    fn mixer(clean: bool) -> Mixer {
        let mut mixer = Mixer::new();
        mixer.load(48_000, arc(0.25, 4800), clean.then(|| arc(0.75, 4800)));
        mixer
    }

    #[test]
    fn paused_it_is_silence_and_the_position_does_not_move() {
        let mut m = mixer(true);
        let mut out = [1.0; 64];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0.0));
        assert_eq!(m.position(), 0);
    }

    #[test]
    fn playing_gives_the_chosen_source_from_the_chosen_sample() {
        let mut m = mixer(true);
        m.play(100, Listen::Limpio);
        let mut out = [0.0; 10];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0.75));
        assert_eq!(m.position(), 110);
        m.pause();
        m.play(100, Listen::Original);
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0.25));
    }

    #[test]
    fn without_a_clean_version_the_original_sounds_for_clean() {
        let mut m = mixer(false);
        m.play(0, Listen::Limpio);
        let mut out = [0.0; 4];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0.25));
    }

    #[test]
    fn switching_keeps_the_sample_and_fades_in_10_ms_without_a_jump() {
        let mut m = mixer(true);
        m.play(1000, Listen::Original);
        let mut before = [0.0; 100];
        m.fill(&mut before);
        let at = m.position();
        m.switch(Listen::Limpio);
        let mut out = vec![0.0; 600];
        m.fill(&mut out);
        assert_eq!(m.position(), at + 600);
        // 10 ms at 48 kHz = 480 samples, a straight line from 0.25 to 0.75.
        assert_eq!(out[0], 0.25);
        assert!(out[..480].windows(2).all(|w| w[1] > w[0]));
        let step = out[1] - out[0];
        assert!(out[..480]
            .windows(2)
            .all(|w| ((w[1] - w[0]) - step).abs() < 1e-5));
        assert!((out[479] - 0.75).abs() < 0.01);
        assert!(out[480..].iter().all(|&s| s == 0.75));
    }

    #[test]
    fn the_listening_gains_multiply_each_version_and_the_switch_stays_smooth() {
        let mut m = mixer(true);
        m.set_gains(6.0, -6.0);
        m.play(0, Listen::Original);
        let mut out = vec![0.0; 10];
        m.fill(&mut out);
        let doubled = 0.25 * 10f32.powf(6.0 / 20.0);
        assert!(out.iter().all(|&s| (s - doubled).abs() < 1e-6), "{out:?}");
        m.switch(Listen::Limpio);
        let mut out = vec![0.0; 600];
        m.fill(&mut out);
        let halved = 0.75 * 10f32.powf(-6.0 / 20.0);
        // From 0.50 down to 0.37 in a straight line: no jump.
        assert!(out[..480].windows(2).all(|w| w[1] < w[0]));
        assert!((out[0] - doubled).abs() < 1e-6 && (out[599] - halved).abs() < 1e-6);
    }

    #[test]
    fn switching_to_the_same_sound_or_while_paused_does_not_fade() {
        let mut m = mixer(true);
        m.switch(Listen::Limpio);
        m.play(0, Listen::Limpio);
        m.switch(Listen::Limpio);
        let mut out = [0.0; 8];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0.75));
    }

    #[test]
    fn reaching_the_end_stops_and_pads_with_silence() {
        let mut m = mixer(true);
        m.play(4795, Listen::Original);
        let mut out = [1.0; 10];
        m.fill(&mut out);
        assert_eq!(&out[..5], &[0.25; 5]);
        assert_eq!(&out[5..], &[0.0; 5]);
        assert!(!m.is_playing());
        assert_eq!(m.position(), 4800);
    }

    #[test]
    fn loading_the_clean_version_keeps_the_position_and_playing() {
        let mut m = mixer(false);
        m.play(300, Listen::Limpio);
        let mut out = [0.0; 20];
        m.fill(&mut out);
        m.load(48_000, arc(0.25, 4800), Some(arc(0.75, 4800)));
        assert!(m.is_playing());
        assert_eq!(m.position(), 320);
        m.play(320, Listen::Limpio);
        let mut after = vec![0.0; 600];
        m.fill(&mut after);
        assert_eq!(after[0], 0.25);
        assert_eq!(after[599], 0.75);
    }

    #[test]
    fn a_shorter_load_clamps_the_position() {
        let mut m = mixer(false);
        m.play(4000, Listen::Original);
        m.load(48_000, arc(0.5, 100), None);
        assert_eq!(m.position(), 100);
    }
}
