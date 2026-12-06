//! Fakes of the ports, for the tests of this crate. A fake records what it
//! was asked and answers what the test scripts.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use dictifex_domain::ports::Clock;

mod capture;
mod exporter;
mod local_time;
mod mic_level;
mod microphones;
mod player;
mod rig;
mod save_dialog;
pub mod signals;
mod store;
mod take_files;

#[allow(unused_imports, reason = "the services of block 3 use them")]
pub use {
    capture::FakeCapture,
    exporter::FakeExporter,
    local_time::FakeLocalTime,
    mic_level::FakeMicLevel,
    microphones::FakeMicrophones,
    player::{FakePlayer, PlayerCall},
    rig::{Rig, NOW},
    save_dialog::FakeSaveDialog,
    store::FakeStore,
    take_files::FakeTakeFiles,
};

/// A clock that moves `step_ms` every time it is read, and jumps when waited on. Its clones
/// share the same time, so a test can move the clock it handed to the core.
#[derive(Clone)]
pub struct FakeClock {
    step_ms: u64,
    now_ms: Rc<Cell<u64>>,
}

impl FakeClock {
    pub fn ticking(step_ms: u64) -> Self {
        Self {
            step_ms,
            now_ms: Rc::new(Cell::new(0)),
        }
    }

    /// A clock that only moves when the test says so.
    pub fn frozen() -> Self {
        Self::ticking(0)
    }

    /// Moves the time forward.
    pub fn advance(&self, ms: u64) {
        self.now_ms.set(self.now_ms.get() + ms);
    }
}

impl Clock for FakeClock {
    fn monotonic(&self) -> Duration {
        let now = self.now_ms.get();
        self.now_ms.set(now + self.step_ms);
        Duration::from_millis(now)
    }

    fn sleep(&self, time: Duration) {
        let waited = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        self.now_ms.set(self.now_ms.get().saturating_add(waited));
    }
}
