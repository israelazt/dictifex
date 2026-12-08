//! The line `process --json` writes for another program: Luminifex's contract with Dictifex
//! (`DICTIFEX_PLAN.md` there). Its shape is pinned by `tests/data/dictifex-process.json`, which
//! Luminifex also keeps: change one and the other must follow, with a new `version`.

use std::fmt::Write as _;
use std::path::Path;

use dictifex_domain::choices::{EchoChoice, NoiseChoice};

use crate::clean_file::{Cleaned, ProcessOptions};
use crate::command::{STRENGTHS, TARGETS, VOICES};
use crate::process_service::ProcessSettings;

const FORMAT: &str = "dictifex-process";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessReport {
    pub dictifex: String,
    pub input: String,
    pub output: String,
    pub samples: usize,
    pub sample_rate: u32,
    pub noise: &'static str,
    pub echo: &'static str,
    pub voice: &'static str,
    pub target: &'static str,
    pub lufs: Option<f32>,
    pub true_peak_db: Option<f32>,
    pub noise_drop_db: Option<f32>,
    pub below_target: bool,
    pub no_silence: bool,
}

impl ProcessReport {
    pub(crate) fn new(
        (input, output): (&Path, &Path),
        choices: ProcessSettings,
        options: &ProcessOptions,
        done: &Cleaned,
    ) -> Self {
        let shown = |path: &Path| {
            let inside = options
                .folder
                .as_deref()
                .and_then(|folder| path.strip_prefix(folder).ok());
            inside.unwrap_or(path).display().to_string()
        };
        let finite = |value: f32| value.is_finite().then_some(value);
        Self {
            dictifex: env!("CARGO_PKG_VERSION").to_string(),
            input: shown(input),
            output: shown(output),
            samples: done.samples,
            sample_rate: done.rate,
            noise: noise_name(done.noise),
            echo: echo_name(choices.echo),
            voice: name_of(&VOICES, choices.character),
            target: name_of(&TARGETS, choices.volume),
            lufs: finite(done.after.integrated_lufs),
            true_peak_db: finite(done.after.true_peak_db),
            noise_drop_db: done.noise_drop_db.and_then(finite),
            below_target: done.below_target,
            no_silence: done.no_silence,
        }
    }

    /// One line of JSON.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"format\":\"{FORMAT}\",\"version\":{VERSION},\"dictifex\":{},\"input\":{},\
             \"output\":{},\"samples\":{},\"sample_rate\":{},\"channels\":1,\"noise\":{},\
             \"echo\":{},\"voice\":{},\"target\":{},\"lufs\":{},\"true_peak_db\":{},\
             \"noise_drop_db\":{},\"below_target\":{},\"no_silence\":{}}}",
            text(&self.dictifex),
            text(&self.input),
            text(&self.output),
            self.samples,
            self.sample_rate,
            text(self.noise),
            text(self.echo),
            text(self.voice),
            text(self.target),
            number(self.lufs),
            number(self.true_peak_db),
            number(self.noise_drop_db),
            self.below_target,
            self.no_silence,
        )
    }
}

/// The line of a run that failed.
pub fn failure_json(reason: &str) -> String {
    format!(
        "{{\"format\":\"{FORMAT}\",\"version\":{VERSION},\"error\":{}}}",
        text(reason)
    )
}

fn noise_name(choice: NoiseChoice) -> &'static str {
    let at = NoiseChoice::ALL.iter().position(|c| *c == choice);
    STRENGTHS[at.unwrap_or(0)]
}

fn echo_name(choice: EchoChoice) -> &'static str {
    let at = EchoChoice::ALL.iter().position(|c| *c == choice);
    STRENGTHS[at.unwrap_or(0)]
}

fn name_of<T: PartialEq + Copy>(names: &[(&'static str, T)], value: T) -> &'static str {
    names
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("", |(name, _)| name)
}

/// A JSON string, quoted and escaped.
fn text(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                // Writing to a String cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A level with one decimal, or `null` when there is nothing to say.
fn number(value: Option<f32>) -> String {
    value.map_or_else(|| "null".to_string(), |v| format!("{v:.1}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../tests/data/dictifex-process.json");

    #[test]
    fn the_report_has_every_field_of_the_contract() {
        let report = ProcessReport {
            dictifex: "0.2.0".into(),
            input: "audio-mic.wav".into(),
            output: "audio-mic-limpio.wav".into(),
            samples: 2_880_000,
            sample_rate: 48_000,
            noise: "medio",
            echo: "no",
            voice: "natural",
            target: "video",
            lufs: Some(-14.0),
            true_peak_db: Some(-1.3),
            noise_drop_db: Some(11.8),
            below_target: false,
            no_silence: false,
        };
        assert_eq!(report.to_json(), EXAMPLE.trim_end());
    }

    #[test]
    fn paths_and_reasons_are_escaped() {
        assert_eq!(
            failure_json("C:\\toma \"1\"\nfalta"),
            "{\"format\":\"dictifex-process\",\"version\":1,\
             \"error\":\"C:\\\\toma \\\"1\\\"\\nfalta\"}"
        );
    }
}
