//! Opens, renames and deletes takes, and recovers the recordings that did not end (P2–P5, D5).
//! Deleting moves the file to the trash folder: nothing is erased in the first version.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use dictifex_domain::audio::Audio;
use dictifex_domain::events::AppEvent;
use dictifex_domain::log_info;
use dictifex_domain::peaks::Peaks;
use dictifex_domain::ports::{LocalTime, ProjectStore, TakeFiles};
use dictifex_domain::project::{take_file, Project};
use dictifex_domain::take_name::NameError;

use crate::shared::SharedFiles;

/// A take read from disk.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenTake {
    pub id: u32,
    pub audio: Audio,
    pub peaks: Peaks,
}

/// Why a take could not be renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakesError {
    /// The name breaks a rule; the field stays open and says why.
    Name(NameError),
    /// The project could not be saved, or the take does not exist.
    System(String),
}

/// A take being read on a thread of its own: reading and building the peaks of ten minutes takes
/// half a second, which the window must not wait for (decision 4.4).
pub struct OpenJob {
    pub id: u32,
    result: Receiver<Result<OpenTake, String>>,
}

impl OpenJob {
    /// The take, once it is read; `None` while it is not. An error comes once.
    pub fn poll(&self) -> Option<Result<OpenTake, String>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("la lectura de la toma se detuvo".into())),
        }
    }
}

pub struct TakesService {
    files: SharedFiles,
    store: Box<dyn ProjectStore>,
    time: Box<dyn LocalTime>,
}

/// The number in a file name like `toma-0007.wav.part`.
fn number_of(file_name: &str) -> Option<u32> {
    file_name.strip_prefix("toma-")?.get(..4)?.parse().ok()
}

impl TakesService {
    pub fn new(
        files: Box<dyn TakeFiles>,
        store: Box<dyn ProjectStore>,
        time: Box<dyn LocalTime>,
    ) -> Self {
        Self {
            files: SharedFiles::new(files),
            store,
            time,
        }
    }

    /// Starts reading take `id` on another thread.
    pub fn open_in_background(&self, project: &Project, id: u32) -> Result<OpenJob, String> {
        let take = project.take(id).ok_or("la toma no existe")?;
        let path = self.store.takes_dir().join(&take.file);
        let files = self.files.clone();
        let (sender, result) = channel();
        std::thread::Builder::new()
            .name("dictifex-open".to_string())
            .spawn(move || {
                let open = files.read(&path).map(|audio| {
                    let peaks = Peaks::build(&audio.samples);
                    OpenTake { id, audio, peaks }
                });
                // Nobody listens when another take was opened meanwhile.
                let _ = sender.send(open);
            })
            .map_err(|e| format!("no se pudo crear el hilo de lectura: {e}"))?;
        Ok(OpenJob { id, result })
    }

    /// Loads the project and recovers every `.part` that a crash or a power cut left behind.
    /// Returns the project and how many takes were recovered.
    pub fn load(&mut self) -> Result<(Project, usize), String> {
        let mut project = self.store.load_project()?;
        let mut recovered = 0;
        for part in self.files.orphans(&self.store.takes_dir())? {
            let name = part
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let Some(number) = number_of(name) else {
                continue;
            };
            let path = self.files.recover(&part)?;
            let samples = self.files.read(&path)?.len() as u64;
            project.next_number = project.next_number.max(number);
            project.new_take(self.time.now(), samples);
            log_info!("toma recuperada: {}", take_file(number));
            recovered += 1;
        }
        if recovered > 0 {
            self.store.save_project(&project)?;
        }
        Ok((project, recovered))
    }

    /// Reads the WAV of take `id` and builds its peaks.
    pub fn open(&self, project: &Project, id: u32) -> Result<OpenTake, String> {
        let take = project.take(id).ok_or("la toma no existe")?;
        let audio = self.files.read(&self.store.takes_dir().join(&take.file))?;
        let peaks = Peaks::build(&audio.samples);
        Ok(OpenTake { id, audio, peaks })
    }

    /// Changes the name of a take. No file is touched: the file does not depend on the name.
    pub fn rename(
        &mut self,
        project: &mut Project,
        id: u32,
        name: &str,
    ) -> Result<String, TakesError> {
        let kept = project.rename(id, name).map_err(TakesError::Name)?;
        self.store
            .save_project(project)
            .map_err(TakesError::System)?;
        Ok(kept)
    }

    /// Moves take `id` to the trash folder and out of the project.
    pub fn delete(&mut self, project: &mut Project, id: u32) -> Result<Vec<AppEvent>, String> {
        let take = project.take(id).ok_or("la toma no existe")?.clone();
        let path = self.store.takes_dir().join(&take.file);
        self.files.to_trash(&path, &self.store.trash_dir())?;
        project.remove(id);
        self.store.save_project(project)?;
        Ok(vec![AppEvent::TakeDeleted(take.name)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeLocalTime, FakeStore, FakeTakeFiles};
    use dictifex_domain::local_date::LocalDateTime;

    const NOW: LocalDateTime = LocalDateTime {
        year: 2026,
        month: 12,
        day: 5,
        hour: 10,
        minute: 24,
    };

    fn service(project: Project, files: &FakeTakeFiles) -> (TakesService, FakeStore) {
        let store = FakeStore::with_project(project);
        let service = TakesService::new(
            Box::new(files.clone()),
            Box::new(store.clone()),
            Box::new(FakeLocalTime::at(NOW)),
        );
        (service, store)
    }

    fn project_with_two_takes(files: &FakeTakeFiles) -> Project {
        let mut project = Project::default();
        for _ in 0..2 {
            let take = project.new_take(NOW, 3);
            files.add_file(
                &format!("Proyecto/Tomas/{}", take.file),
                vec![0.1, 0.9, -0.5],
            );
        }
        project
    }

    #[test]
    fn an_orphan_part_is_recovered_and_listed() {
        let files = FakeTakeFiles::default();
        files.add_orphan("Proyecto/Tomas/toma-0001.wav.part", vec![0.5; 100]);
        let (mut service, store) = service(Project::default(), &files);
        let (project, recovered) = service.load().unwrap();
        assert_eq!(recovered, 1);
        assert_eq!(project.takes.len(), 1);
        assert_eq!(
            (project.takes[0].number, project.takes[0].duration_samples),
            (1, 100)
        );
        assert_eq!(project.next_number, 2);
        assert!(files.file("Proyecto/Tomas/toma-0001.wav").is_some() && files.parts().is_empty());
        assert_eq!(store.project().takes.len(), 1);
    }

    #[test]
    fn loading_without_orphans_changes_nothing_and_saves_nothing() {
        let files = FakeTakeFiles::default();
        let (mut service, store) = service(project_with_two_takes(&files), &files);
        let (project, recovered) = service.load().unwrap();
        assert_eq!((project.takes.len(), recovered, store.saves().1), (2, 0, 0));
    }

    #[test]
    fn opening_a_take_reads_its_wav_and_builds_its_peaks() {
        let files = FakeTakeFiles::default();
        let project = project_with_two_takes(&files);
        let (service, _) = service(project.clone(), &files);
        let open = service.open(&project, 2).unwrap();
        assert_eq!((open.id, open.audio.len(), open.peaks.len()), (2, 3, 3));
        assert_eq!(
            files.calls().last().unwrap(),
            "read Proyecto/Tomas/toma-0002.wav"
        );
        assert!(service.open(&project, 9).is_err());
    }

    #[test]
    fn renaming_saves_the_project_and_touches_no_file() {
        let files = FakeTakeFiles::default();
        let mut project = project_with_two_takes(&files);
        let (mut service, store) = service(project.clone(), &files);
        assert_eq!(service.rename(&mut project, 1, " Intro ").unwrap(), "Intro");
        assert_eq!(store.project().takes[0].name, "Intro");
        assert!(files.calls().is_empty());
        assert_eq!(
            service.rename(&mut project, 2, "intro"),
            Err(TakesError::Name(NameError::Taken))
        );
    }

    #[test]
    fn deleting_moves_the_file_to_the_trash_and_never_erases_it() {
        let files = FakeTakeFiles::default();
        let mut project = project_with_two_takes(&files);
        let (mut service, store) = service(project.clone(), &files);
        let events = service.delete(&mut project, 2).unwrap();
        assert_eq!(events, vec![AppEvent::TakeDeleted("Toma 2".into())]);
        assert_eq!(
            files.calls(),
            vec!["trash Proyecto/Tomas/toma-0002.wav -> Proyecto/Papelera/toma-0002.wav"]
        );
        assert!(files.file("Proyecto/Papelera/toma-0002.wav").is_some());
        assert_eq!(store.project().takes.len(), 1);
        assert_eq!(project.next_number, 3);
    }

    #[test]
    fn a_take_that_cannot_be_moved_stays_in_the_project() {
        let files = FakeTakeFiles::default();
        let mut project = project_with_two_takes(&files);
        let (mut service, _) = service(project.clone(), &files);
        files.to_trash_failing();
        assert!(service.delete(&mut project, 1).is_err());
        assert_eq!(project.takes.len(), 2);
    }
}
