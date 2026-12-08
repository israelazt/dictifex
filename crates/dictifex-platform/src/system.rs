//! Two small things of Windows the settings need: its language and showing the log.

use std::path::Path;
use std::process::Command;

use dictifex_domain::i18n::Lang;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

/// The language Windows shows its own interface in.
pub fn system_lang() -> Lang {
    // SAFETY: no arguments and no preconditions; it returns a number.
    Lang::from_langid(unsafe { GetUserDefaultUILanguage() })
}

/// Opens the log of the data folder in Notepad, which every Windows has.
pub fn open_log(folder: &Path) -> Result<(), String> {
    Command::new("notepad.exe")
        .arg(folder.join("dictifex.log"))
        .spawn()
        .map(drop)
        .map_err(|e| format!("could not open Notepad: {e}"))
}
