//! What `process` does with a file: reads it, runs the chain and writes the clean one, never
//! over the input and never over a file that is there unless asked.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use dictifex_domain::audio::{Audio, SampleRange};
use dictifex_domain::choices::NoiseChoice;
use dictifex_domain::ports::{Exporter, TakeFiles};
use dictifex_dsp::chain::{self, ChainSettings};
use dictifex_dsp::loudness::Loudness;
use dictifex_dsp::silence::first_silence;

use crate::process_service::{
    character_of, echo_level, noise_distance, noise_level, target, ProcessSettings,
};

/// A result this far under the target (in LU) did not reach it.
const BELOW_TARGET_LU: f32 = 1.0;

/// How `process` was asked to behave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessOptions {
    /// Write over a clean file that is already there.
    pub replace: bool,
    /// Answer with one line of JSON, for another program.
    pub json: bool,
    /// The folder of the take, when a folder was given: the names in the report are inside it.
    pub folder: Option<PathBuf>,
}

/// What came out.
pub(crate) struct Cleaned {
    pub before: Loudness,
    pub after: Loudness,
    pub gain_capped: bool,
    /// How many samples the clean file has.
    pub samples: usize,
    /// The noise removal that was applied: `No` when there was no silence to learn from.
    pub noise: NoiseChoice,
    /// The take has no silence to learn the noise from.
    pub no_silence: bool,
    /// How much further under the voice the noise sample is now, in dB.
    pub noise_drop_db: Option<f32>,
    pub below_target: bool,
    pub rate: u32,
}

/// Cleans `input` into `output`.
///
/// Without a silence there is nothing to learn the noise from: a person is told (and may add
/// one), but a program gets the rest of the chain and the `no_silence` mark.
pub(crate) fn clean_file(
    files: &dyn TakeFiles,
    exporter: &mut dyn Exporter,
    (input, output): (&Path, &Path),
    choices: ProcessSettings,
    options: &ProcessOptions,
) -> Result<Cleaned, String> {
    refuse_to_overwrite(exporter, input, output, options.replace)?;
    let audio = files
        .read(input)
        .map_err(|e| format!("No se pudo leer {}: {e}", input.display()))?;
    let range = first_silence(&audio.samples, audio.rate);
    let no_silence = range.is_none();
    let noise = match (choices.noise.removes_noise() && no_silence, options.json) {
        (true, false) => return Err(dictifex_domain::texts::edit::NO_SILENCE.es.to_string()),
        (true, true) => NoiseChoice::No,
        (false, _) => choices.noise,
    };
    let settings = ChainSettings {
        noise: noise_level(noise),
        echo: echo_level(choices.echo),
        character: character_of(choices.character),
        target: target(choices.volume),
    };
    let mut result = chain::run(
        &audio.samples,
        audio.rate,
        &settings,
        range.clone().map(|r| &audio.samples[r]),
        &mut |_| {},
        &AtomicBool::new(false),
    )
    .map_err(|e| format!("No se pudo procesar: {e}"))?;
    let noise_drop_db = range
        .and_then(|r| noise_distance(&audio.samples, &result, SampleRange::from(r)))
        .map(|d| d.after_db - d.before_db);
    let written = Audio::new(audio.rate, std::mem::take(&mut result.samples));
    let samples = written.len();
    exporter
        .write(output, &written)
        .map_err(|e| format!("No se pudo escribir {}: {e}", output.display()))?;
    let reached = result.after.integrated_lufs >= settings.target.lufs() - BELOW_TARGET_LU;
    Ok(Cleaned {
        below_target: result.gain_capped || !reached,
        before: result.before,
        after: result.after,
        gain_capped: result.gain_capped,
        samples,
        noise,
        no_silence,
        noise_drop_db,
        rate: audio.rate,
    })
}

fn refuse_to_overwrite(
    exporter: &dyn Exporter,
    input: &Path,
    output: &Path,
    replace: bool,
) -> Result<(), String> {
    if exporter.same_file(input, output) {
        return Err("La salida no puede ser el mismo archivo que la entrada".to_string());
    }
    if !replace && exporter.exists(output) {
        return Err(format!(
            "Ya existe {}; usa --replace para reemplazarlo",
            output.display()
        ));
    }
    Ok(())
}
