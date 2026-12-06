//! A save dialog that answers what the test says and remembers what it was asked.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dictifex_domain::ports::SaveDialog;

#[derive(Default)]
struct State {
    answer: Option<PathBuf>,
    asked: Vec<(String, Option<PathBuf>)>,
}

#[derive(Clone, Default)]
pub struct FakeSaveDialog(Arc<Mutex<State>>);

impl FakeSaveDialog {
    /// What the user will pick; `None` is cancelling.
    pub fn answer(&self, path: Option<PathBuf>) {
        self.0.lock().unwrap().answer = path;
    }

    /// Every `(suggested name, start folder)` it was asked.
    pub fn asked(&self) -> Vec<(String, Option<PathBuf>)> {
        self.0.lock().unwrap().asked.clone()
    }
}

impl SaveDialog for FakeSaveDialog {
    fn ask(&mut self, suggested_name: &str, start_dir: Option<&Path>) -> Option<PathBuf> {
        let mut state = self.0.lock().unwrap();
        state
            .asked
            .push((suggested_name.to_string(), start_dir.map(Path::to_path_buf)));
        state.answer.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_answers_what_was_set_and_remembers_the_questions() {
        let mut fake = FakeSaveDialog::default();
        assert_eq!(fake.ask("Toma 1.wav", None), None);
        fake.answer(Some(PathBuf::from("C:/a/Toma 1.wav")));
        assert_eq!(
            fake.ask("Toma 1.wav", Some(Path::new("C:/a"))),
            Some(PathBuf::from("C:/a/Toma 1.wav"))
        );
        assert_eq!(fake.asked().len(), 2);
        assert_eq!(fake.asked()[1].1, Some(PathBuf::from("C:/a")));
    }
}
