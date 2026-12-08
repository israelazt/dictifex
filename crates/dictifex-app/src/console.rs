//! The audio commands of the command line (D19): the engine can be used and trusted before
//! there is a window. It works against the same ports as the core.

use std::path::Path;

use dictifex_domain::audio::Audio;
use dictifex_domain::ports::{Capture, Clock, Exporter, Microphones, TakeFiles};
use dictifex_domain::timecode;
use dictifex_dsp::loudness::measure;
use dictifex_dsp::silence::first_silence;

use crate::capture_service::CaptureService;
use crate::clean_file::{clean_file, Cleaned, ProcessOptions};
use crate::command::Output;
use crate::process_report::{failure_json, ProcessReport};
use crate::process_service::ProcessSettings;

/// The rate of everything the app records.
const RATE: u32 = 48_000;
/// How long `record` waits for audio that never comes, beyond the requested length.
const GRACE_MS: u64 = 5000;
/// How often `record` looks at what the microphone delivered.
const POLL_MS: u64 = 10;

pub struct Console {
    microphones: Box<dyn Microphones>,
    capture: CaptureService,
    files: Box<dyn TakeFiles>,
    exporter: Box<dyn Exporter>,
    clock: Box<dyn Clock>,
}

fn fail(text: impl Into<String>) -> Output {
    Output {
        text: text.into(),
        ok: false,
    }
}

fn ok(text: impl Into<String>) -> Output {
    Output {
        text: text.into(),
        ok: true,
    }
}

/// A level for the console: one decimal, and a word for silence.
fn level(db: f32) -> String {
    if db.is_finite() {
        format!("{db:.1}")
    } else {
        "silencio".to_string()
    }
}

impl Console {
    pub fn new(
        microphones: Box<dyn Microphones>,
        capture: Box<dyn Capture>,
        files: Box<dyn TakeFiles>,
        exporter: Box<dyn Exporter>,
        clock: Box<dyn Clock>,
    ) -> Self {
        Self {
            microphones,
            capture: CaptureService::new(capture),
            files,
            exporter,
            clock,
        }
    }

    /// `devices`: the microphones, the default one marked.
    pub fn devices(&self) -> Output {
        match self.microphones.list() {
            Err(error) => fail(format!("No se pudo listar los micrófonos: {error}")),
            Ok(mics) if mics.is_empty() => fail("No hay micrófonos."),
            Ok(mics) => ok(mics
                .iter()
                .map(|m| {
                    format!(
                        "{} {}  [{}]",
                        if m.is_default { "*" } else { " " },
                        m.name,
                        m.id
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")),
        }
    }

    /// `measure`: loudness, peaks and the first silence of a WAV.
    pub fn measure(&self, file: &Path) -> Output {
        let audio = match self.files.read(file) {
            Ok(audio) => audio,
            Err(error) => return fail(format!("No se pudo leer {}: {error}", file.display())),
        };
        match report(&audio) {
            Ok(text) => ok(text),
            Err(error) => fail(error),
        }
    }

    /// `process`: the chain over a WAV, written to another WAV. With `--json` the answer is
    /// the line of `process_report`, also when it fails.
    pub fn process(
        &mut self,
        input: &Path,
        output: &Path,
        choices: ProcessSettings,
        options: &ProcessOptions,
    ) -> Output {
        let result = clean_file(
            self.files.as_ref(),
            self.exporter.as_mut(),
            (input, output),
            choices,
            options,
        );
        match result {
            Ok(done) if options.json => {
                ok(ProcessReport::new((input, output), choices, options, &done).to_json())
            }
            Ok(done) => ok(summary_text(&done, output)),
            Err(error) if options.json => fail(failure_json(&error)),
            Err(error) => fail(error),
        }
    }

    /// `record`: records `seconds` from the microphone whose name or id contains `mic`
    /// (or the default one) into `file`.
    pub fn record(&mut self, file: &Path, seconds: u32, mic: Option<&str>) -> Output {
        let id = match self.choose_mic(mic) {
            Ok(id) => id,
            Err(text) => return fail(text),
        };
        let wanted = u64::from(seconds) * u64::from(RATE);
        let mut writer = match self.files.begin(file) {
            Ok(writer) => writer,
            Err(error) => return fail(format!("No se pudo crear {}: {error}", file.display())),
        };
        let outcome = self.capture_into(&mut writer, &id, wanted);
        self.capture.close();
        match outcome {
            Ok(summary) => match writer.finish() {
                Ok(path) => ok(format!("{summary}\nGuardado: {}", path.display())),
                Err(error) => fail(format!("No se pudo cerrar el archivo: {error}")),
            },
            Err(text) => {
                let _ = writer.abort();
                fail(text)
            }
        }
    }

    fn choose_mic(&self, wanted: Option<&str>) -> Result<String, String> {
        let mics = self
            .microphones
            .list()
            .map_err(|e| format!("No se pudo listar los micrófonos: {e}"))?;
        let found = match wanted {
            Some(text) => {
                let text = text.to_lowercase();
                mics.iter().find(|m| {
                    m.id.to_lowercase().contains(&text) || m.name.to_lowercase().contains(&text)
                })
            }
            None => mics.iter().find(|m| m.is_default).or(mics.first()),
        };
        found.map(|m| m.id.clone()).ok_or_else(|| match wanted {
            Some(text) => format!("No hay ningún micrófono que contenga «{text}»."),
            None => "No hay micrófonos.".to_string(),
        })
    }

    fn capture_into(
        &mut self,
        writer: &mut Box<dyn dictifex_domain::ports::TakeWriter>,
        id: &str,
        wanted: u64,
    ) -> Result<String, String> {
        self.capture
            .open(id)
            .map_err(|e| format!("No se pudo abrir el micrófono: {e}"))?;
        let started = self.clock.monotonic();
        let (mut recorded, mut lost_packets) = (0_u64, 0_usize);
        while recorded < wanted {
            let now = u64::try_from(self.clock.monotonic().saturating_sub(started).as_millis())
                .unwrap_or(u64::MAX);
            let drained = self.capture.pump(now);
            lost_packets += drained.discontinuities;
            for chunk in &drained.chunks {
                writer
                    .append(chunk)
                    .map_err(|e| format!("No se pudo escribir la grabación: {e}"))?;
                recorded += chunk.len() as u64;
            }
            if let Some(why) = drained.lost {
                return Err(format!("El micrófono se perdió: {why}"));
            }
            if now > wanted * 1000 / u64::from(RATE) + GRACE_MS {
                return Err("El micrófono no entrega audio.".to_string());
            }
            self.clock.sleep(std::time::Duration::from_millis(POLL_MS));
        }
        Ok(format!(
            "Grabados {}, con {lost_packets} corte(s).",
            timecode::short(recorded, RATE)
        ))
    }
}

/// What `process` tells a person.
fn summary_text(done: &Cleaned, output: &Path) -> String {
    format!(
        "Antes:   {} LUFS, {} dBTP\nDespués: {} LUFS, {} dBTP{}\nEscrito: {}",
        level(done.before.integrated_lufs),
        level(done.before.true_peak_db),
        level(done.after.integrated_lufs),
        level(done.after.true_peak_db),
        if done.gain_capped {
            "\nVolumen por debajo del objetivo: la toma está muy baja"
        } else {
            ""
        },
        output.display()
    )
}

fn report(audio: &Audio) -> Result<String, String> {
    let loudness = measure(&audio.samples, audio.rate)?;
    let silence = match first_silence(&audio.samples, audio.rate) {
        Some(r) => timecode::interval(r.start as u64, r.end as u64, audio.rate),
        None => "ninguno".to_string(),
    };
    Ok(format!(
        "Duración: {} ({} Hz)\nSonoridad: {} LUFS\nPico verdadero: {} dBTP\nPico de muestra: {} dBFS\nPrimer silencio: {silence}",
        timecode::short(audio.len() as u64, audio.rate),
        audio.rate,
        level(loudness.integrated_lufs),
        level(loudness.true_peak_db),
        level(loudness.sample_peak_db),
    ))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use dictifex_domain::ports::{CaptureEvent, MicInfo};

    use super::*;
    use crate::testing::{
        signals, FakeCapture, FakeClock, FakeExporter, FakeMicrophones, FakeTakeFiles,
    };
    use dictifex_domain::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};

    struct Rig {
        console: Console,
        files: FakeTakeFiles,
        exporter: FakeExporter,
        capture: FakeCapture,
        mics: FakeMicrophones,
    }

    fn mic(id: &str, name: &str, is_default: bool) -> MicInfo {
        MicInfo {
            id: id.into(),
            name: name.into(),
            is_default,
        }
    }

    fn rig() -> Rig {
        let files = FakeTakeFiles::default();
        let exporter = FakeExporter::default();
        let capture = FakeCapture::default();
        let mics = FakeMicrophones::with(vec![
            mic("a", "Micrófono de la portátil", false),
            mic("b", "RØDE NT-USB Mini", true),
        ]);
        let console = Console::new(
            Box::new(mics.clone()),
            Box::new(capture.clone()),
            Box::new(files.clone()),
            Box::new(exporter.clone()),
            Box::new(FakeClock::ticking(1)),
        );
        Rig {
            console,
            files,
            exporter,
            capture,
            mics,
        }
    }

    /// 3 s of a voice-like signal after 2 s of quiet noise.
    fn take() -> Vec<f32> {
        let mut audio = signals::noise(3, 0.0017, 48_000 * 2);
        audio.extend(signals::voice(48_000 * 3));
        audio
    }

    #[test]
    fn devices_lists_the_microphones_and_marks_the_default() {
        let rig = rig();
        let out = rig.console.devices();
        assert!(out.ok);
        assert_eq!(out.text.lines().count(), 2);
        assert!(out.text.contains("* RØDE NT-USB Mini  [b]"));
        rig.mics.set(vec![]);
        assert!(!rig.console.devices().ok);
        rig.mics.fail_with("sin permiso");
        assert!(rig.console.devices().text.contains("sin permiso"));
    }

    #[test]
    fn measure_reports_loudness_peaks_and_the_first_silence() {
        let rig = rig();
        rig.files.add_file("voz.wav", take());
        let out = rig.console.measure(Path::new("voz.wav"));
        assert!(out.ok, "{}", out.text);
        assert!(
            out.text.contains("Duración: 0:05 (48000 Hz)"),
            "{}",
            out.text
        );
        assert!(out.text.contains("Sonoridad:") && out.text.contains("Pico verdadero:"));
        assert!(
            out.text.contains("Primer silencio: 0:00 a 0:02"),
            "{}",
            out.text
        );
        assert!(!rig.console.measure(Path::new("falta.wav")).ok);
    }

    fn settings(noise: NoiseChoice, volume: VolumeChoice) -> ProcessSettings {
        ProcessSettings {
            noise,
            echo: EchoChoice::No,
            character: CharacterChoice::Natural,
            volume,
        }
    }

    #[test]
    fn process_writes_a_file_at_the_target_and_prints_before_and_after() {
        let mut rig = rig();
        rig.files.add_file("voz.wav", take());
        let out = rig.console.process(
            Path::new("voz.wav"),
            Path::new("limpia.wav"),
            settings(NoiseChoice::Medio, VolumeChoice::VozEnOff),
            &ProcessOptions::default(),
        );
        assert!(out.ok, "{}", out.text);
        assert!(
            out.text.contains("Antes:")
                && out.text.contains("Después:")
                && out.text.contains("limpia.wav")
        );
        assert_eq!(
            rig.exporter.written(),
            vec![(PathBuf::from("limpia.wav"), 240_000)]
        );
        // The input is only read.
        assert_eq!(rig.files.calls(), vec!["read voz.wav"]);
    }

    #[test]
    fn process_with_noise_removal_needs_a_silence() {
        let mut rig = rig();
        rig.files
            .add_file("ruidosa.wav", signals::voice(48_000 * 3));
        let out = rig.console.process(
            Path::new("ruidosa.wav"),
            Path::new("x.wav"),
            settings(NoiseChoice::Fuerte, VolumeChoice::Video),
            &ProcessOptions::default(),
        );
        assert!(
            !out.ok && out.text.contains("No hay silencio"),
            "{}",
            out.text
        );
        assert!(rig.exporter.written().is_empty());
        let without = rig.console.process(
            Path::new("ruidosa.wav"),
            Path::new("x.wav"),
            settings(NoiseChoice::No, VolumeChoice::Video),
            &ProcessOptions::default(),
        );
        assert!(without.ok, "{}", without.text);
    }

    fn process_to(rig: &mut Rig, input: &str, output: &str, options: &ProcessOptions) -> Output {
        rig.console.process(
            Path::new(input),
            Path::new(output),
            settings(NoiseChoice::Medio, VolumeChoice::Video),
            options,
        )
    }

    #[test]
    fn an_existing_output_is_kept_unless_replace_is_given() {
        let mut rig = rig();
        rig.files.add_file("voz.wav", take());
        rig.exporter.there_is("limpia.wav");
        let out = process_to(
            &mut rig,
            "voz.wav",
            "limpia.wav",
            &ProcessOptions::default(),
        );
        assert_eq!(
            out.text,
            "Ya existe limpia.wav; usa --replace para reemplazarlo"
        );
        assert!(!out.ok && rig.exporter.written().is_empty());
        let replace = ProcessOptions {
            replace: true,
            ..ProcessOptions::default()
        };
        assert!(process_to(&mut rig, "voz.wav", "limpia.wav", &replace).ok);
        assert_eq!(rig.exporter.written().len(), 1);
    }

    #[test]
    fn the_input_is_never_the_output() {
        let mut rig = rig();
        rig.files.add_file("voz.wav", take());
        let replace = ProcessOptions {
            replace: true,
            ..ProcessOptions::default()
        };
        let out = process_to(&mut rig, "voz.wav", "voz.wav", &replace);
        assert_eq!(
            out.text,
            "La salida no puede ser el mismo archivo que la entrada"
        );
        assert!(!out.ok && rig.exporter.written().is_empty());
    }

    fn json() -> ProcessOptions {
        ProcessOptions {
            json: true,
            ..ProcessOptions::default()
        }
    }

    #[test]
    fn a_program_gets_one_line_and_a_take_without_silence_is_still_cleaned() {
        let mut rig = rig();
        rig.files.add_file("voz.wav", take());
        rig.files
            .add_file("seguida.wav", signals::voice(48_000 * 3));
        let with = process_to(&mut rig, "voz.wav", "a.wav", &json());
        assert!(with.ok && with.text.lines().count() == 1, "{}", with.text);
        assert!(with.text.contains("\"noise\":\"medio\""), "{}", with.text);
        assert!(with.text.contains("\"no_silence\":false"));
        assert!(with.text.contains("\"samples\":240000"));
        let without = process_to(&mut rig, "seguida.wav", "b.wav", &json());
        assert!(without.ok, "{}", without.text);
        assert!(
            without.text.contains("\"noise\":\"no\""),
            "{}",
            without.text
        );
        assert!(without.text.contains("\"no_silence\":true"));
        assert!(without.text.contains("\"noise_drop_db\":null"));
    }

    #[test]
    fn a_failure_is_one_line_with_the_reason() {
        let mut rig = rig();
        let out = process_to(&mut rig, "falta.wav", "a.wav", &json());
        assert!(!out.ok);
        assert_eq!(out.text.lines().count(), 1);
        assert!(
            out.text.starts_with(
                "{\"format\":\"dictifex-process\",\"version\":1,\"error\":\"No se pudo leer falta.wav"
            ),
            "{}",
            out.text
        );
    }

    #[test]
    fn without_json_the_text_does_not_change() {
        let mut rig = rig();
        rig.files.add_file("voz.wav", take());
        let out = process_to(&mut rig, "voz.wav", "a.wav", &ProcessOptions::default());
        let lines: Vec<&str> = out.text.lines().collect();
        assert!(lines[0].starts_with("Antes:   "), "{}", out.text);
        assert!(lines[1].starts_with("Después: "), "{}", out.text);
        assert_eq!(lines.last(), Some(&"Escrito: a.wav"));
    }

    #[test]
    fn record_writes_the_requested_seconds_to_the_file() {
        let mut rig = rig();
        let packets = vec![0.1_f32; 48_000]
            .chunks(4800)
            .map(|c| CaptureEvent::Samples(c.to_vec()))
            .collect();
        rig.capture.deliver_on_open(packets);
        let out = rig.console.record(Path::new("a.wav"), 1, Some("nt-usb"));
        assert!(out.ok, "{}", out.text);
        assert!(
            out.text.contains("Grabados 0:01, con 0 corte(s)"),
            "{}",
            out.text
        );
        assert_eq!(rig.capture.opened(), vec!["b".to_string()]);
        assert_eq!(rig.files.file("a.wav").unwrap().len(), 48_000);
        assert!(!rig.capture.is_open());
    }

    #[test]
    fn record_fails_clearly_when_the_microphone_is_unknown_silent_or_lost() {
        let mut rig = rig();
        assert!(rig
            .console
            .record(Path::new("a.wav"), 1, Some("zzz"))
            .text
            .contains("zzz"));
        let silent = rig.console.record(Path::new("a.wav"), 1, None);
        assert!(
            !silent.ok && silent.text.contains("no entrega audio"),
            "{}",
            silent.text
        );
        assert!(rig.files.file("a.wav").is_none() && rig.files.parts().is_empty());
        rig.capture
            .deliver_on_open(vec![CaptureEvent::Lost("desconectado".into())]);
        let lost = rig.console.record(Path::new("b.wav"), 1, None);
        assert!(!lost.ok && lost.text.contains("desconectado"));
    }
}
