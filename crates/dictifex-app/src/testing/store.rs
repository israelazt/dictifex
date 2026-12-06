//! A project store in memory that counts what was saved.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use dictifex_domain::ports::ProjectStore;
use dictifex_domain::project::Project;
use dictifex_domain::settings::Settings;

#[derive(Default)]
struct State {
    settings: Settings,
    project: Project,
    settings_saves: usize,
    project_saves: usize,
}

#[derive(Clone, Default)]
pub struct FakeStore(Arc<Mutex<State>>);

impl FakeStore {
    pub fn with_project(project: Project) -> Self {
        let store = Self::default();
        store.0.lock().unwrap().project = project;
        store
    }

    pub fn project(&self) -> Project {
        self.0.lock().unwrap().project.clone()
    }

    pub fn settings(&self) -> Settings {
        self.0.lock().unwrap().settings.clone()
    }

    /// How many times `(settings, project)` were saved.
    pub fn saves(&self) -> (usize, usize) {
        let state = self.0.lock().unwrap();
        (state.settings_saves, state.project_saves)
    }
}

impl ProjectStore for FakeStore {
    fn load_settings(&self) -> Result<Settings, String> {
        Ok(self.settings())
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        state.settings = settings.clone();
        state.settings_saves += 1;
        Ok(())
    }

    fn load_project(&self) -> Result<Project, String> {
        Ok(self.project())
    }

    fn save_project(&mut self, project: &Project) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        state.project = project.clone();
        state.project_saves += 1;
        Ok(())
    }

    fn takes_dir(&self) -> PathBuf {
        PathBuf::from("Proyecto/Tomas")
    }

    fn trash_dir(&self) -> PathBuf {
        PathBuf::from("Proyecto/Papelera")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_loaded_and_counted() {
        let mut store = FakeStore::default();
        let project = Project {
            next_number: 7,
            ..Project::default()
        };
        store.save_project(&project).unwrap();
        store
            .save_settings(&Settings {
                panel_open: false,
                ..Settings::default()
            })
            .unwrap();
        assert_eq!(store.load_project().unwrap().next_number, 7);
        assert!(!store.load_settings().unwrap().panel_open);
        assert_eq!(store.saves(), (1, 1));
        assert_eq!(store.takes_dir(), PathBuf::from("Proyecto/Tomas"));
    }
}
