//! The WAV files of the takes (D3, D5): 24 bits, mono, written as `.wav.part` with the header
//! brought up to date on every `flush`, and recovered from the length of the file if the
//! recording did not end.

use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dictifex_domain::audio::Audio;
use dictifex_domain::ports::{TakeFiles, TakeWriter};
use dictifex_domain::wav::{sizes_from_len, BLOCK_ALIGN_24_MONO};

use crate::take_writer::ThreadedWriter;

/// The rate every take is written at.
const RATE: u32 = 48_000;
const PART: &str = "part";
const FULL_SCALE_24: f32 = 8_388_607.0;

/// The format of every WAV Dictifex writes (D3).
pub(crate) fn wav_spec(rate: u32) -> hound::WavSpec {
    hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    }
}

/// A sample as a 24-bit integer: `round(x · 8 388 607)`, limited, without dither (D3).
pub(crate) fn to_i24(sample: f32) -> i32 {
    // The cast saturates, and the clamp keeps it inside 24 bits. NaN becomes 0.
    (sample * FULL_SCALE_24)
        .round()
        .clamp(-8_388_608.0, FULL_SCALE_24) as i32
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut text = path.as_os_str().to_owned();
    text.push(suffix);
    PathBuf::from(text)
}

/// `path`, or `name (2).ext`, `name (3).ext`… when it is taken.
fn free_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().map(|e| e.to_string_lossy());
    (2..)
        .map(|n| match &ext {
            Some(ext) => path.with_file_name(format!("{stem} ({n}).{ext}")),
            None => path.with_file_name(format!("{stem} ({n})")),
        })
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

/// Reads and writes the WAV files of the takes with `hound`.
#[derive(Debug, Default)]
pub struct HoundTakeFiles;

impl HoundTakeFiles {
    pub fn new() -> Self {
        Self
    }
}

struct HoundWriter {
    writer: hound::WavWriter<BufWriter<File>>,
    part: PathBuf,
    target: PathBuf,
}

fn io_error(what: &str, path: &Path, error: &dyn std::fmt::Display) -> String {
    format!("{what} {}: {error}", path.display())
}

impl TakeWriter for HoundWriter {
    fn append(&mut self, samples: &[f32]) -> Result<(), String> {
        for &sample in samples {
            self.writer
                .write_sample(to_i24(sample))
                .map_err(|e| io_error("no se pudo escribir", &self.part, &e))?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        self.writer
            .flush()
            .map_err(|e| io_error("no se pudo guardar", &self.part, &e))
    }

    fn finish(self: Box<Self>) -> Result<PathBuf, String> {
        let Self {
            writer,
            part,
            target,
        } = *self;
        writer
            .finalize()
            .map_err(|e| io_error("no se pudo cerrar", &part, &e))?;
        let target = free_path(&target);
        fs::rename(&part, &target).map_err(|e| io_error("no se pudo guardar", &target, &e))?;
        Ok(target)
    }

    fn abort(self: Box<Self>) -> Result<(), String> {
        let Self { writer, part, .. } = *self;
        drop(writer);
        fs::remove_file(&part).map_err(|e| io_error("no se pudo descartar", &part, &e))
    }
}

impl TakeFiles for HoundTakeFiles {
    fn begin(&mut self, path: &Path) -> Result<Box<dyn TakeWriter>, String> {
        if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
            fs::create_dir_all(folder)
                .map_err(|e| io_error("no se pudo crear la carpeta", folder, &e))?;
        }
        let part = with_suffix(path, ".part");
        let writer = hound::WavWriter::create(&part, wav_spec(RATE))
            .map_err(|e| io_error("no se pudo crear", &part, &e))?;
        let plain = HoundWriter {
            writer,
            part,
            target: path.to_path_buf(),
        };
        Ok(Box::new(ThreadedWriter::new(Box::new(plain))?))
    }

    fn read(&self, path: &Path) -> Result<Audio, String> {
        let bad = |e: &dyn std::fmt::Display| io_error("no se pudo leer", path, e);
        let mut reader = hound::WavReader::open(path).map_err(|e| bad(&e))?;
        let spec = reader.spec();
        let step = usize::from(spec.channels.max(1));
        let samples: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
            (hound::SampleFormat::Float, 32) => reader
                .samples::<f32>()
                .step_by(step)
                .collect::<Result<_, _>>()
                .map_err(|e| bad(&e))?,
            (hound::SampleFormat::Int, bits @ 8..=32) => {
                let scale = 2.0_f32.powi(i32::from(bits) - 1);
                reader
                    .samples::<i32>()
                    .step_by(step)
                    .map(|s| s.map(|v| v as f32 / scale))
                    .collect::<Result<_, _>>()
                    .map_err(|e| bad(&e))?
            }
            (format, bits) => {
                return Err(bad(&format!(
                    "formato sin soporte ({format:?}, {bits} bits)"
                )))
            }
        };
        Ok(Audio {
            rate: spec.sample_rate,
            samples: Arc::from(samples),
        })
    }

    fn orphans(&self, dir: &Path) -> Result<Vec<PathBuf>, String> {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_error("no se pudo leer la carpeta", dir, &e)),
        };
        let mut found: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == PART))
            .collect();
        found.sort();
        Ok(found)
    }

    fn recover(&mut self, part: &Path) -> Result<PathBuf, String> {
        let fail = |e: &dyn std::fmt::Display| io_error("no se pudo recuperar", part, e);
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(part)
            .map_err(|e| fail(&e))?;
        let len = file.metadata().map_err(|e| fail(&e))?.len();
        let mut head = vec![0_u8; usize::try_from(len.min(4096)).unwrap_or(4096)];
        file.read_exact(&mut head).map_err(|e| fail(&e))?;
        let data_start = data_start(&head).ok_or_else(|| fail(&"no tiene cabecera WAV"))?;
        let (riff, data) = sizes_from_len(len, data_start, BLOCK_ALIGN_24_MONO);
        let riff = u32::try_from(riff).map_err(|e| fail(&e))?;
        let data_len = u32::try_from(data).map_err(|e| fail(&e))?;
        file.seek(SeekFrom::Start(4)).map_err(|e| fail(&e))?;
        file.write_all(&riff.to_le_bytes()).map_err(|e| fail(&e))?;
        file.seek(SeekFrom::Start(data_start - 4))
            .map_err(|e| fail(&e))?;
        file.write_all(&data_len.to_le_bytes())
            .map_err(|e| fail(&e))?;
        file.set_len(data_start + data).map_err(|e| fail(&e))?;
        file.sync_all().map_err(|e| fail(&e))?;
        drop(file);
        let target = free_path(&part.with_extension(""));
        fs::rename(part, &target).map_err(|e| fail(&e))?;
        Ok(target)
    }

    fn to_trash(&mut self, path: &Path, trash_dir: &Path) -> Result<PathBuf, String> {
        let name = path
            .file_name()
            .ok_or_else(|| io_error("no es un archivo", path, &"sin nombre"))?;
        fs::create_dir_all(trash_dir)
            .map_err(|e| io_error("no se pudo crear la papelera", trash_dir, &e))?;
        let target = free_path(&trash_dir.join(name));
        fs::rename(path, &target).map_err(|e| io_error("no se pudo mover", path, &e))?;
        Ok(target)
    }
}

/// Where the samples start: the byte after the size of the `data` chunk, found by walking the
/// chunks of the header (it is 44 for a plain header and 68 for the one `hound` writes at 24 bits).
fn data_start(head: &[u8]) -> Option<u64> {
    if head.get(..4)? != b"RIFF" || head.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12_usize;
    loop {
        let id = head.get(at..at + 4)?;
        let size = u32::from_le_bytes(head.get(at + 4..at + 8)?.try_into().ok()?);
        if id == b"data" {
            return Some(at as u64 + 8);
        }
        at += 8 + size as usize + (size as usize & 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    /// Waits (a little) until the file has at least `len` bytes.
    fn wait_for_len(path: &Path, len: u64) {
        let started = std::time::Instant::now();
        while fs::metadata(path).map_or(0, |m| m.len()) < len {
            assert!(
                started.elapsed().as_secs() < 5,
                "{} never grew",
                path.display()
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn tone(len: usize) -> Vec<f32> {
        (0..len).map(|i| (i as f32 * 0.05).sin() * 0.8).collect()
    }

    fn record(files: &mut HoundTakeFiles, path: &Path, samples: &[f32]) -> PathBuf {
        let mut writer = files.begin(path).unwrap();
        writer.append(samples).unwrap();
        writer.finish().unwrap()
    }

    #[test]
    fn what_is_written_is_read_back_within_one_24_bit_step() {
        let folder = TestFolder::new("wav-roundtrip");
        let mut files = HoundTakeFiles::new();
        let samples = tone(48_000);
        let path = record(
            &mut files,
            &folder.path().join("a").join("toma-0001.wav"),
            &samples,
        );
        let back = files.read(&path).unwrap();
        assert_eq!(back.rate, 48_000);
        assert_eq!(back.samples.len(), samples.len());
        let worst = back
            .samples
            .iter()
            .zip(&samples)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(worst < 2.0_f32.powi(-22), "error {worst}");
        assert!(!with_suffix(&path, ".part").exists());
    }

    /// Records 3 s of a sine in blocks of 480 samples, with a `flush` every 100 blocks, through
    /// `writer`, and returns the bytes of the finished file.
    fn recorded_bytes(mut writer: Box<dyn TakeWriter>, path: &Path) -> Vec<u8> {
        let samples = tone(48_000 * 3);
        for (n, block) in samples.chunks(480).enumerate() {
            // The microphone gives a block every 10 ms; here they come at once.
            while writer.append(block).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            if n % 100 == 99 {
                while writer.flush().is_err() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
        }
        let done = writer.finish().unwrap();
        assert_eq!(done, path);
        fs::read(done).unwrap()
    }

    #[test]
    fn the_writer_with_its_own_thread_writes_the_same_bytes_as_writing_in_place() {
        let folder = TestFolder::new("wav-threaded");
        let (plain_path, threaded_path) = (
            folder.path().join("plain.wav"),
            folder.path().join("threaded.wav"),
        );
        let part = with_suffix(&plain_path, ".part");
        let plain = HoundWriter {
            writer: hound::WavWriter::create(&part, wav_spec(RATE)).unwrap(),
            part,
            target: plain_path.clone(),
        };
        let in_place = recorded_bytes(Box::new(plain), &plain_path);
        let threaded = recorded_bytes(
            HoundTakeFiles::new().begin(&threaded_path).unwrap(),
            &threaded_path,
        );
        assert_eq!(in_place.len(), 3 * 48_000 * 3 + 68);
        assert!(in_place == threaded, "the two files differ");
    }

    /// What opening a take costs: reading the WAV and building its peaks (`TakesService::open`).
    /// `cargo test --release -p dictifex-platform opening_ten -- --ignored --nocapture`
    #[test]
    #[ignore = "a measure, not a test"]
    fn opening_ten_minutes_takes_how_long() {
        let folder = TestFolder::new("wav-open-ten");
        let path = folder.path().join("long.wav");
        let mut files = HoundTakeFiles::new();
        let mut writer = files.begin(&path).unwrap();
        let block = tone(480);
        for _ in 0..60_000 {
            while writer.append(&block).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        writer.finish().unwrap();
        let started = std::time::Instant::now();
        let audio = files.read(&path).unwrap();
        let read = started.elapsed();
        let peaks = dictifex_domain::peaks::Peaks::build(&audio.samples);
        println!(
            "read {read:?}, with peaks {:?} ({} peaks)",
            started.elapsed(),
            peaks.len()
        );
    }

    /// `cargo test --release -p dictifex-platform ten_minutes -- --ignored --nocapture`
    #[test]
    #[ignore = "a measure, not a test"]
    fn ten_minutes_are_closed_in_how_long() {
        let folder = TestFolder::new("wav-ten-minutes");
        let mut writer = HoundTakeFiles::new()
            .begin(&folder.path().join("long.wav"))
            .unwrap();
        let block = tone(480);
        let started = std::time::Instant::now();
        for n in 0..60_000 {
            // Packets come every 10 ms; here they come at once, so the queue is waited for.
            while writer.append(&block).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            if n % 100 == 99 {
                let _ = writer.flush();
            }
        }
        let queued = started.elapsed();
        let closing = std::time::Instant::now();
        writer.finish().unwrap();
        println!("queued in {queued:?}, finish took {:?}", closing.elapsed());
    }

    #[test]
    fn the_conversion_to_24_bits_is_rounded_and_limited() {
        assert_eq!(to_i24(0.0), 0);
        assert_eq!(to_i24(1.0), 8_388_607);
        assert_eq!(to_i24(-1.0), -8_388_607);
        assert_eq!(to_i24(2.0), 8_388_607);
        assert_eq!(to_i24(-2.0), -8_388_608);
        assert_eq!(to_i24(f32::NAN), 0);
    }

    #[test]
    fn a_part_cut_by_hand_is_recovered_with_every_whole_sample() {
        let folder = TestFolder::new("wav-recover");
        let mut files = HoundTakeFiles::new();
        let path = folder.path().join("toma-0003.wav");
        let samples = tone(10_000);
        let mut writer = files.begin(&path).unwrap();
        writer.append(&samples[..6000]).unwrap();
        writer.flush().unwrap();
        let part = with_suffix(&path, ".part");
        // The thread of the writer has the flush done when the header and 6000 samples are there.
        wait_for_len(&part, 68 + 6000 * 3);
        writer.append(&samples[6000..]).unwrap();
        // The program dies here: the buffered tail never reaches the disk, the header is old.
        std::mem::forget(writer);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let on_disk = fs::metadata(&part).unwrap().len();
        // Cut a sample in half, as a power cut can.
        OpenOptions::new()
            .write(true)
            .open(&part)
            .unwrap()
            .set_len(on_disk + 2)
            .unwrap();
        assert_eq!(files.orphans(folder.path()).unwrap(), vec![part.clone()]);
        let recovered = files.recover(&part).unwrap();
        assert_eq!(recovered, path);
        let back = files.read(&recovered).unwrap();
        assert!(back.samples.len() >= 6000, "{} samples", back.samples.len());
        for (a, b) in back.samples.iter().zip(&samples) {
            assert!((a - b).abs() < 2.0_f32.powi(-22));
        }
        assert!(files.orphans(folder.path()).unwrap().is_empty());
    }

    #[test]
    fn a_part_with_a_stale_header_gets_the_sizes_of_the_file() {
        let folder = TestFolder::new("wav-stale");
        let mut files = HoundTakeFiles::new();
        let path = folder.path().join("toma-0004.wav");
        let mut writer = files.begin(&path).unwrap();
        writer.append(&tone(100)).unwrap();
        // A header that says there is no data: hound only writes it on flush/finalize.
        drop(writer);
        let part = with_suffix(&path, ".part");
        let recovered = files.recover(&part).unwrap();
        assert_eq!(files.read(&recovered).unwrap().samples.len(), 100);
    }

    #[test]
    fn a_file_that_is_not_a_wav_is_an_error_and_not_a_panic() {
        let folder = TestFolder::new("wav-broken");
        let mut files = HoundTakeFiles::new();
        let junk = folder.path().join("junk.wav");
        fs::write(&junk, b"not a wav at all").unwrap();
        assert!(files.read(&junk).unwrap_err().contains("junk.wav"));
        let part = folder.path().join("junk.wav.part");
        fs::write(&part, b"nope").unwrap();
        assert!(files.recover(&part).is_err());
        assert!(files.read(&folder.path().join("missing.wav")).is_err());
    }

    #[test]
    fn the_trash_moves_the_file_and_numbers_the_repeats() {
        let folder = TestFolder::new("wav-trash");
        let mut files = HoundTakeFiles::new();
        let trash = folder.path().join("Papelera");
        let mut moved = Vec::new();
        for _ in 0..3 {
            let path = record(&mut files, &folder.path().join("toma-0002.wav"), &tone(10));
            moved.push(files.to_trash(&path, &trash).unwrap());
            assert!(!path.exists());
        }
        let names: Vec<_> = moved
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            ["toma-0002.wav", "toma-0002 (2).wav", "toma-0002 (3).wav"]
        );
        assert!(moved.iter().all(|p| p.exists()));
    }

    #[test]
    fn aborting_removes_only_the_part() {
        let folder = TestFolder::new("wav-abort");
        let mut files = HoundTakeFiles::new();
        let other = record(&mut files, &folder.path().join("toma-0001.wav"), &tone(10));
        let writer = files.begin(&folder.path().join("toma-0002.wav")).unwrap();
        writer.abort().unwrap();
        assert!(other.exists());
        assert!(files.orphans(folder.path()).unwrap().is_empty());
    }

    #[test]
    fn finishing_never_overwrites_a_take_that_is_already_there() {
        let folder = TestFolder::new("wav-collision");
        let mut files = HoundTakeFiles::new();
        let path = folder.path().join("toma-0001.wav");
        let first = record(&mut files, &path, &tone(10));
        let second = record(&mut files, &path, &tone(20));
        assert_eq!(first, path);
        assert_ne!(second, path);
        assert_eq!(files.read(&path).unwrap().samples.len(), 10);
    }
}
