//! What the user asks for on the command line, and what the program prints.
//! Reading the arguments is a decision, so it is here and tested, not in `main`.

use std::path::PathBuf;

use dictifex_domain::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use dictifex_domain::ports::Clock;

use crate::clean_file::ProcessOptions;
use crate::console::Console;
use crate::process_service::ProcessSettings;
use crate::status::StatusService;

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Status {
        json: bool,
    },
    Help,
    Version,
    /// No arguments: the window.
    Window,
    Devices,
    Record {
        file: PathBuf,
        seconds: u32,
        mic: Option<String>,
    },
    Measure {
        file: PathBuf,
    },
    Process {
        input: PathBuf,
        output: PathBuf,
        settings: ProcessSettings,
        options: ProcessOptions,
    },
}

/// What the program should write, and whether it went well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    pub ok: bool,
}

pub const HELP: &str =
    "Dictifex: Graba tu voz, limpia el ruido y deja el volumen listo para publicar

Uso:
  dictifex                   Abre la ventana
  dictifex devices           Lista los micrófonos
  dictifex record <archivo.wav> [--seconds N] [--mic <texto>]
                             Graba N segundos (10 por defecto)
  dictifex measure <archivo.wav>
                             Sonoridad, pico verdadero y primer silencio
  dictifex process <entrada.wav> <salida.wav> | <carpeta-de-toma> [--noise no|suave|medio|fuerte] [--echo no|suave|medio|fuerte] [--voice natural|calida|radio] [--target voz|video|emision] [--replace] [--json]
                             Limpia el ruido y deja el volumen en el objetivo. No pisa un
                             archivo que ya existe sin --replace. Con --json responde una
                             línea para otro programa.
  dictifex status [--json]   Comprueba que la app funciona
  dictifex --version         Escribe la versión
  dictifex help              Esta ayuda
";

impl Command {
    /// Reads the arguments after the program's name. `help` is the default.
    pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Self, String> {
        let mut args = args.iter().map(AsRef::as_ref);
        match args.next() {
            None => Ok(Self::Window),
            Some("help" | "--help" | "-h") => Ok(Self::Help),
            Some("devices") => match args.next() {
                None => Ok(Self::Devices),
                Some(other) => Err(format!("opción desconocida: {other}")),
            },
            Some("record") => parse_record(args),
            Some("measure") => parse_measure(args),
            Some("process") => parse_process(args),
            Some("--version") => match args.next() {
                None => Ok(Self::Version),
                Some(other) => Err(format!("opción desconocida: {other}")),
            },
            Some("status") => {
                let mut json = false;
                for arg in args {
                    match arg {
                        "--json" => json = true,
                        other => return Err(format!("opción desconocida: {other}")),
                    }
                }
                Ok(Self::Status { json })
            }
            Some(other) => Err(format!("orden desconocida: {other}")),
        }
    }

    /// Runs the four commands that need the audio adapters against the console; `None` for the rest.
    pub fn run_audio(self, console: &mut Console) -> Option<Output> {
        match self {
            Self::Devices => Some(console.devices()),
            Self::Record { file, seconds, mic } => {
                Some(console.record(&file, seconds, mic.as_deref()))
            }
            Self::Measure { file } => Some(console.measure(&file)),
            Self::Process {
                input,
                output,
                settings,
                options,
            } => Some(console.process(&input, &output, settings, &options)),
            _ => None,
        }
    }

    /// Whether `run_audio` handles it.
    pub fn needs_audio(&self) -> bool {
        matches!(
            self,
            Self::Devices | Self::Record { .. } | Self::Measure { .. } | Self::Process { .. }
        )
    }

    /// Runs it against the services.
    pub fn run<C: Clock>(self, status: &StatusService<C>) -> Output {
        match self {
            Self::Help => Output {
                text: HELP.to_string(),
                ok: true,
            },
            Self::Window => Output {
                text: "La ventana todavía no existe. Escribe `dictifex help` para ver las órdenes."
                    .to_string(),
                ok: true,
            },
            Self::Devices | Self::Record { .. } | Self::Measure { .. } | Self::Process { .. } => {
                Output {
                    text: "Esta orden necesita los adaptadores de audio, que no están conectados aquí."
                        .to_string(),
                    ok: false,
                }
            }
            Self::Version => Output {
                text: concat!("dictifex ", env!("CARGO_PKG_VERSION")).to_string(),
                ok: true,
            },
            Self::Status { json } => {
                let report = status.check();
                Output {
                    text: if json {
                        report.to_json()
                    } else {
                        report.to_text()
                    },
                    ok: true,
                }
            }
        }
    }
}

/// The value after an option, or why it is missing.
fn value_of<'a>(args: &mut impl Iterator<Item = &'a str>, option: &str) -> Result<&'a str, String> {
    args.next()
        .ok_or_else(|| format!("falta el valor de {option}"))
}

fn file_of<'a>(args: &mut impl Iterator<Item = &'a str>, what: &str) -> Result<PathBuf, String> {
    args.next()
        .filter(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .ok_or_else(|| format!("falta {what}"))
}

/// The microphone of a take of Luminifex, and where its clean version goes.
const TAKE_MIC: &str = "audio-mic.wav";
const TAKE_CLEAN: &str = "audio-mic-limpio.wav";

fn parse_record<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let file = file_of(&mut args, "el archivo de salida")?;
    let (mut seconds, mut mic) = (10, None);
    while let Some(arg) = args.next() {
        match arg {
            "--seconds" => {
                let text = value_of(&mut args, arg)?;
                seconds = text.parse::<u32>().ok().filter(|s| *s > 0).ok_or_else(|| {
                    format!("--seconds necesita un número entero mayor que 0, no «{text}»")
                })?;
            }
            "--mic" => mic = Some(value_of(&mut args, arg)?.to_string()),
            other => return Err(format!("opción desconocida: {other}")),
        }
    }
    Ok(Command::Record { file, seconds, mic })
}

fn parse_measure<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let file = file_of(&mut args, "el archivo")?;
    match args.next() {
        None => Ok(Command::Measure { file }),
        Some(other) => Err(format!("opción desconocida: {other}")),
    }
}

/// The value of `option`, which must be one of `names`.
fn named<'a, T: Copy>(
    args: &mut impl Iterator<Item = &'a str>,
    option: &str,
    names: &[(&str, T)],
) -> Result<T, String> {
    let text = value_of(args, option)?;
    names
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, value)| *value)
        .ok_or_else(|| {
            let all: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
            format!("{option} no entiende «{text}» ({})", all.join(", "))
        })
}

/// The names of the strengths, in the order of the choices.
pub(crate) const STRENGTHS: [&str; 4] = ["no", "suave", "medio", "fuerte"];
pub(crate) const VOICES: [(&str, CharacterChoice); 3] = [
    ("natural", CharacterChoice::Natural),
    ("calida", CharacterChoice::Calida),
    ("radio", CharacterChoice::Radio),
];
pub(crate) const TARGETS: [(&str, VolumeChoice); 3] = [
    ("voz", VolumeChoice::VozEnOff),
    ("video", VolumeChoice::Video),
    ("emision", VolumeChoice::Emision),
];

/// The file to clean, where its clean version goes and, if a folder was given, the folder. A
/// folder (anything that is not a .wav) is a take of Luminifex: its microphone is cleaned into a
/// file next to it.
fn process_files<'a, I: Iterator<Item = &'a str>>(
    args: &mut std::iter::Peekable<I>,
) -> Result<(PathBuf, PathBuf, Option<PathBuf>), String> {
    let first = file_of(args, "el archivo de entrada o la carpeta de una toma")?;
    let is_take = !first
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    if !is_take {
        return Ok((first, file_of(args, "el archivo de salida")?, None));
    }
    let output = match args.peek() {
        Some(next) if !next.starts_with("--") => file_of(args, "el archivo de salida")?,
        _ => first.join(TAKE_CLEAN),
    };
    Ok((first.join(TAKE_MIC), output, Some(first)))
}

/// The strength named after `option`, as its place in the list of choices.
fn strength<'a>(args: &mut impl Iterator<Item = &'a str>, option: &str) -> Result<usize, String> {
    let names: [(&str, usize); 4] = std::array::from_fn(|i| (STRENGTHS[i], i));
    named(args, option, &names)
}

fn parse_process<'a>(args: impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let mut args = args.peekable();
    let (input, output, folder) = process_files(&mut args)?;
    let mut settings = ProcessSettings {
        noise: NoiseChoice::Medio,
        echo: EchoChoice::No,
        character: CharacterChoice::Natural,
        volume: VolumeChoice::VozEnOff,
    };
    let mut options = ProcessOptions {
        folder,
        ..ProcessOptions::default()
    };
    while let Some(arg) = args.next() {
        match arg {
            "--noise" => settings.noise = NoiseChoice::ALL[strength(&mut args, arg)?],
            "--echo" => settings.echo = EchoChoice::ALL[strength(&mut args, arg)?],
            "--voice" => settings.character = named(&mut args, arg, &VOICES)?,
            "--target" => settings.volume = named(&mut args, arg, &TARGETS)?,
            "--replace" => options.replace = true,
            "--json" => options.json = true,
            other => return Err(format!("opción desconocida: {other}")),
        }
    }
    Ok(Command::Process {
        input,
        output,
        settings,
        options,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeClock;

    #[test]
    fn no_arguments_open_the_window_and_help_is_explicit() {
        let none: [&str; 0] = [];
        assert_eq!(Command::parse(&none).unwrap(), Command::Window);
        assert_eq!(Command::parse(&["help"]).unwrap(), Command::Help);
        assert_eq!(Command::parse(&["--help"]).unwrap(), Command::Help);
        assert!(Command::Window
            .run(&StatusService::new(FakeClock::ticking(1)))
            .text
            .contains("ventana"));
    }

    #[test]
    fn status_takes_its_options() {
        assert_eq!(
            Command::parse(&["status", "--json"]).unwrap(),
            Command::Status { json: true }
        );
    }

    #[test]
    fn version_writes_the_line_the_install_contract_expects() {
        let service = StatusService::new(FakeClock::ticking(1));
        assert_eq!(Command::parse(&["--version"]).unwrap(), Command::Version);
        let out = Command::Version.run(&service);
        assert!(out.ok);
        assert_eq!(out.text, format!("dictifex {}", env!("CARGO_PKG_VERSION")));
        assert!(Command::parse(&["--version", "--json"])
            .unwrap_err()
            .contains("--json"));
    }

    #[test]
    fn what_it_does_not_know_is_an_error() {
        assert!(Command::parse(&["fly"]).unwrap_err().contains("fly"));
        assert!(Command::parse(&["status", "--fast"])
            .unwrap_err()
            .contains("--fast"));
    }

    #[test]
    fn status_prints_the_report() {
        let service = StatusService::new(FakeClock::ticking(2));
        let out = Command::Status { json: false }.run(&service);
        assert!(out.ok && out.text.contains("2 ms"), "{}", out.text);
    }

    #[test]
    fn devices_record_and_measure_are_read_with_their_options() {
        assert_eq!(Command::parse(&["devices"]).unwrap(), Command::Devices);
        assert_eq!(
            Command::parse(&["record", "a.wav"]).unwrap(),
            Command::Record {
                file: "a.wav".into(),
                seconds: 10,
                mic: None
            }
        );
        assert_eq!(
            Command::parse(&["record", "a.wav", "--seconds", "60", "--mic", "NT-USB"]).unwrap(),
            Command::Record {
                file: "a.wav".into(),
                seconds: 60,
                mic: Some("NT-USB".into())
            }
        );
        assert_eq!(
            Command::parse(&["measure", "a.wav"]).unwrap(),
            Command::Measure {
                file: "a.wav".into()
            }
        );
    }

    #[test]
    fn process_defaults_to_medio_and_voz_and_reads_both_options() {
        assert_eq!(
            Command::parse(&["process", "in.wav", "out.wav"]).unwrap(),
            Command::Process {
                input: "in.wav".into(),
                output: "out.wav".into(),
                settings: ProcessSettings {
                    noise: NoiseChoice::Medio,
                    echo: EchoChoice::No,
                    character: CharacterChoice::Natural,
                    volume: VolumeChoice::VozEnOff
                },
                options: ProcessOptions::default()
            }
        );
        assert_eq!(
            Command::parse(&[
                "process", "in.wav", "out.wav", "--noise", "fuerte", "--echo", "medio", "--voice",
                "radio", "--target", "emision"
            ])
            .unwrap(),
            Command::Process {
                input: "in.wav".into(),
                output: "out.wav".into(),
                settings: ProcessSettings {
                    noise: NoiseChoice::Fuerte,
                    echo: EchoChoice::Medio,
                    character: CharacterChoice::Radio,
                    volume: VolumeChoice::Emision
                },
                options: ProcessOptions::default()
            }
        );
    }

    #[test]
    fn a_folder_is_a_take_of_luminifex_and_its_microphone_is_cleaned_next_to_it() {
        let Command::Process { input, output, .. } =
            Command::parse(&["process", "Toma", "--noise", "no"]).unwrap()
        else {
            panic!("a process command");
        };
        assert_eq!(input, std::path::Path::new("Toma").join("audio-mic.wav"));
        assert_eq!(
            output,
            std::path::Path::new("Toma").join("audio-mic-limpio.wav")
        );
        assert!(Command::parse(&["process", "in.wav"])
            .unwrap_err()
            .contains("falta el archivo de salida"));
    }

    #[test]
    fn a_program_asks_for_json_and_may_ask_to_replace() {
        let Command::Process { options, .. } =
            Command::parse(&["process", "Toma", "--json", "--replace"]).unwrap()
        else {
            panic!("a process command");
        };
        assert_eq!(
            options,
            ProcessOptions {
                replace: true,
                json: true,
                folder: Some("Toma".into())
            }
        );
        assert!(HELP.contains("--json") && HELP.contains("--replace"));
    }

    #[test]
    fn mistakes_in_the_audio_commands_say_what_is_wrong() {
        let error = |args: &[&str]| Command::parse(args).unwrap_err();
        assert!(error(&["record"]).contains("falta el archivo"));
        assert!(error(&["record", "a.wav", "--seconds"]).contains("falta el valor"));
        assert!(error(&["record", "a.wav", "--seconds", "cero"]).contains("cero"));
        assert!(error(&["record", "a.wav", "--seconds", "0"]).contains("mayor que 0"));
        assert!(error(&["record", "a.wav", "--loud"]).contains("--loud"));
        assert!(error(&["measure"]).contains("falta el archivo"));
        assert!(error(&["measure", "a.wav", "b.wav"]).contains("b.wav"));
        assert!(error(&["process", "in.wav"]).contains("salida"));
        assert!(error(&["process", "in.wav", "out.wav", "--noise", "mucho"]).contains("mucho"));
        assert!(error(&["process", "in.wav", "out.wav", "--target", "cine"]).contains("cine"));
        assert!(error(&["process", "in.wav", "out.wav", "--echo", "mucho"]).contains("mucho"));
        assert!(error(&["process", "in.wav", "out.wav", "--voice", "grave"]).contains("grave"));
        assert!(error(&["devices", "--all"]).contains("--all"));
    }

    #[test]
    fn the_audio_commands_need_their_adapters() {
        let service = StatusService::new(FakeClock::ticking(1));
        let out = Command::Devices.run(&service);
        assert!(!out.ok && out.text.contains("adaptadores"));
    }
}
