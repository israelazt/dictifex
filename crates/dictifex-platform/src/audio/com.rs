//! Small pieces of Windows the audio threads need: COM per thread, the "Pro Audio"
//! scheduling class and an event to wait on.

use dictifex_domain::log_warn;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, SetEvent,
    WaitForMultipleObjects,
};

/// COM for the thread that holds this, until it is dropped. Drop it after every
/// COM object of the thread.
pub struct ComThread(bool);

impl ComThread {
    pub fn enter() -> Self {
        // SAFETY: balanced by the Drop below when it succeeds.
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(result.is_ok())
    }
}

impl Drop for ComThread {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: this thread's successful CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }
}

/// The thread is scheduled as one that handles pro audio while this lives.
pub struct ProAudioThread(Option<HANDLE>);

impl ProAudioThread {
    pub fn enter() -> Self {
        let mut index = 0;
        // SAFETY: a static task name and a place for the index.
        let handle = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut index) };
        if let Err(error) = &handle {
            log_warn!("the capture thread keeps its normal priority: {error}");
        }
        Self(handle.ok())
    }
}

impl Drop for ProAudioThread {
    fn drop(&mut self) {
        if let Some(handle) = self.0 {
            // SAFETY: the handle this thread got above.
            let _ = unsafe { AvRevertMmThreadCharacteristics(handle) };
        }
    }
}

/// An auto reset event: how one thread wakes another that waits on several things.
pub struct Event(HANDLE);

// SAFETY: an event handle may be set and waited on from any thread.
unsafe impl Send for Event {}
// SAFETY: see above.
unsafe impl Sync for Event {}

impl Event {
    pub fn new() -> Result<Self, String> {
        // SAFETY: no attributes and no name.
        unsafe { CreateEventW(None, false, false, None) }
            .map(Self)
            .map_err(|e| format!("CreateEventW: {e}"))
    }

    pub fn set(&self) {
        // SAFETY: our own live handle; it can only fail for a bad handle.
        let _ = unsafe { SetEvent(self.0) };
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: ours, closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// What a wait on several events ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Woke {
    /// The event at this position was signalled.
    Event(usize),
    Timeout,
    /// The wait itself failed.
    Failed,
}

/// Waits until one of `handles` is signalled or `timeout_ms` passes.
pub fn wait_any(handles: &[HANDLE], timeout_ms: u32) -> Woke {
    // SAFETY: the callers pass live handles that outlive the wait.
    let woke = unsafe { WaitForMultipleObjects(handles, false, timeout_ms) };
    if woke == WAIT_TIMEOUT {
        return Woke::Timeout;
    }
    match woke.0.checked_sub(WAIT_OBJECT_0.0) {
        Some(index) if (index as usize) < handles.len() => Woke::Event(index as usize),
        _ => Woke::Failed,
    }
}
