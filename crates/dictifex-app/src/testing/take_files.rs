//! WAV files in memory. It records every call, so a test can prove that a file was
//! moved to the trash and never deleted, or that the original was never written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use dictifex_domain::audio::Audio;
use dictifex_domain::ports::{TakeFiles, TakeWriter};

pub const RATE: u32 = 48_000;

#[derive(Default)]
struct State {
    /// Finished files, by path.
    files: BTreeMap<PathBuf, Vec<f32>>,
    /// `.part` files in progress or left over, by path of the `.part`.
    parts: BTreeMap<PathBuf, Vec<f32>>,
    calls: Vec<String>,
    flushes: usize,
    trash_fails: bool,
    /// How many `append` calls the writers got, and the one that fails (counting from 1).
    appends: usize,
    append_fails_at: Option<usize>,
}

/// While it is `true`, reading a file waits (a disk that is slow).
type Gate = Arc<(Mutex<bool>, Condvar)>;

#[derive(Clone, Default)]
pub struct FakeTakeFiles(Arc<Mutex<State>>, Gate);

/// A path as the calls record it, with `/` on every system.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn part_of(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.part", path.display()))
}

impl FakeTakeFiles {
    pub fn add_file(&self, path: &str, samples: Vec<f32>) {
        self.0
            .lock()
            .unwrap()
            .files
            .insert(PathBuf::from(path), samples);
    }

    /// A recording that was cut: a `.part` nobody finished.
    pub fn add_orphan(&self, part: &str, samples: Vec<f32>) {
        self.0
            .lock()
            .unwrap()
            .parts
            .insert(PathBuf::from(part), samples);
    }

    pub fn file(&self, path: &str) -> Option<Vec<f32>> {
        self.0.lock().unwrap().files.get(Path::new(path)).cloned()
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.0.lock().unwrap().files.keys().cloned().collect()
    }

    pub fn parts(&self) -> Vec<PathBuf> {
        self.0.lock().unwrap().parts.keys().cloned().collect()
    }

    /// What was asked, in order: `begin x`, `read x`, `recover x`, `trash x -> y`…
    pub fn calls(&self) -> Vec<String> {
        self.0.lock().unwrap().calls.clone()
    }

    /// From now on `to_trash` fails, as if the file were locked.
    pub fn to_trash_failing(&self) {
        self.0.lock().unwrap().trash_fails = true;
    }

    /// From now on reading a file waits until [`FakeTakeFiles::release_reads`].
    pub fn hold_reads(&self) {
        *self.1 .0.lock().unwrap() = true;
    }

    pub fn release_reads(&self) {
        *self.1 .0.lock().unwrap() = false;
        self.1 .1.notify_all();
    }

    /// Whether reads are being held.
    pub fn reads_held(&self) -> bool {
        *self.1 .0.lock().unwrap()
    }

    /// The `n`-th `append` (counting from 1) fails, as a full disk would.
    pub fn append_failing_at(&self, n: usize) {
        self.0.lock().unwrap().append_fails_at = Some(n);
    }

    /// How many `append` calls the writers got.
    pub fn appends(&self) -> usize {
        self.0.lock().unwrap().appends
    }

    /// How many `flush` calls the writers got.
    pub fn flushes(&self) -> usize {
        self.0.lock().unwrap().flushes
    }
}

struct FakeWriter {
    state: Arc<Mutex<State>>,
    path: PathBuf,
}

impl TakeWriter for FakeWriter {
    fn append(&mut self, samples: &[f32]) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        state.appends += 1;
        if state.append_fails_at == Some(state.appends) {
            return Err("no hay espacio en el disco".to_string());
        }
        state
            .parts
            .entry(part_of(&self.path))
            .or_default()
            .extend_from_slice(samples);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        self.state.lock().unwrap().flushes += 1;
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<PathBuf, String> {
        let mut state = self.state.lock().unwrap();
        let samples = state.parts.remove(&part_of(&self.path)).unwrap_or_default();
        state.files.insert(self.path.clone(), samples);
        state.calls.push(format!("finish {}", shown(&self.path)));
        Ok(self.path.clone())
    }

    fn abort(self: Box<Self>) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        state.parts.remove(&part_of(&self.path));
        state.calls.push(format!("abort {}", shown(&self.path)));
        Ok(())
    }
}

impl TakeFiles for FakeTakeFiles {
    fn begin(&mut self, path: &Path) -> Result<Box<dyn TakeWriter>, String> {
        let mut state = self.0.lock().unwrap();
        state.calls.push(format!("begin {}", shown(path)));
        state.parts.insert(part_of(path), Vec::new());
        Ok(Box::new(FakeWriter {
            state: Arc::clone(&self.0),
            path: path.to_path_buf(),
        }))
    }

    fn read(&self, path: &Path) -> Result<Audio, String> {
        let (held, wake) = &*self.1;
        let mut held_now = held.lock().unwrap();
        while *held_now {
            held_now = wake.wait(held_now).unwrap();
        }
        drop(held_now);
        let mut state = self.0.lock().unwrap();
        state.calls.push(format!("read {}", shown(path)));
        let samples = state
            .files
            .get(path)
            .ok_or_else(|| format!("no existe {}", path.display()))?;
        Ok(Audio::new(RATE, samples.clone()))
    }

    fn orphans(&self, _dir: &Path) -> Result<Vec<PathBuf>, String> {
        Ok(self.parts())
    }

    fn recover(&mut self, part: &Path) -> Result<PathBuf, String> {
        let mut state = self.0.lock().unwrap();
        state.calls.push(format!("recover {}", shown(part)));
        let samples = state
            .parts
            .remove(part)
            .ok_or_else(|| format!("no existe {}", part.display()))?;
        let path = PathBuf::from(part.display().to_string().trim_end_matches(".part"));
        state.files.insert(path.clone(), samples);
        Ok(path)
    }

    fn to_trash(&mut self, path: &Path, trash_dir: &Path) -> Result<PathBuf, String> {
        let mut state = self.0.lock().unwrap();
        if state.trash_fails {
            return Err("el archivo está en uso".to_string());
        }
        let samples = state
            .files
            .remove(path)
            .ok_or_else(|| format!("no existe {}", path.display()))?;
        let target = trash_dir.join(path.file_name().unwrap_or_default());
        state
            .calls
            .push(format!("trash {} -> {}", shown(path), shown(&target)));
        state.files.insert(target.clone(), samples);
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_take_becomes_a_file_when_finished_and_nothing_when_aborted() {
        let mut files = FakeTakeFiles::default();
        let mut writer = files.begin(Path::new("T/toma-0001.wav")).unwrap();
        writer.append(&[0.1, 0.2]).unwrap();
        writer.flush().unwrap();
        assert_eq!(files.parts().len(), 1);
        writer.finish().unwrap();
        assert_eq!(files.file("T/toma-0001.wav"), Some(vec![0.1, 0.2]));
        assert!(files.parts().is_empty());

        let writer = files.begin(Path::new("T/toma-0002.wav")).unwrap();
        writer.abort().unwrap();
        assert!(files.file("T/toma-0002.wav").is_none() && files.parts().is_empty());
        assert_eq!(files.flushes(), 1);
    }

    #[test]
    fn an_orphan_part_is_recovered_as_a_take() {
        let mut files = FakeTakeFiles::default();
        files.add_orphan("T/toma-0003.wav.part", vec![0.5]);
        assert_eq!(files.orphans(Path::new("T")).unwrap().len(), 1);
        let path = files.recover(Path::new("T/toma-0003.wav.part")).unwrap();
        assert_eq!(path, PathBuf::from("T/toma-0003.wav"));
        assert_eq!(files.file("T/toma-0003.wav"), Some(vec![0.5]));
    }

    #[test]
    fn reading_and_trashing_are_recorded_and_the_file_is_moved_not_deleted() {
        let mut files = FakeTakeFiles::default();
        files.add_file("T/a.wav", vec![0.3]);
        assert_eq!(files.read(Path::new("T/a.wav")).unwrap().len(), 1);
        assert!(files.read(Path::new("T/missing.wav")).is_err());
        let moved = files
            .to_trash(Path::new("T/a.wav"), Path::new("P"))
            .unwrap();
        assert_eq!(files.file(&moved.display().to_string()), Some(vec![0.3]));
        assert!(files.file("T/a.wav").is_none());
        assert_eq!(
            files.calls().last().unwrap(),
            &format!("trash T/a.wav -> {}", shown(&moved))
        );
    }
}
