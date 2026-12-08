//! Every sentence the interface shows, in Spanish and in one place (decision D18): a `const`
//! for each fixed text and a function for each text with data. The wording is the one of
//! `design/guia-de-diseño.md`.

/// The typographic minus sign (U+2212) the design uses in front of loudness values.
pub const MINUS: char = '\u{2212}';

/// The app and its two modes.
pub mod app {
    pub const NAME: &str = "Dictifex";
    pub const MODE_RECORD: &str = "Grabar";
    pub const MODE_EDIT: &str = "Editar";
    pub const TAKES_UPPER: &str = "TOMAS";
    pub const NO_MIC: &str = "Sin micrófono";
    pub const MICROPHONE: &str = "Micrófono";

    pub fn project(name: &str) -> String {
        format!("Proyecto: {name}")
    }

    pub fn format(khz: u32, bits: u32) -> String {
        format!("{khz} kHz, {bits} bits, mono")
    }

    /// What the header says of the project and of how it records.
    pub fn status(project_name: &str, khz: u32, bits: u32) -> String {
        format!("{} · {}", project(project_name), format(khz, bits))
    }
}

/// The record mode.
pub mod record {
    pub const READY: &str = "Lista para grabar. Haz una prueba de nivel";
    pub const LEVEL: &str = "Nivel";
    pub const INPUT_LEVEL: &str = "Volumen de entrada";
    pub const LEVEL_OK: &str = "Nivel correcto";
    pub const LEVEL_NEAR: &str = "Bien, cerca del límite";
    pub const LEVEL_HIGH: &str = "Muy alto: aléjate un poco";
    pub const WAV_PLAIN: &str = "WAV sin compresión";
    pub const TEST_LEVEL: &str = "Probar nivel";
    pub const SPEAK_A_FEW_SECONDS: &str = "Habla unos segundos";
    pub const RECORD: &str = "Grabar";
    pub const SHORTCUT: &str = "Ctrl+R";
    pub const DISCARD: &str = "Descartar";
    pub const DELETES_THIS_TAKE: &str = "Borra esta toma";
    pub const STOP: &str = "Detener";

    pub fn recording_subtitle(number: u32) -> String {
        format!("Grabando la toma {number}. Habla cuando quieras")
    }

    pub fn will_be_saved_as(number: u32) -> String {
        format!("Se guardará como toma {number}")
    }

    pub fn recording_take(number: u32) -> String {
        format!("Grabando la toma {number}")
    }

    pub fn stop_hint(clock: &str) -> String {
        format!("{clock}, Ctrl+R")
    }
}

/// The edit mode.
pub mod edit {
    use super::MINUS;

    pub const NO_TAKE_TITLE: &str = "Sin toma";
    pub const NO_TAKE_HINT: &str = "Graba una toma o abre una del panel";
    pub const LISTEN_TITLE: &str = "Escuchar";
    pub const ORIGINAL: &str = "Original";
    pub const CLEAN: &str = "Limpio";
    pub const NOISE_SAMPLE: &str = "Muestra de ruido";
    pub const REMOVE_NOISE: &str = "Quitar ruido";
    pub const NOISE_NO: &str = "No";
    pub const NOISE_SOFT: &str = "Suave";
    pub const NOISE_MEDIUM: &str = "Medio";
    pub const NOISE_STRONG: &str = "Fuerte";
    pub const NOISE_OFF_EXPLAINED: &str = "La toma queda tal como se grabó.";
    pub const NO_SILENCE: &str =
        "No hay silencio para aprender el ruido. Deja un segundo sin hablar al principio de la toma.";
    pub const REMOVE_ECHO: &str = "Quitar eco";
    pub const ECHO_OFF_EXPLAINED: &str = "No se toca la sala: la voz queda como se grabó.";
    pub const ECHO_EXPLAINED: &str =
        "Baja el eco de la sala que sigue a cada frase. Más fuerte puede sonar apagado.";
    pub const CHARACTER: &str = "Carácter de voz";
    pub const CHARACTER_NATURAL: &str = "Natural";
    pub const CHARACTER_WARM: &str = "Cálida";
    pub const CHARACTER_RADIO: &str = "Radio";
    pub const CHARACTER_NATURAL_EXPLAINED: &str = "La voz suena como se grabó.";
    pub const CHARACTER_WARM_EXPLAINED: &str =
        "Más calidez en los graves y menos brillo, como un micrófono de estudio dinámico.";
    pub const CHARACTER_RADIO_EXPLAINED: &str =
        "Voz cercana y densa, de radio: más graves, menos brillo y compresión marcada.";
    pub const VOLUME: &str = "Volumen";
    pub const TARGET_VOICE: &str = "Voz en off";
    pub const TARGET_VIDEO: &str = "Vídeo";
    pub const TARGET_BROADCAST: &str = "Emisión";
    pub const TARGET_VOICE_EXPLAINED: &str =
        "Sube la voz a \u{2212}16 LUFS sin pasar de \u{2212}1 dB de pico.";
    pub const TARGET_VIDEO_EXPLAINED: &str =
        "Sube la voz a \u{2212}14 LUFS, el volumen habitual en plataformas de vídeo.";
    pub const TARGET_BROADCAST_EXPLAINED: &str =
        "Deja la voz a \u{2212}23 LUFS, el nivel de radio y televisión.";
    pub const ORIGINAL_UNTOUCHED: &str = "El original queda intacto";
    pub const TOO_QUIET: &str = "Volumen por debajo del objetivo: la toma está muy baja";
    pub const LISTEN: &str = "Escuchar";
    pub const LISTEN_HINT: &str = "Espacio";
    pub const PAUSE: &str = "Pausa";
    pub const EXPORT: &str = "Exportar";
    pub const EXPORT_HINT: &str = "WAV limpio, Ctrl+E";

    pub fn subtitle(duration: &str, when: &str) -> String {
        format!("{duration}, grabada {when}")
    }

    /// What the chain did to the noise, in a number that does not depend on the volume:
    /// "El ruido queda 52 dB por debajo de la voz; antes, 38 dB."
    pub fn noise_distance(after_db: f32, before_db: f32) -> String {
        format!(
            "El ruido queda {:.0} dB por debajo de la voz; antes, {:.0} dB.",
            after_db, before_db
        )
    }

    /// `interval` is the stretch of the noise sample, like `0:00 a 0:03`.
    pub fn noise_explained(interval: &str) -> String {
        let (from, to) = interval.split_once(" a ").unwrap_or((interval, interval));
        format!(
            "Aprende el ruido del primer silencio ({from} a {to}) y lo quita del resto. Más fuerte puede sonar metálico."
        )
    }

    pub fn summary(noise: &str, target: &str) -> String {
        format!("{noise}, volumen para {target}")
    }

    /// The chosen options, in order, and the target: "Ruido medio, eco suave, volumen para voz en off".
    pub fn summary_of(parts: &[&str], target: &str) -> String {
        format!("{}, volumen para {target}", parts.join(", "))
    }

    pub fn calculating(percent: u32) -> String {
        format!("Calculando la versión limpia, {percent} %")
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
    pub const NOISE_SOFT: &str = "Ruido suave";
    pub const NOISE_MEDIUM: &str = "Ruido medio";
    pub const NOISE_STRONG: &str = "Ruido fuerte";
    pub const NOISE_NONE: &str = "Sin quitar ruido";
    pub const CHARACTER_WARM: &str = "voz cálida";
    pub const CHARACTER_RADIO: &str = "voz de radio";
    pub const ECHO_SOFT: &str = "eco suave";
    pub const ECHO_MEDIUM: &str = "eco medio";
    pub const ECHO_STRONG: &str = "eco fuerte";
    pub const FOR_VOICE: &str = "voz en off";
    pub const FOR_VIDEO: &str = "vídeo";
    pub const FOR_BROADCAST: &str = "emisión";
}

/// The takes panel.
pub mod panel {
    pub const UNPROCESSED: &str = "Sin procesar";
    pub const EDITING: &str = "Editando";
    pub const FOOT: &str = "Cada toma se guarda aparte. El original nunca se modifica.";
    pub const DELETE: &str = "Borrar";
    pub const CANCEL: &str = "Cancelar";

    pub fn cleaned(lufs: &str) -> String {
        format!("Limpia, {lufs}")
    }

    pub fn confirm_delete(name: &str) -> String {
        format!("¿Borrar {name}?")
    }
}

/// The short notices.
pub mod toast {
    pub const DISCARDED: &str = "Toma descartada";
    pub const TEST_LEVEL: &str = "Habla unos segundos y mira el nivel";
    pub const MIC_LOST: &str = "Micrófono desconectado. La toma se guardó";
    pub const WRITE_FAILED: &str = "No se pudo seguir grabando. La toma se guardó hasta aquí.";
    pub const TWO_HOURS: &str = "Llevas 2 horas grabando";
    pub const LOW_LEVEL: &str = "Nivel bajo: sube el volumen de entrada";

    pub fn saved(number: u32) -> String {
        format!("Toma {number} guardada")
    }

    pub fn exported(file: &str) -> String {
        format!("Exportado: {file}")
    }

    pub fn deleted(name: &str) -> String {
        format!("{name} borrada")
    }
}

/// The names screen readers get for controls that only show an icon.
pub mod accessible {
    pub const MINIMIZE: &str = "Minimizar";
    pub const MAXIMIZE: &str = "Maximizar";
    pub const RESTORE: &str = "Restaurar";
    pub const CLOSE: &str = "Cerrar";
    pub const SHOW_TAKES: &str = "Mostrar las tomas";
    pub const HIDE_TAKES: &str = "Ocultar las tomas";
    pub const RENAME: &str = "Renombrar";
    pub const DELETE: &str = "Borrar";
}

/// Why a take name is refused (P4).
pub mod name_error {
    pub const EMPTY: &str = "El nombre no puede estar vacío";
    pub const TOO_LONG: &str = "Máximo 60 caracteres";
    pub const FORBIDDEN: &str = "No puede llevar \\ / : * ? \" < > |";
    pub const TAKEN: &str = "Ya hay una toma con ese nombre";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_distance_is_said_in_whole_decibels() {
        assert_eq!(
            edit::noise_distance(52.2, 37.6),
            "El ruido queda 52 dB por debajo de la voz; antes, 38 dB."
        );
    }

    #[test]
    fn texts_with_data_say_what_the_design_says() {
        assert_eq!(
            record::recording_subtitle(4),
            "Grabando la toma 4. Habla cuando quieras"
        );
        assert_eq!(record::will_be_saved_as(4), "Se guardará como toma 4");
        assert_eq!(record::recording_take(4), "Grabando la toma 4");
        assert_eq!(record::stop_hint("0:12"), "0:12, Ctrl+R");
        assert_eq!(
            edit::subtitle("0:42", "hoy a las 10:24"),
            "0:42, grabada hoy a las 10:24"
        );
        assert_eq!(
            edit::summary(summary::NOISE_MEDIUM, summary::FOR_VOICE),
            "Ruido medio, volumen para voz en off"
        );
        assert_eq!(
            edit::summary(summary::NOISE_NONE, summary::FOR_VIDEO),
            "Sin quitar ruido, volumen para vídeo"
        );
        assert_eq!(edit::calculating(42), "Calculando la versión limpia, 42 %");
        assert_eq!(toast::saved(3), "Toma 3 guardada");
        assert_eq!(toast::exported("Toma 3.wav"), "Exportado: Toma 3.wav");
        assert_eq!(toast::deleted("Toma 2"), "Toma 2 borrada");
        assert_eq!(panel::confirm_delete("Toma 2"), "¿Borrar Toma 2?");
        assert_eq!(app::project("Mis tomas"), "Proyecto: Mis tomas");
        assert_eq!(app::format(48, 24), "48 kHz, 24 bits, mono");
    }

    #[test]
    fn the_noise_explanation_uses_the_real_interval() {
        assert_eq!(
            edit::noise_explained("0:00 a 0:03"),
            "Aprende el ruido del primer silencio (0:00 a 0:03) y lo quita del resto. Más fuerte puede sonar metálico."
        );
    }

    #[test]
    fn a_loudness_is_written_with_the_typographic_minus() {
        assert_eq!(edit::lufs(-16.0), "\u{2212}16 LUFS");
        assert_eq!(edit::lufs(-15.6), "\u{2212}16 LUFS");
        assert_eq!(
            panel::cleaned(&edit::lufs(-14.0)),
            "Limpia, \u{2212}14 LUFS"
        );
        assert!(edit::TARGET_VOICE_EXPLAINED.contains(MINUS));
    }
}
