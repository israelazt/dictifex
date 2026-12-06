//! Records a take to disk while the microphone is open (D4, D5, D20, D21): the audio goes to
//! a `.part` file that is made safe every second, and `stop` turns it into a take.

use dictifex_domain::events::AppEvent;
use dictifex_domain::local_date::LocalDateTime;
use dictifex_domain::peaks::Peaks;
use dictifex_domain::ports::{LocalTime, ProjectStore, TakeFiles, TakeWriter};
use dictifex_domain::project::{take_file, Project};
use dictifex_domain::{log_error, log_warn};

use crate::capture_service::Drained;

/// The recording is made safe on disk this often.
const FLUSH_EVERY_MS: u64 = 1000;
/// The sample rate of a take.
const RATE: u64 = 48_000;
/// A take this long gets a notice.
const TWO_HOURS_SAMPLES: u64 = 2 * 3600 * RATE;

/// The take being recorded.
struct Session {
    writer: Box<dyn TakeWriter>,
    peaks: Peaks,
    samples: u64,
    recorded_at: LocalDateTime,
    last_flush_ms: u64,
    warned_two_hours: bool,
}

pub struct RecordService {
    files: Box<dyn TakeFiles>,
    store: Box<dyn ProjectStore>,
    time: Box<dyn LocalTime>,
    session: Option<Session>,
    /// Length at which the two-hours notice comes; a field so tests need not record two hours.
    warn_at_samples: u64,
}

impl RecordService {
    pub fn new(
        files: Box<dyn TakeFiles>,
        store: Box<dyn ProjectStore>,
        time: Box<dyn LocalTime>,
    ) -> Self {
        Self {
            files,
            store,
            time,
            session: None,
            warn_at_samples: TWO_HOURS_SAMPLES,
        }
    }

    pub fn is_recording(&self) -> bool {
        self.session.is_some()
    }

    /// Samples recorded so far.
    pub fn elapsed_samples(&self) -> u64 {
        self.session.as_ref().map_or(0, |s| s.samples)
    }

    /// The peaks of the take being recorded, to draw its waveform.
    pub fn peaks(&self) -> Option<&Peaks> {
        self.session.as_ref().map(|s| &s.peaks)
    }

    /// Starts the take that `project` numbers next.
    pub fn start(&mut self, project: &Project, now_ms: u64) -> Result<(), String> {
        if self.session.is_some() {
            return Err("ya se está grabando".to_string());
        }
        let path = self.store.takes_dir().join(take_file(project.next_number));
        let writer = self.files.begin(&path)?;
        self.session = Some(Session {
            writer,
            peaks: Peaks::default(),
            samples: 0,
            recorded_at: self.time.now(),
            last_flush_ms: now_ms,
            warned_two_hours: false,
        });
        Ok(())
    }

    /// Writes what the capture delivered. If the device was lost, the take is saved up to
    /// there (D20).
    pub fn feed(
        &mut self,
        drained: &Drained,
        now_ms: u64,
        project: &mut Project,
    ) -> Result<Vec<AppEvent>, String> {
        let mut events = Vec::new();
        let Some(session) = self.session.as_mut() else {
            return Ok(events);
        };
        if drained.discontinuities > 0 {
            log_warn!(
                "el audio perdió {} paquetes durante la grabación",
                drained.discontinuities
            );
        }
        if let Err(error) = Self::write(session, drained, now_ms) {
            // The disk failed: what was written is kept, and the recording ends (decision C6).
            log_error!("no se pudo escribir la grabación: {error}");
            let saved = self.finish_take(project).ok();
            events.push(AppEvent::WriteFailed { saved });
            return Ok(events);
        }
        if session.samples >= self.warn_at_samples && !session.warned_two_hours {
            session.warned_two_hours = true;
            events.push(AppEvent::TwoHours);
        }
        if drained.lost.is_some() {
            let saved = self.finish_take(project)?;
            events.push(AppEvent::MicLost { saved: Some(saved) });
        }
        Ok(events)
    }

    fn write(session: &mut Session, drained: &Drained, now_ms: u64) -> Result<(), String> {
        for chunk in &drained.chunks {
            session.writer.append(chunk)?;
            session.peaks.append(chunk);
            session.samples += chunk.len() as u64;
        }
        if now_ms.saturating_sub(session.last_flush_ms) >= FLUSH_EVERY_MS {
            session.writer.flush()?;
            session.last_flush_ms = now_ms;
        }
        Ok(())
    }

    /// Ends the recording and saves the take.
    pub fn stop(&mut self, project: &mut Project) -> Result<Vec<AppEvent>, String> {
        let number = self.finish_take(project)?;
        Ok(vec![AppEvent::TakeSaved(number)])
    }

    /// Ends the recording and throws it away: the `.part` was made by this app and was never a take.
    pub fn discard(&mut self) -> Result<Vec<AppEvent>, String> {
        let session = self.session.take().ok_or("no se está grabando")?;
        session.writer.abort()?;
        Ok(vec![AppEvent::TakeDiscarded])
    }

    fn finish_take(&mut self, project: &mut Project) -> Result<u32, String> {
        let session = self.session.take().ok_or("no se está grabando")?;
        session.writer.finish()?;
        let take = project.new_take(session.recorded_at, session.samples);
        self.store.save_project(project)?;
        Ok(take.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeLocalTime, FakeStore, FakeTakeFiles};

    struct Rig {
        service: RecordService,
        files: FakeTakeFiles,
        store: FakeStore,
        project: Project,
    }

    fn rig() -> Rig {
        let files = FakeTakeFiles::default();
        let store = FakeStore::default();
        let time = FakeLocalTime::at(LocalDateTime {
            year: 2026,
            month: 12,
            day: 5,
            hour: 10,
            minute: 24,
        });
        Rig {
            service: RecordService::new(
                Box::new(files.clone()),
                Box::new(store.clone()),
                Box::new(time),
            ),
            files,
            store,
            project: Project::default(),
        }
    }

    fn audio(chunks: usize) -> Drained {
        Drained {
            chunks: vec![vec![0.5; 480]; chunks],
            ..Drained::default()
        }
    }

    #[test]
    fn three_packets_leave_a_wav_its_peaks_and_a_numbered_take() {
        let mut rig = rig();
        rig.service.start(&rig.project, 0).unwrap();
        for step in 0..3 {
            rig.service
                .feed(&audio(1), step * 10, &mut rig.project)
                .unwrap();
        }
        assert_eq!(rig.service.elapsed_samples(), 1440);
        assert_eq!(rig.service.peaks().unwrap().len(), 1440);
        let events = rig.service.stop(&mut rig.project).unwrap();
        assert_eq!(events, vec![AppEvent::TakeSaved(1)]);
        assert_eq!(
            rig.files
                .file("Proyecto/Tomas/toma-0001.wav")
                .unwrap()
                .len(),
            1440
        );
        let take = &rig.store.project().takes[0];
        assert_eq!(
            (take.number, take.duration_samples, take.name.as_str()),
            (1, 1440, "Toma 1")
        );
        assert!(!rig.service.is_recording());
    }

    #[test]
    fn discarding_leaves_no_file_and_no_take() {
        let mut rig = rig();
        rig.service.start(&rig.project, 0).unwrap();
        rig.service.feed(&audio(2), 10, &mut rig.project).unwrap();
        assert_eq!(
            rig.service.discard().unwrap(),
            vec![AppEvent::TakeDiscarded]
        );
        assert!(rig.files.paths().is_empty() && rig.files.parts().is_empty());
        assert!(rig.project.takes.is_empty());
        assert_eq!(rig.project.next_number, 1);
    }

    #[test]
    fn a_failure_of_the_disk_saves_what_was_written_and_ends_the_recording() {
        let mut rig = rig();
        rig.files.append_failing_at(3);
        rig.service.start(&rig.project, 0).unwrap();
        rig.service.feed(&audio(2), 10, &mut rig.project).unwrap();
        let events = rig.service.feed(&audio(1), 20, &mut rig.project).unwrap();
        assert_eq!(events, vec![AppEvent::WriteFailed { saved: Some(1) }]);
        assert!(!rig.service.is_recording());
        assert_eq!(
            rig.files
                .file("Proyecto/Tomas/toma-0001.wav")
                .unwrap()
                .len(),
            960,
            "what was written before the failure is kept"
        );
        assert_eq!(rig.project.takes.len(), 1);
    }

    #[test]
    fn losing_the_microphone_saves_what_was_recorded_and_says_so() {
        let mut rig = rig();
        rig.service.start(&rig.project, 0).unwrap();
        rig.service.feed(&audio(2), 10, &mut rig.project).unwrap();
        let lost = Drained {
            lost: Some("desconectado".into()),
            ..audio(1)
        };
        let events = rig.service.feed(&lost, 20, &mut rig.project).unwrap();
        assert_eq!(events, vec![AppEvent::MicLost { saved: Some(1) }]);
        assert_eq!(
            rig.files
                .file("Proyecto/Tomas/toma-0001.wav")
                .unwrap()
                .len(),
            1440
        );
        assert_eq!(rig.project.takes.len(), 1);
        assert!(!rig.service.is_recording());
    }

    #[test]
    fn the_recording_is_made_safe_once_a_second() {
        let mut rig = rig();
        rig.service.start(&rig.project, 0).unwrap();
        for step in 0..35 {
            rig.service
                .feed(&audio(1), step * 100, &mut rig.project)
                .unwrap();
        }
        assert_eq!(rig.files.flushes(), 3);
    }

    #[test]
    fn two_hours_warn_once() {
        let mut rig = rig();
        rig.service.warn_at_samples = 960;
        rig.service.start(&rig.project, 0).unwrap();
        assert!(rig
            .service
            .feed(&audio(1), 0, &mut rig.project)
            .unwrap()
            .is_empty());
        assert_eq!(
            rig.service.feed(&audio(1), 1, &mut rig.project).unwrap(),
            vec![AppEvent::TwoHours]
        );
        assert!(rig
            .service
            .feed(&audio(1), 2, &mut rig.project)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_second_start_and_a_stop_without_start_are_errors() {
        let mut rig = rig();
        assert!(rig.service.stop(&mut rig.project).is_err());
        rig.service.start(&rig.project, 0).unwrap();
        assert!(rig.service.start(&rig.project, 0).is_err());
    }

    #[test]
    fn the_next_take_gets_the_next_number_and_file() {
        let mut rig = rig();
        for _ in 0..2 {
            rig.service.start(&rig.project, 0).unwrap();
            rig.service.feed(&audio(1), 1, &mut rig.project).unwrap();
            rig.service.stop(&mut rig.project).unwrap();
        }
        assert_eq!(rig.files.paths().len(), 2);
        assert!(rig.files.file("Proyecto/Tomas/toma-0002.wav").is_some());
        assert_eq!(rig.project.next_number, 3);
    }
}
