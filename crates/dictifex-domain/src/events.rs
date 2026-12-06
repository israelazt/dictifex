//! What the services tell the interface happened.

use std::sync::Arc;

use crate::peaks::Peaks;

/// How far under the voice the noise was, before and after the chain, in dB (decision C4). It
/// does not depend on the volume.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseDistance {
    pub before_db: f32,
    pub after_db: f32,
}

/// The result of the signal chain for a take, as the interface and the player need it.
#[derive(Debug, Clone, PartialEq)]
pub struct CleanResult {
    /// The clean audio, as long as the original.
    pub samples: Arc<[f32]>,
    /// The peaks of the clean audio, built where it was computed.
    pub peaks: Arc<Peaks>,
    /// The loudness of the original and of the clean audio, in LUFS.
    pub lufs_before: f32,
    pub lufs_after: f32,
    /// The true peak of the clean audio, in dBTP.
    pub true_peak_after: f32,
    /// The audio was so quiet that the gain stopped at its maximum.
    pub gain_capped: bool,
    /// What the player adds to each version so that both sound equally loud (decision C3).
    pub original_gain_db: f32,
    pub clean_gain_db: f32,
    /// How far under the voice the noise sample is; `None` without a noise sample.
    pub noise_distance: Option<NoiseDistance>,
}

/// Something that happened and that the user may need to see.
#[derive(Debug, Clone, PartialEq)]
pub enum AppEvent {
    /// The level meter has something new to show (at most 30 times per second).
    Meter,
    /// A recording ended and take `n` was saved.
    TakeSaved(u32),
    TakeDiscarded,
    /// The microphone went away; if a take was being recorded, its number says it was saved.
    MicLost {
        saved: Option<u32>,
    },
    /// The disk failed while recording: the take was saved up to there, if it could be.
    WriteFailed {
        saved: Option<u32>,
    },
    /// The recording reached two hours.
    TwoHours,
    TakeDeleted(String),
    /// The clean version is being computed, from 0.0 to 1.0.
    ProcessProgress(f32),
    ProcessDone(CleanResult),
    /// The clean version could not be computed, and why.
    ProcessFailed(String),
    /// The file name of an export that was written.
    Exported(String),
}
