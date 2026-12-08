//! The core wired to fakes, with a handle on each fake and on the clock.

use dictifex_domain::action::Action;
use dictifex_domain::local_date::LocalDateTime;
use dictifex_domain::ports::{CaptureEvent, MicInfo};
use std::time::{Duration, Instant};

use super::{
    FakeCapture, FakeClock, FakeExporter, FakeLocalTime, FakeMicLevel, FakeMicrophones, FakePlayer,
    FakeSaveDialog, FakeStore, FakeTakeFiles,
};
use crate::core::{Core, Ports};

pub const NOW: LocalDateTime = LocalDateTime {
    year: 2026,
    month: 12,
    day: 5,
    hour: 10,
    minute: 24,
};

pub struct Rig {
    pub core: Core,
    pub clock: FakeClock,
    pub capture: FakeCapture,
    pub files: FakeTakeFiles,
    pub store: FakeStore,
    pub player: FakePlayer,
    pub dialog: FakeSaveDialog,
    pub exporter: FakeExporter,
    pub mics: FakeMicrophones,
    pub level: FakeMicLevel,
}

impl Rig {
    /// A rig with one microphone and an empty project.
    pub fn new() -> Self {
        Self::with(FakeStore::default(), FakeTakeFiles::default())
    }

    /// A rig that starts from a project and the files it points to.
    pub fn with(store: FakeStore, files: FakeTakeFiles) -> Self {
        let clock = FakeClock::frozen();
        let capture = FakeCapture::default();
        let player = FakePlayer::default();
        let dialog = FakeSaveDialog::default();
        let exporter = FakeExporter::default();
        let mics = FakeMicrophones::with(vec![MicInfo {
            id: "rode".into(),
            name: "Desktop Microphone (RØDE NT-USB Mini)".into(),
            is_default: true,
        }]);
        let level = FakeMicLevel::at(0.5);
        let core = Core::new(Ports {
            clock: Box::new(clock.clone()),
            time: Box::new(FakeLocalTime::at(NOW)),
            microphones: Box::new(mics.clone()),
            mic_level: Box::new(level.clone()),
            capture: Box::new(capture.clone()),
            files: Box::new(files.clone()),
            exporter: Box::new(exporter.clone()),
            player: Box::new(player.clone()),
            store: Box::new(store.clone()),
            dialog: Box::new(dialog.clone()),
            system_lang: dictifex_domain::i18n::Lang::Es,
        })
        .expect("the core starts with fakes");
        Self {
            core,
            clock,
            capture,
            files,
            store,
            player,
            dialog,
            exporter,
            mics,
            level,
        }
    }

    pub fn act(&mut self, action: Action) {
        self.core.apply(action);
        self.settle();
    }

    /// Waits for the take that is being read, unless the test holds the reads on purpose.
    fn settle(&mut self) {
        let started = Instant::now();
        while self.core.is_loading() && !self.files.reads_held() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the take was never read"
            );
            std::thread::sleep(Duration::from_millis(1));
            self.core.apply(Action::Tick);
        }
    }

    /// Lets `ms` pass and runs a tick.
    pub fn advance(&mut self, ms: u64) {
        self.clock.advance(ms);
        self.core.apply(Action::Tick);
        self.settle();
    }

    /// The microphone delivers `audio` in packets of 100 ms, one tick per packet.
    pub fn speak(&mut self, audio: &[f32]) {
        for packet in audio.chunks(4800) {
            self.capture.push(CaptureEvent::Samples(packet.to_vec()));
            self.advance(100);
        }
    }

    /// Ticks until the take that is being read has arrived.
    pub fn wait_for_load(&mut self) {
        let started = Instant::now();
        while self.core.is_loading() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the take was never read"
            );
            std::thread::sleep(Duration::from_millis(1));
            self.core.apply(Action::Tick);
        }
    }

    /// Ticks (with real waiting for the thread of the chain) until the clean version is ready.
    pub fn wait_for_clean(&mut self) {
        let started = Instant::now();
        while self
            .core
            .model()
            .open
            .as_ref()
            .is_some_and(|o| o.clean_peaks.is_none())
        {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "the clean version never arrived"
            );
            std::thread::sleep(Duration::from_millis(5));
            self.advance(1);
        }
    }
}
