//! The WAV of a take is written on a thread of its own (decision C7), so that the disk never
//! holds up the window. `append` and `flush` only queue; a failure of the disk is reported by
//! the next call. The port does not change: this wraps any [`TakeWriter`].

use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use dictifex_domain::ports::TakeWriter;

/// Blocks that can wait for the disk: 256 packets of 10 ms are about 2.5 s.
const QUEUE: usize = 256;
const BEHIND: &str = "el disco no da abasto";
const GONE: &str = "el hilo que escribe la toma se detuvo";

enum Order {
    Append(Vec<f32>),
    Flush,
    Finish(Sender<Result<PathBuf, String>>),
    Abort(Sender<Result<(), String>>),
}

/// The first error of the disk, kept for the next call.
type Failure = Arc<Mutex<Option<String>>>;

pub(crate) struct ThreadedWriter {
    orders: Option<SyncSender<Order>>,
    failure: Failure,
    thread: Option<JoinHandle<()>>,
}

impl ThreadedWriter {
    pub(crate) fn new(inner: Box<dyn TakeWriter>) -> Result<Self, String> {
        let (orders, queue) = sync_channel(QUEUE);
        let failure = Failure::default();
        let thread_failure = Arc::clone(&failure);
        let thread = std::thread::Builder::new()
            .name("dictifex-wav".to_string())
            .spawn(move || work(inner, &queue, &thread_failure))
            .map_err(|e| format!("no se pudo crear el hilo de escritura: {e}"))?;
        Ok(Self {
            orders: Some(orders),
            failure,
            thread: Some(thread),
        })
    }

    /// The error the disk gave since the last call, once.
    fn take_failure(&self) -> Result<(), String> {
        match self
            .failure
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn queue(&self, order: Order) -> Result<(), String> {
        self.take_failure()?;
        let orders = self.orders.as_ref().ok_or(GONE)?;
        orders.try_send(order).map_err(|error| match error {
            TrySendError::Full(_) => BEHIND.to_string(),
            TrySendError::Disconnected(_) => GONE.to_string(),
        })
    }

    /// Waits for everything queued and joins the thread.
    fn close<T>(
        mut self,
        order: impl FnOnce(Sender<T>) -> Order,
        failed: impl FnOnce(String) -> T,
    ) -> T {
        let (reply, answer) = std::sync::mpsc::channel();
        // A full queue is waited for here: closing must not lose what was recorded.
        let sent = self
            .orders
            .as_ref()
            .is_some_and(|orders| orders.send(order(reply)).is_ok());
        let result = if sent { answer.recv().ok() } else { None };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        result.unwrap_or_else(|| failed(GONE.to_string()))
    }
}

/// Keeps the first error of the disk for the next call.
fn remember(failure: &Failure, error: String) {
    let mut slot = failure.lock().unwrap_or_else(|e| e.into_inner());
    slot.get_or_insert(error);
}

impl Drop for ThreadedWriter {
    /// A writer that is dropped without ending finishes what was queued and lets go of the file
    /// before this returns, as writing in place did.
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn work(mut inner: Box<dyn TakeWriter>, queue: &Receiver<Order>, failure: &Failure) {
    let mut broken = false;
    while let Ok(order) = queue.recv() {
        // After a failure nothing more is written: what is on disk is what is kept.
        let done = match order {
            Order::Append(samples) if !broken => inner.append(&samples),
            Order::Flush if !broken => inner.flush(),
            Order::Append(_) | Order::Flush => Ok(()),
            Order::Finish(reply) => {
                let _ = reply.send(inner.finish());
                return;
            }
            Order::Abort(reply) => {
                let _ = reply.send(inner.abort());
                return;
            }
        };
        if let Err(error) = done {
            broken = true;
            remember(failure, error);
        }
    }
}

impl TakeWriter for ThreadedWriter {
    fn append(&mut self, samples: &[f32]) -> Result<(), String> {
        self.queue(Order::Append(samples.to_vec()))
    }

    fn flush(&mut self) -> Result<(), String> {
        self.queue(Order::Flush)
    }

    fn finish(self: Box<Self>) -> Result<PathBuf, String> {
        self.close(Order::Finish, Err)
    }

    fn abort(self: Box<Self>) -> Result<(), String> {
        self.close(Order::Abort, Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// A writer that records what it was given and can fail at a chosen call.
    struct Scripted {
        appended: Arc<AtomicUsize>,
        fail_at: Option<usize>,
        slow: Duration,
    }

    impl TakeWriter for Scripted {
        fn append(&mut self, samples: &[f32]) -> Result<(), String> {
            std::thread::sleep(self.slow);
            let n = self.appended.fetch_add(samples.len(), Ordering::SeqCst) + samples.len();
            match self.fail_at {
                Some(limit) if n >= limit => Err("disco lleno".to_string()),
                _ => Ok(()),
            }
        }
        fn flush(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn finish(self: Box<Self>) -> Result<PathBuf, String> {
            Ok(PathBuf::from("toma.wav"))
        }
        fn abort(self: Box<Self>) -> Result<(), String> {
            Ok(())
        }
    }

    fn scripted(fail_at: Option<usize>, slow: Duration) -> (ThreadedWriter, Arc<AtomicUsize>) {
        let appended = Arc::new(AtomicUsize::new(0));
        let inner = Scripted {
            appended: Arc::clone(&appended),
            fail_at,
            slow,
        };
        (ThreadedWriter::new(Box::new(inner)).unwrap(), appended)
    }

    #[test]
    fn everything_queued_is_written_before_finish_returns() {
        let (mut writer, appended) = scripted(None, Duration::ZERO);
        for _ in 0..100 {
            writer.append(&[0.0; 480]).unwrap();
        }
        let path = Box::new(writer).finish().unwrap();
        assert_eq!(path, PathBuf::from("toma.wav"));
        assert_eq!(appended.load(Ordering::SeqCst), 48_000);
    }

    #[test]
    fn a_failure_of_the_disk_arrives_in_a_later_call_and_stops_the_writing() {
        let (mut writer, appended) = scripted(Some(480 * 5), Duration::ZERO);
        let mut error = None;
        for _ in 0..200 {
            if let Err(e) = writer.append(&[0.0; 480]) {
                error = Some(e);
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(error.as_deref(), Some("disco lleno"));
        let written = appended.load(Ordering::SeqCst);
        assert!(
            Box::new(writer).finish().is_ok(),
            "what was written is still closed"
        );
        assert_eq!(appended.load(Ordering::SeqCst), written, "nothing after it");
    }

    #[test]
    fn a_disk_that_cannot_keep_up_says_so_instead_of_growing_the_queue() {
        let (mut writer, _) = scripted(None, Duration::from_millis(3));
        let started = Instant::now();
        let mut said = None;
        for _ in 0..QUEUE * 2 {
            if let Err(e) = writer.append(&[0.0; 480]) {
                said = Some(e);
                break;
            }
        }
        assert_eq!(said.as_deref(), Some(BEHIND));
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "append never waits"
        );
    }

    #[test]
    fn abort_goes_through_the_thread_too() {
        let (mut writer, _) = scripted(None, Duration::ZERO);
        writer.append(&[0.0; 10]).unwrap();
        assert!(Box::new(writer).abort().is_ok());
    }
}
