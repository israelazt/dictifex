//! The exported WAV: 24 bits, mono (D3). It never opens the take it was made from.

use std::fs;
use std::path::{Path, PathBuf};

use dictifex_domain::audio::Audio;
use dictifex_domain::ports::Exporter;

use crate::take_files::{to_i24, wav_spec};

/// Writes WAV files with `hound`.
#[derive(Debug, Default)]
pub struct HoundExporter;

impl HoundExporter {
    pub fn new() -> Self {
        Self
    }
}

impl Exporter for HoundExporter {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn same_file(&self, a: &Path, b: &Path) -> bool {
        a == b || matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
    }

    fn write(&mut self, path: &Path, audio: &Audio) -> Result<(), String> {
        let fail = |error: &dyn std::fmt::Display| {
            format!("no se pudo escribir {}: {error}", path.display())
        };
        if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
            fs::create_dir_all(folder).map_err(|e| fail(&e))?;
        }
        // Written aside and moved over the target, so a failure leaves nothing half done.
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".part");
        let temporary = PathBuf::from(temporary);
        let written = write_file(&temporary, audio);
        if let Err(error) = written {
            let _ = fs::remove_file(&temporary);
            return Err(fail(&error));
        }
        fs::rename(&temporary, path).map_err(|e| {
            let _ = fs::remove_file(&temporary);
            fail(&e)
        })
    }
}

fn write_file(path: &Path, audio: &Audio) -> Result<(), hound::Error> {
    let mut writer = hound::WavWriter::create(path, wav_spec(audio.rate))?;
    for &sample in audio.samples.iter() {
        writer.write_sample(to_i24(sample))?;
    }
    writer.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::take_files::HoundTakeFiles;
    use crate::test_folder::TestFolder;
    use dictifex_domain::ports::TakeFiles;

    #[test]
    fn the_export_reads_back_at_24_bits_and_leaves_no_part_file() {
        let folder = TestFolder::new("export");
        let path = folder.path().join("sub").join("Toma 1.wav");
        let samples: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
        HoundExporter::new()
            .write(&path, &Audio::new(48_000, samples.clone()))
            .unwrap();
        let back = HoundTakeFiles::new().read(&path).unwrap();
        assert_eq!(back.rate, 48_000);
        assert_eq!(back.samples.len(), samples.len());
        let worst = back
            .samples
            .iter()
            .zip(&samples)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(worst < 2.0_f32.powi(-22), "error {worst}");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn exporting_over_a_file_replaces_it_and_never_touches_the_original() {
        let folder = TestFolder::new("export-original");
        let mut files = HoundTakeFiles::new();
        let original = folder.path().join("toma-0001.wav");
        let mut writer = files.begin(&original).unwrap();
        writer.append(&[0.1, -0.2, 0.3]).unwrap();
        writer.finish().unwrap();
        let before = fs::read(&original).unwrap();
        let target = folder.path().join("out.wav");
        fs::write(&target, b"old").unwrap();
        HoundExporter::new()
            .write(&target, &Audio::new(48_000, vec![0.5; 100]))
            .unwrap();
        assert_eq!(fs::read(&original).unwrap(), before);
        assert_eq!(files.read(&target).unwrap().samples.len(), 100);
    }

    #[test]
    fn the_output_is_written_whole_or_not_at_all() {
        let folder = TestFolder::new("export-whole");
        // A folder in the way: the last step (the rename) fails.
        let path = folder.path().join("out.wav");
        fs::create_dir_all(path.join("busy")).unwrap();
        let result = HoundExporter::new().write(&path, &Audio::new(48_000, vec![0.5; 100]));
        assert!(result.is_err());
        assert!(path.is_dir(), "what was there is kept");
        assert!(!folder.path().join("out.wav.part").exists());
    }

    #[test]
    fn the_same_file_is_known_however_it_is_written() {
        let folder = TestFolder::new("export-same");
        let path = folder.path().join("a.wav");
        fs::write(&path, b"x").unwrap();
        let around = folder.path().join(".").join("A.WAV");
        let exporter = HoundExporter::new();
        assert!(exporter.same_file(&path, &path));
        assert_eq!(exporter.same_file(&path, &around), cfg!(windows));
        assert!(!exporter.same_file(&path, &folder.path().join("b.wav")));
        assert!(exporter.exists(&path) && !exporter.exists(&folder.path().join("b.wav")));
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error_with_the_path() {
        let folder = TestFolder::new("export-error");
        let blocker = folder.path().join("file");
        fs::write(&blocker, b"x").unwrap();
        let error = HoundExporter::new()
            .write(&blocker.join("out.wav"), &Audio::new(48_000, vec![0.0]))
            .unwrap_err();
        assert!(error.contains("out.wav"), "{error}");
    }
}
