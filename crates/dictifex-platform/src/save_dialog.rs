//! "Guardar como" of Windows for the export (P7): the WAV filter, the suggested name, the folder
//! of last time and the extension `wav`.

use std::path::{Path, PathBuf};

use dictifex_domain::log_warn;
use dictifex_domain::ports::SaveDialog;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileSaveDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, FOS_FORCEFILESYSTEM,
    FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, SIGDN_FILESYSPATH,
};

/// The dialog, shown from a thread of its own (the dialog needs a single-threaded apartment).
#[derive(Debug, Default)]
pub struct WindowsSaveDialog;

impl WindowsSaveDialog {
    pub fn new() -> Self {
        Self
    }
}

impl SaveDialog for WindowsSaveDialog {
    fn ask(&mut self, suggested_name: &str, start_dir: Option<&Path>) -> Option<PathBuf> {
        let name = suggested_name.to_string();
        let start = start_dir.map(Path::to_path_buf);
        let shown = std::thread::Builder::new()
            .name("dictifex-save-dialog".to_string())
            .spawn(move || show(&name, start.as_deref()))
            .ok()?
            .join();
        match shown {
            Ok(Ok(path)) => path,
            Ok(Err(error)) => {
                log_warn!("the save dialog failed: {error}");
                None
            }
            Err(_) => {
                log_warn!("the save dialog thread panicked");
                None
            }
        }
    }
}

/// Balances the apartment of the thread.
struct Apartment(bool);

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: this thread's successful CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }
}

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("diálogo, {what}: {error}")
}

/// `Ok(None)` is the user cancelling.
fn show(name: &str, start_dir: Option<&Path>) -> Result<Option<PathBuf>, String> {
    // SAFETY: balanced by the Drop of `Apartment` when it succeeds.
    let _apartment = Apartment(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok());
    // SAFETY: the class of the system's own dialog.
    let dialog: IFileSaveDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL) }
        .map_err(failed("no se pudo crear"))?;
    configure(&dialog, name, start_dir)?;
    // SAFETY: a live dialog; no owner window yet.
    if unsafe { dialog.Show(None) }.is_err() {
        // Cancelling is an error code of Show.
        return Ok(None);
    }
    // SAFETY: the dialog just returned with a choice.
    let item = unsafe { dialog.GetResult() }.map_err(failed("sin resultado"))?;
    path_of(&item).map(Some)
}

fn configure(dialog: &IFileSaveDialog, name: &str, start_dir: Option<&Path>) -> Result<(), String> {
    let (label, pattern) = (HSTRING::from("WAV (*.wav)"), HSTRING::from("*.wav"));
    let filter = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(label.as_ptr()),
        pszSpec: PCWSTR(pattern.as_ptr()),
    }];
    // SAFETY: a live dialog; the strings live through the calls (the dialog copies them).
    unsafe {
        dialog.SetFileTypes(&filter).map_err(failed("sin filtro"))?;
        dialog
            .SetDefaultExtension(&HSTRING::from("wav"))
            .map_err(failed("sin extensión"))?;
        dialog
            .SetFileName(&HSTRING::from(name))
            .map_err(failed("sin nombre"))?;
        let options = dialog.GetOptions().map_err(failed("sin opciones"))?;
        dialog
            .SetOptions(options | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST)
            .map_err(failed("sin opciones"))?;
    }
    if let Some(dir) = start_dir.filter(|d| d.is_dir()) {
        // SAFETY: a NUL-terminated path that lives through the call. A folder that cannot be
        // used only means the dialog opens where Windows wants.
        let folder: Result<IShellItem, _> =
            unsafe { SHCreateItemFromParsingName(&HSTRING::from(dir.as_os_str()), None) };
        if let Ok(folder) = folder {
            // SAFETY: a live dialog and a live item.
            let _ = unsafe { dialog.SetFolder(&folder) };
        }
    }
    Ok(())
}

fn path_of(item: &IShellItem) -> Result<PathBuf, String> {
    // SAFETY: a live item; the string it returns is ours to free.
    let text = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.map_err(failed("sin ruta"))?;
    // SAFETY: a NUL-terminated string from the system, copied and freed once.
    let path = unsafe {
        let path = text.to_string();
        CoTaskMemFree(Some(text.0 as *const _));
        path
    };
    path.map(PathBuf::from)
        .map_err(|e| format!("diálogo, la ruta no es válida: {e}"))
}
