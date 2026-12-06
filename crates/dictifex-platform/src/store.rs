//! The project and the settings as JSON files in the data folder (P2), each written whole
//! or not at all: to a `.tmp` first and then renamed over the old one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use dictifex_domain::log_warn;
use dictifex_domain::ports::ProjectStore;
use dictifex_domain::project::{Project, DEFAULT_NAME};
use dictifex_domain::settings::Settings;

const SETTINGS: &str = "settings.json";
const PROJECT: &str = "proyecto.json";

/// Keeps `settings.json` and the only project, "Mis tomas", under `root`.
pub struct JsonProjectStore {
    root: PathBuf,
}

impl JsonProjectStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn project_dir(&self) -> PathBuf {
        self.root.join("Proyectos").join(DEFAULT_NAME)
    }
}

/// Reads a file that may not exist yet.
fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("no se pudo leer {}: {error}", path.display())),
    }
}

fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let fail = |what: &str, error: io::Error| format!("{what} {}: {error}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| fail("no se pudo crear la carpeta de", e))?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    fs::write(&temporary, text).map_err(|e| fail("no se pudo escribir", e))?;
    fs::rename(&temporary, path).map_err(|e| fail("no se pudo guardar", e))
}

impl ProjectStore for JsonProjectStore {
    fn load_settings(&self) -> Result<Settings, String> {
        let path = self.root.join(SETTINGS);
        let Some(text) = read_optional(&path)? else {
            return Ok(Settings::default());
        };
        Ok(serde_json::from_str(&text).unwrap_or_else(|error| {
            log_warn!("the settings file is not readable ({error}): the defaults are used");
            Settings::default()
        }))
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<(), String> {
        let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
        write_whole(&self.root.join(SETTINGS), &text)
    }

    fn load_project(&self) -> Result<Project, String> {
        let path = self.project_dir().join(PROJECT);
        let Some(text) = read_optional(&path)? else {
            return Ok(Project::default());
        };
        // A broken project is an error and not an empty one: the takes must not be lost
        // by saving over it.
        serde_json::from_str(&text)
            .map_err(|e| format!("el proyecto no se puede leer ({}): {e}", path.display()))
    }

    fn save_project(&mut self, project: &Project) -> Result<(), String> {
        let text = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
        write_whole(&self.project_dir().join(PROJECT), &text)
    }

    fn takes_dir(&self) -> PathBuf {
        self.project_dir().join("Tomas")
    }

    fn trash_dir(&self) -> PathBuf {
        self.project_dir().join("Papelera")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn nothing_saved_gives_the_defaults() {
        let folder = TestFolder::new("store-empty");
        let store = JsonProjectStore::new(folder.path().join("data"));
        assert_eq!(store.load_settings().unwrap(), Settings::default());
        assert_eq!(store.load_project().unwrap(), Project::default());
    }

    #[test]
    fn settings_and_project_come_back_as_saved_and_leave_no_temporary_file() {
        let folder = TestFolder::new("store-roundtrip ñ");
        let mut store = JsonProjectStore::new(folder.path().join("data"));
        let settings = Settings {
            mic_id: Some("{0.0.1}".to_string()),
            panel_open: false,
            ..Settings::default()
        };
        let project = Project {
            next_number: 7,
            ..Project::default()
        };
        for _ in 0..2 {
            store.save_settings(&settings).unwrap();
            store.save_project(&project).unwrap();
        }
        assert_eq!(store.load_settings().unwrap(), settings);
        assert_eq!(store.load_project().unwrap(), project);
        let names = |dir: &Path| {
            let mut names: Vec<_> = fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        assert_eq!(
            names(&folder.path().join("data")),
            ["Proyectos", "settings.json"]
        );
        assert_eq!(names(&store.project_dir()), ["proyecto.json"]);
    }

    #[test]
    fn a_broken_settings_file_gives_the_defaults_and_a_broken_project_is_an_error() {
        let folder = TestFolder::new("store-broken");
        let store = JsonProjectStore::new(folder.path().to_path_buf());
        fs::write(folder.path().join(SETTINGS), "{{").unwrap();
        fs::create_dir_all(store.project_dir()).unwrap();
        fs::write(store.project_dir().join(PROJECT), "{{").unwrap();
        assert_eq!(store.load_settings().unwrap(), Settings::default());
        assert!(store.load_project().unwrap_err().contains("proyecto"));
    }

    #[test]
    fn the_folders_are_the_ones_of_p2() {
        let store = JsonProjectStore::new(PathBuf::from("root"));
        assert!(store.takes_dir().ends_with("Proyectos/Mis tomas/Tomas"));
        assert!(store.trash_dir().ends_with("Proyectos/Mis tomas/Papelera"));
    }
}
