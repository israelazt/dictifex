//! Every sentence the interface shows, in Spanish and English and in one place (decision D18):
//! a [`Text`] for each fixed one and a function for each one with data. The Spanish wording is
//! the one of `design/guia-de-diseño.md`.

use crate::i18n::{Lang, Text};

/// The typographic minus sign (U+2212) the design uses in front of loudness values.
pub const MINUS: char = '\u{2212}';

/// The app and its two modes.
pub mod app {
    use super::{Lang, Text};
    pub const NAME: &str = "Dictifex";
    pub const MODE_RECORD: Text = Text::new("Grabar", "Record");
    pub const MODE_EDIT: Text = Text::new("Editar", "Edit");
    pub const TAKES_UPPER: Text = Text::new("TOMAS", "TAKES");
    pub const NO_MIC: Text = Text::new("Sin micrófono", "No microphone");
    pub const MICROPHONE: Text = Text::new("Micrófono", "Microphone");

    pub fn project(lang: Lang, name: &str) -> String {
        match lang {
            Lang::Es => format!("Proyecto: {name}"),
            Lang::En => format!("Project: {name}"),
        }
    }

    pub fn format(khz: u32, bits: u32) -> String {
        format!("{khz} kHz, {bits} bits, mono")
    }

    /// What the header says of the project and of how it records.
    pub fn status(lang: Lang, project_name: &str, khz: u32, bits: u32) -> String {
        format!("{} · {}", project(lang, project_name), format(khz, bits))
    }
}

/// The record mode.
pub mod record {
    use super::{Lang, Text};
    pub const RECORDING: Text = Text::new("GRABANDO", "RECORDING");
    pub const READY: Text = Text::new(
        "Lista para grabar. Haz una prueba de nivel",
        "Ready to record. Do a level check",
    );
    pub const LEVEL: Text = Text::new("Nivel", "Level");
    pub const INPUT_LEVEL: Text = Text::new("Volumen de entrada", "Input volume");
    pub const LEVEL_OK: Text = Text::new("Nivel correcto", "Good level");
    pub const LEVEL_NEAR: Text = Text::new("Bien, cerca del límite", "Good, close to the limit");
    pub const LEVEL_HIGH: Text =
        Text::new("Muy alto: aléjate un poco", "Too loud: move back a little");
    pub const WAV_PLAIN: Text = Text::new("WAV sin compresión", "Uncompressed WAV");
    pub const TEST_LEVEL: Text = Text::new("Probar nivel", "Check level");
    pub const SPEAK_A_FEW_SECONDS: Text =
        Text::new("Habla unos segundos", "Speak for a few seconds");
    pub const RECORD: Text = Text::new("Grabar", "Record");
    pub const SHORTCUT: Text = Text::new("Ctrl+R", "Ctrl+R");
    pub const DISCARD: Text = Text::new("Descartar", "Discard");
    pub const DELETES_THIS_TAKE: Text = Text::new("Borra esta toma", "Deletes this take");
    pub const STOP: Text = Text::new("Detener", "Stop");

    pub fn recording_subtitle(lang: Lang, number: u32) -> String {
        match lang {
            Lang::Es => format!("Grabando la toma {number}. Habla cuando quieras"),
            Lang::En => format!("Recording take {number}. Speak when you like"),
        }
    }

    pub fn will_be_saved_as(lang: Lang, number: u32) -> String {
        match lang {
            Lang::Es => format!("Se guardará como toma {number}"),
            Lang::En => format!("It will be saved as take {number}"),
        }
    }

    pub fn recording_take(lang: Lang, number: u32) -> String {
        match lang {
            Lang::Es => format!("Grabando la toma {number}"),
            Lang::En => format!("Recording take {number}"),
        }
    }

    pub fn stop_hint(clock: &str) -> String {
        format!("{clock}, Ctrl+R")
    }
}

/// The edit mode.
pub mod edit {
    use super::MINUS;
    use super::{Lang, Text};

    pub const NO_TAKE_TITLE: Text = Text::new("Sin toma", "No take");
    pub const NO_TAKE_HINT: Text = Text::new(
        "Graba una toma o abre una del panel",
        "Record a take or open one from the panel",
    );
    pub const LISTEN_TITLE: Text = Text::new("Escuchar", "Listen");
    pub const ORIGINAL: Text = Text::new("Original", "Original");
    pub const CLEAN: Text = Text::new("Limpio", "Clean");
    pub const NOISE_SAMPLE: Text = Text::new("Muestra de ruido", "Noise sample");
    pub const REMOVE_NOISE: Text = Text::new("Quitar ruido", "Remove noise");
    pub const NOISE_NO: Text = Text::new("No", "Off");
    pub const NOISE_SOFT: Text = Text::new("Suave", "Soft");
    pub const NOISE_MEDIUM: Text = Text::new("Medio", "Medium");
    pub const NOISE_STRONG: Text = Text::new("Fuerte", "Strong");
    pub const NOISE_OFF_EXPLAINED: Text = Text::new(
        "La toma queda tal como se grabó.",
        "The take stays as it was recorded.",
    );
    pub const NO_SILENCE: Text = Text::new("No hay silencio para aprender el ruido. Deja un segundo sin hablar al principio de la toma.", "There is no silence to learn the noise from. Stay quiet for a second at the start of the take.");
    pub const REMOVE_ECHO: Text = Text::new("Quitar eco", "Remove echo");
    pub const ECHO_OFF_EXPLAINED: Text = Text::new(
        "No se toca la sala: la voz queda como se grabó.",
        "The room is left alone: the voice stays as recorded.",
    );
    pub const ECHO_EXPLAINED: Text = Text::new(
        "Baja el eco de la sala que sigue a cada frase. Más fuerte puede sonar apagado.",
        "Lowers the room echo that follows each sentence. Stronger can sound muffled.",
    );
    pub const CHARACTER: Text = Text::new("Carácter de voz", "Voice character");
    pub const CHARACTER_NATURAL: Text = Text::new("Natural", "Natural");
    pub const CHARACTER_WARM: Text = Text::new("Cálida", "Warm");
    pub const CHARACTER_RADIO: Text = Text::new("Radio", "Radio");
    pub const CHARACTER_NATURAL_EXPLAINED: Text = Text::new(
        "La voz suena como se grabó.",
        "The voice sounds as it was recorded.",
    );
    pub const CHARACTER_WARM_EXPLAINED: Text = Text::new(
        "Más calidez en los graves y menos brillo, como un micrófono de estudio dinámico.",
        "Warmer lows and less sparkle, like a dynamic studio microphone.",
    );
    pub const CHARACTER_RADIO_EXPLAINED: Text = Text::new(
        "Voz cercana y densa, de radio: más graves, menos brillo y compresión marcada.",
        "A close, dense radio voice: more lows, less sparkle and firm compression.",
    );
    pub const VOLUME: Text = Text::new("Volumen", "Volume");
    pub const TARGET_VOICE: Text = Text::new("Voz en off", "Voice-over");
    pub const TARGET_VIDEO: Text = Text::new("Vídeo", "Video");
    pub const TARGET_BROADCAST: Text = Text::new("Emisión", "Broadcast");
    pub const TARGET_VOICE_EXPLAINED: Text = Text::new(
        "Sube la voz a \u{2212}16 LUFS sin pasar de \u{2212}1 dB de pico.",
        "Brings the voice to \u{2212}16 LUFS without peaking over \u{2212}1 dB.",
    );
    pub const TARGET_VIDEO_EXPLAINED: Text = Text::new(
        "Sube la voz a \u{2212}14 LUFS, el volumen habitual en plataformas de vídeo.",
        "Brings the voice to \u{2212}14 LUFS, the usual volume on video platforms.",
    );
    pub const TARGET_BROADCAST_EXPLAINED: Text = Text::new(
        "Deja la voz a \u{2212}23 LUFS, el nivel de radio y televisión.",
        "Leaves the voice at \u{2212}23 LUFS, the level of radio and television.",
    );
    pub const ORIGINAL_UNTOUCHED: Text =
        Text::new("El original queda intacto", "Original untouched");
    pub const TOO_QUIET: Text = Text::new(
        "Volumen por debajo del objetivo: la toma está muy baja",
        "Very quiet: under target",
    );
    pub const LISTEN: Text = Text::new("Escuchar", "Listen");
    pub const LISTEN_HINT: Text = Text::new("Espacio", "Space");
    pub const PAUSE: Text = Text::new("Pausa", "Pause");
    pub const EXPORT: Text = Text::new("Exportar", "Export");
    pub const EXPORT_HINT: Text = Text::new("WAV limpio, Ctrl+E", "Clean WAV, Ctrl+E");

    pub fn subtitle(lang: Lang, duration: &str, when: &str) -> String {
        match lang {
            Lang::Es => format!("{duration}, grabada {when}"),
            Lang::En => format!("{duration}, recorded {when}"),
        }
    }

    /// What the chain did to the noise, in a number that does not depend on the volume:
    /// "El ruido queda 52 dB por debajo de la voz; antes, 38 dB."
    pub fn noise_distance(lang: Lang, after_db: f32, before_db: f32) -> String {
        match lang {
            Lang::Es => format!(
                "El ruido queda {after_db:.0} dB por debajo de la voz; antes, {before_db:.0} dB."
            ),
            Lang::En => {
                format!("The noise is {after_db:.0} dB under the voice; before, {before_db:.0} dB.")
            }
        }
    }

    /// `interval` is the stretch of the noise sample, like `0:00 a 0:03`.
    pub fn noise_explained(lang: Lang, interval: &str) -> String {
        let (from, to) = interval.split_once(" a ").unwrap_or((interval, interval));
        match lang {
            Lang::Es => format!(
                "Aprende el ruido del primer silencio ({from} a {to}) y lo quita del resto. Más fuerte puede sonar metálico."
            ),
            Lang::En => format!(
                "Learns the noise from the first silence ({from} to {to}) and removes it from the rest. Stronger can sound metallic."
            ),
        }
    }

    pub fn summary(lang: Lang, noise: &str, target: &str) -> String {
        match lang {
            Lang::Es => format!("{noise}, volumen para {target}"),
            Lang::En => format!("{noise}, volume for {target}"),
        }
    }

    /// The chosen options, in order, and the target: "Ruido medio, eco suave, volumen para voz en off".
    pub fn summary_of(lang: Lang, parts: &[&str], target: &str) -> String {
        summary(lang, &parts.join(", "), target)
    }

    pub fn calculating(lang: Lang, percent: u32) -> String {
        match lang {
            Lang::Es => format!("Calculando la versión limpia, {percent} %"),
            Lang::En => format!("Cleaning, {percent} %"),
        }
    }

    /// A loudness as the design writes it: `−16 LUFS`, with the typographic minus.
    pub fn lufs(value: f32) -> String {
        let rounded = value.round() as i32;
        let sign = if rounded < 0 {
            MINUS.to_string()
        } else {
            String::new()
        };
        format!("{sign}{} LUFS", rounded.abs())
    }
}

/// The summary words of each noise and target option.
pub mod summary {
    use super::Text;
    pub const NOISE_SOFT: Text = Text::new("Ruido suave", "Soft noise removal");
    pub const NOISE_MEDIUM: Text = Text::new("Ruido medio", "Medium noise removal");
    pub const NOISE_STRONG: Text = Text::new("Ruido fuerte", "Strong noise removal");
    pub const NOISE_NONE: Text = Text::new("Sin quitar ruido", "No noise removal");
    pub const CHARACTER_WARM: Text = Text::new("voz cálida", "warm voice");
    pub const CHARACTER_RADIO: Text = Text::new("voz de radio", "radio voice");
    pub const ECHO_SOFT: Text = Text::new("eco suave", "soft echo removal");
    pub const ECHO_MEDIUM: Text = Text::new("eco medio", "medium echo removal");
    pub const ECHO_STRONG: Text = Text::new("eco fuerte", "strong echo removal");
    pub const FOR_VOICE: Text = Text::new("voz en off", "voice-over");
    pub const FOR_VIDEO: Text = Text::new("vídeo", "video");
    pub const FOR_BROADCAST: Text = Text::new("emisión", "broadcast");
}

/// The takes panel.
pub mod panel {
    use super::{Lang, Text};
    pub const UNPROCESSED: Text = Text::new("Sin procesar", "Not processed");
    pub const EDITING: Text = Text::new("Editando", "Editing");
    pub const FOOT: Text = Text::new(
        "Cada toma se guarda aparte. El original nunca se modifica.",
        "Each take is saved on its own. The original is never changed.",
    );
    pub const DELETE: Text = Text::new("Borrar", "Delete");
    pub const CANCEL: Text = Text::new("Cancelar", "Cancel");

    pub fn cleaned(lang: Lang, lufs: &str) -> String {
        match lang {
            Lang::Es => format!("Limpia, {lufs}"),
            Lang::En => format!("Clean, {lufs}"),
        }
    }

    pub fn confirm_delete(lang: Lang, name: &str) -> String {
        match lang {
            Lang::Es => format!("¿Borrar {name}?"),
            Lang::En => format!("Delete {name}?"),
        }
    }
}

/// The short notices.
pub mod toast {
    use super::{Lang, Text};
    pub const DISCARDED: Text = Text::new("Toma descartada", "Take discarded");
    pub const TEST_LEVEL: Text = Text::new(
        "Habla unos segundos y mira el nivel",
        "Speak for a few seconds and watch the level",
    );
    pub const MIC_LOST: Text = Text::new(
        "Micrófono desconectado. La toma se guardó",
        "Microphone disconnected. The take was saved",
    );
    pub const WRITE_FAILED: Text = Text::new(
        "No se pudo seguir grabando. La toma se guardó hasta aquí.",
        "Could not keep recording. The take was saved up to here.",
    );
    pub const TWO_HOURS: Text = Text::new(
        "Llevas 2 horas grabando",
        "You have been recording for 2 hours",
    );
    pub const LOW_LEVEL: Text = Text::new(
        "Nivel bajo: sube el volumen de entrada",
        "Low level: raise the input volume",
    );

    pub fn saved(lang: Lang, number: u32) -> String {
        match lang {
            Lang::Es => format!("Toma {number} guardada"),
            Lang::En => format!("Take {number} saved"),
        }
    }

    pub fn exported(lang: Lang, file: &str) -> String {
        match lang {
            Lang::Es => format!("Exportado: {file}"),
            Lang::En => format!("Exported: {file}"),
        }
    }

    pub fn deleted(lang: Lang, name: &str) -> String {
        match lang {
            Lang::Es => format!("{name} borrada"),
            Lang::En => format!("{name} deleted"),
        }
    }
}

/// The names screen readers get for controls that only show an icon.
pub mod accessible {
    use super::Text;
    pub const MINIMIZE: Text = Text::new("Minimizar", "Minimize");
    pub const MAXIMIZE: Text = Text::new("Maximizar", "Maximize");
    pub const RESTORE: Text = Text::new("Restaurar", "Restore");
    pub const CLOSE: Text = Text::new("Cerrar", "Close");
    pub const SHOW_TAKES: Text = Text::new("Mostrar las tomas", "Show the takes");
    pub const HIDE_TAKES: Text = Text::new("Ocultar las tomas", "Hide the takes");
    pub const RENAME: Text = Text::new("Renombrar", "Rename");
    pub const DELETE: Text = Text::new("Borrar", "Delete");
}

/// Why a take name is refused (P4).
pub mod name_error {
    use super::Text;
    pub const EMPTY: Text = Text::new("El nombre no puede estar vacío", "The name cannot be empty");
    pub const TOO_LONG: Text = Text::new("Máximo 60 caracteres", "60 characters at most");
    pub const FORBIDDEN: Text = Text::new(
        "No puede llevar \\ / : * ? \" < > |",
        "It cannot contain \\ / : * ? \" < > |",
    );
    pub const TAKEN: Text = Text::new(
        "Ya hay una toma con ese nombre",
        "There is already a take with that name",
    );
}

/// The settings mode.
pub mod settings {
    use super::Text;

    pub const MODE: Text = Text::new("Ajustes", "Settings");
    pub const THEME: Text = Text::new("Tema", "Theme");
    pub const THEME_EXPLAINED: Text = Text::new(
        "Automático sigue el modo de las aplicaciones de Windows.",
        "Automatic follows the app mode of Windows.",
    );
    pub const AUTO: Text = Text::new("Automático", "Automatic");
    pub const DARK: Text = Text::new("Oscuro", "Dark");
    pub const LIGHT: Text = Text::new("Claro", "Light");
    pub const LANGUAGE: Text = Text::new("Idioma", "Language");
    pub const LANGUAGE_EXPLAINED: Text = Text::new(
        "Automático usa el idioma de Windows.",
        "Automatic uses the language of Windows.",
    );
    /// A language is named in itself.
    pub const ENGLISH: Text = Text::new("English", "English");
    pub const SPANISH: Text = Text::new("Español", "Español");
    pub const LOG: Text = Text::new("Registro", "Log");
    pub const LOG_OPEN: Text = Text::new("Abrir", "Open");
    pub const LOG_EXPLAINED: Text = Text::new(
        "Lo que la app apunta mientras funciona, por si algo falla.",
        "What the app writes down while it runs, in case something fails.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_distance_is_said_in_whole_decibels() {
        assert_eq!(
            edit::noise_distance(Lang::Es, 52.2, 37.6),
            "El ruido queda 52 dB por debajo de la voz; antes, 38 dB."
        );
    }

    #[test]
    fn texts_with_data_say_what_the_design_says() {
        assert_eq!(
            record::recording_subtitle(Lang::Es, 4),
            "Grabando la toma 4. Habla cuando quieras"
        );
        assert_eq!(
            record::will_be_saved_as(Lang::Es, 4),
            "Se guardará como toma 4"
        );
        assert_eq!(record::recording_take(Lang::Es, 4), "Grabando la toma 4");
        assert_eq!(record::stop_hint("0:12"), "0:12, Ctrl+R");
        assert_eq!(
            edit::subtitle(Lang::Es, "0:42", "hoy a las 10:24"),
            "0:42, grabada hoy a las 10:24"
        );
        assert_eq!(
            edit::summary(Lang::Es, summary::NOISE_MEDIUM.es, summary::FOR_VOICE.es),
            "Ruido medio, volumen para voz en off"
        );
        assert_eq!(
            edit::summary(Lang::Es, summary::NOISE_NONE.es, summary::FOR_VIDEO.es),
            "Sin quitar ruido, volumen para vídeo"
        );
        assert_eq!(
            edit::calculating(Lang::Es, 42),
            "Calculando la versión limpia, 42 %"
        );
        assert_eq!(toast::saved(Lang::Es, 3), "Toma 3 guardada");
        assert_eq!(
            toast::exported(Lang::Es, "Toma 3.wav"),
            "Exportado: Toma 3.wav"
        );
        assert_eq!(toast::deleted(Lang::Es, "Toma 2"), "Toma 2 borrada");
        assert_eq!(panel::confirm_delete(Lang::Es, "Toma 2"), "¿Borrar Toma 2?");
        assert_eq!(app::project(Lang::Es, "Mis tomas"), "Proyecto: Mis tomas");
        assert_eq!(app::format(48, 24), "48 kHz, 24 bits, mono");
    }

    #[test]
    fn the_noise_explanation_uses_the_real_interval() {
        assert_eq!(
            edit::noise_explained(Lang::Es, "0:00 a 0:03"),
            "Aprende el ruido del primer silencio (0:00 a 0:03) y lo quita del resto. Más fuerte puede sonar metálico."
        );
    }

    #[test]
    fn a_loudness_is_written_with_the_typographic_minus() {
        assert_eq!(edit::lufs(-16.0), "\u{2212}16 LUFS");
        assert_eq!(edit::lufs(-15.6), "\u{2212}16 LUFS");
        assert_eq!(
            panel::cleaned(Lang::Es, &edit::lufs(-14.0)),
            "Limpia, \u{2212}14 LUFS"
        );
        assert!(edit::TARGET_VOICE_EXPLAINED.es.contains(MINUS));
    }

    #[test]
    fn texts_with_data_speak_english_too() {
        assert_eq!(toast::saved(Lang::En, 3), "Take 3 saved");
        assert_eq!(
            edit::noise_distance(Lang::En, 52.2, 37.6),
            "The noise is 52 dB under the voice; before, 38 dB."
        );
        assert!(edit::noise_explained(Lang::En, "0:00 a 0:03").contains("(0:00 to 0:03)"));
        assert_eq!(
            edit::summary_of(Lang::En, &["warm voice"], "video"),
            "warm voice, volume for video"
        );
    }
}
