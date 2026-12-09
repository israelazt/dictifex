//! Everything the interface can ask for. The window turns clicks and keys into these; the
//! core does what each one says (decisions live there, not in the window).

use crate::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use crate::i18n::{LangMode, ThemeMode};
use crate::modes::{Listen, Mode};

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SetMode(Mode),
    StartRecording,
    StopRecording,
    DiscardRecording,
    /// "Probar nivel": only tells the user what to do; the meter is always on.
    TestLevel,
    SelectMic(String),
    /// The input volume of the chosen microphone, 0.0 to 1.0.
    SetMicLevel(f32),
    OpenTake(u32),
    SetNoise(NoiseChoice),
    SetEcho(EchoChoice),
    SetCharacter(CharacterChoice),
    SetVolume(VolumeChoice),
    SetListen(Listen),
    TogglePlay,
    Seek(usize),
    Export,
    TogglePanel,
    /// The window took, or left, the shape of half a screen: there the takes start hidden.
    SetNarrow(bool),
    /// The window is closing at this size, in logical pixels: it is remembered.
    WindowClosed {
        size: (u32, u32),
    },
    StartRename(u32),
    CommitRename(String),
    CancelRename,
    AskDelete(u32),
    ConfirmDelete,
    CancelDelete,
    SetTheme(ThemeMode),
    SetLanguage(LangMode),
    /// Show the log file; the window does it.
    OpenLog,
    /// Time passes: the window sends it on a timer while something moves.
    Tick,
}
