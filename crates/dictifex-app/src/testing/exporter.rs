//! An exporter that remembers what it was asked to write.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dictifex_domain::audio::Audio;
use dictifex_domain::ports::Exporter;

#[derive(Default)]
struct State {
    written: Vec<(PathBuf, usize)>,
    fail_next: Option<String>,
    existing: Vec<PathBuf>,
}

#[derive(Clone, Default)]
pub struct FakeExporter(Arc<Mutex<State>>);

impl FakeExporter {
    /// Every `(path, number of samples)` it was asked to write.
    pub fn written(&self) -> Vec<(PathBuf, usize)> {
        self.0.lock().unwrap().written.clone()
    }

    /// A file that is already there.
    pub fn there_is(&self, path: &str) {
        self.0.lock().unwrap().existing.push(PathBuf::from(path));
    }

    pub fn fail_next(&self, message: &str) {
        self.0.lock().unwrap().fail_next = Some(message.to_string());
    }
}

impl Exporter for FakeExporter {
    fn exists(&self, path: &Path) -> bool {
        self.0.lock().unwrap().existing.iter().any(|p| p == path)
    }

    fn same_file(&self, a: &Path, b: &Path) -> bool {
        a == b
    }

    fn write(&mut self, path: &Path, audio: &Audio) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        if let Some(message) = state.fail_next.take() {
            return Err(message);
        }
        state.written.push((path.to_path_buf(), audio.len()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_remembers_what_was_written_and_can_fail_once() {
        let mut fake = FakeExporter::default();
        fake.fail_next("disco lleno");
        let audio = Audio::new(48_000, vec![0.0; 5]);
        assert_eq!(
            fake.write(Path::new("a.wav"), &audio),
            Err("disco lleno".to_string())
        );
        fake.write(Path::new("a.wav"), &audio).unwrap();
        assert_eq!(fake.written(), vec![(PathBuf::from("a.wav"), 5)]);
    }
}
