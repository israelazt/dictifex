//! A port that several services use at once: each service gets a clone that locks the same
//! adapter. Only the ports the services share need it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use dictifex_domain::audio::Audio;
use dictifex_domain::local_date::LocalDateTime;
use dictifex_domain::ports::{LocalTime, ProjectStore, TakeFiles, TakeWriter};
use dictifex_domain::project::Project;
use dictifex_domain::settings::Settings;

fn locked<T: ?Sized>(shared: &Mutex<Box<T>>) -> MutexGuard<'_, Box<T>> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Clone)]
pub struct SharedFiles(Arc<Mutex<Box<dyn TakeFiles>>>);

impl SharedFiles {
    pub fn new(files: Box<dyn TakeFiles>) -> Self {
        Self(Arc::new(Mutex::new(files)))
    }
}

impl TakeFiles for SharedFiles {
    fn begin(&mut self, path: &Path) -> Result<Box<dyn TakeWriter>, String> {
        locked(&self.0).begin(path)
    }

    fn read(&self, path: &Path) -> Result<Audio, String> {
        locked(&self.0).read(path)
    }

    fn orphans(&self, dir: &Path) -> Result<Vec<PathBuf>, String> {
        locked(&self.0).orphans(dir)
    }

    fn recover(&mut self, part: &Path) -> Result<PathBuf, String> {
        locked(&self.0).recover(part)
    }

    fn to_trash(&mut self, path: &Path, trash_dir: &Path) -> Result<PathBuf, String> {
        locked(&self.0).to_trash(path, trash_dir)
    }
}

#[derive(Clone)]
pub struct SharedStore(Arc<Mutex<Box<dyn ProjectStore>>>);

impl SharedStore {
    pub fn new(store: Box<dyn ProjectStore>) -> Self {
        Self(Arc::new(Mutex::new(store)))
    }
}

impl ProjectStore for SharedStore {
    fn load_settings(&self) -> Result<Settings, String> {
        locked(&self.0).load_settings()
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<(), String> {
        locked(&self.0).save_settings(settings)
    }

    fn load_project(&self) -> Result<Project, String> {
        locked(&self.0).load_project()
    }

    fn save_project(&mut self, project: &Project) -> Result<(), String> {
        locked(&self.0).save_project(project)
    }

    fn takes_dir(&self) -> PathBuf {
        locked(&self.0).takes_dir()
    }

    fn trash_dir(&self) -> PathBuf {
        locked(&self.0).trash_dir()
    }
}

#[derive(Clone)]
pub struct SharedTime(Arc<Mutex<Box<dyn LocalTime>>>);

impl SharedTime {
    pub fn new(time: Box<dyn LocalTime>) -> Self {
        Self(Arc::new(Mutex::new(time)))
    }
}

impl LocalTime for SharedTime {
    fn now(&self) -> LocalDateTime {
        locked(&self.0).now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeStore, FakeTakeFiles};

    #[test]
    fn two_clones_see_the_same_adapter() {
        let mut first = SharedStore::new(Box::new(FakeStore::default()));
        let second = first.clone();
        let project = Project {
            next_number: 5,
            ..Project::default()
        };
        first.save_project(&project).unwrap();
        assert_eq!(second.load_project().unwrap().next_number, 5);
    }

    #[test]
    fn shared_files_forward_the_calls() {
        let fake = FakeTakeFiles::default();
        let mut files = SharedFiles::new(Box::new(fake.clone()));
        files.begin(Path::new("a.wav")).unwrap().abort().unwrap();
        assert_eq!(fake.calls(), vec!["begin a.wav", "abort a.wav"]);
    }
}
