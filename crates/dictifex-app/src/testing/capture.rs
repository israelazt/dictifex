//! A microphone that sends what the test pushes.

use std::sync::{Arc, Mutex};

use dictifex_domain::ports::{Capture, CaptureEvent, CaptureInfo, CaptureSink};

#[derive(Default)]
struct State {
    sink: Option<CaptureSink>,
    opened: Vec<String>,
    closes: usize,
    fail_next: Option<String>,
    /// Delivered to the sink as soon as the microphone opens.
    on_open: Vec<CaptureEvent>,
}

/// Records every `open` and `close`; `push` plays the part of the capture thread.
#[derive(Clone, Default)]
pub struct FakeCapture(Arc<Mutex<State>>);

impl FakeCapture {
    /// The next `open` fails with `message`.
    pub fn fail_next(&self, message: &str) {
        self.0.lock().unwrap().fail_next = Some(message.to_string());
    }

    /// What the microphone delivers the moment it is opened (a recording in a test).
    pub fn deliver_on_open(&self, events: Vec<CaptureEvent>) {
        self.0.lock().unwrap().on_open = events;
    }

    /// Sends an event to the sink of the open capture (nothing if none is open).
    pub fn push(&self, event: CaptureEvent) {
        let mut state = self.0.lock().unwrap();
        if let Some(sink) = state.sink.as_mut() {
            sink(event);
        }
    }

    pub fn opened(&self) -> Vec<String> {
        self.0.lock().unwrap().opened.clone()
    }

    pub fn closes(&self) -> usize {
        self.0.lock().unwrap().closes
    }

    pub fn is_open(&self) -> bool {
        self.0.lock().unwrap().sink.is_some()
    }
}

impl Capture for FakeCapture {
    fn open(&mut self, mic_id: &str, sink: CaptureSink) -> Result<CaptureInfo, String> {
        let mut state = self.0.lock().unwrap();
        if let Some(message) = state.fail_next.take() {
            return Err(message);
        }
        state.opened.push(mic_id.to_string());
        let mut sink = sink;
        for event in std::mem::take(&mut state.on_open) {
            sink(event);
        }
        state.sink = Some(sink);
        Ok(CaptureInfo {
            device_rate: 48_000,
            raw: true,
        })
    }

    fn close(&mut self) {
        let mut state = self.0.lock().unwrap();
        if state.sink.take().is_some() {
            state.closes += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_forwards_pushed_events_to_the_sink_until_it_is_closed() {
        let mut fake = FakeCapture::default();
        let received = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&received);
        fake.open("mic", Box::new(move |e| log.lock().unwrap().push(e)))
            .unwrap();
        fake.push(CaptureEvent::Samples(vec![0.5]));
        fake.push(CaptureEvent::Discontinuity);
        fake.close();
        fake.push(CaptureEvent::Samples(vec![0.1]));
        assert_eq!(received.lock().unwrap().len(), 2);
        assert_eq!(
            (fake.opened(), fake.closes(), fake.is_open()),
            (vec!["mic".to_string()], 1, false)
        );
    }

    #[test]
    fn a_programmed_failure_happens_once() {
        let mut fake = FakeCapture::default();
        fake.fail_next("ocupado");
        assert_eq!(
            fake.open("mic", Box::new(|_| {})),
            Err("ocupado".to_string())
        );
        assert!(fake.open("mic", Box::new(|_| {})).is_ok());
    }
}
