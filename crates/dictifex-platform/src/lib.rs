//! The adapters of Dictifex: they implement the ports of `dictifex-domain`.
//! Nothing here knows the application. Calls to the system live in
//! `#[cfg(windows)]` modules; decoding what the system returns is plain code,
//! tested everywhere.

mod audio;
mod clock;
#[cfg(windows)]
mod data_folder;
mod exporter;
#[cfg(test)]
mod icon_font_tests;
#[cfg(windows)]
mod local_time;
mod log_console;
#[cfg(windows)]
mod log_file;
#[cfg(windows)]
mod save_dialog;
mod store;
#[cfg(windows)]
mod system;
mod take_files;
mod take_writer;
#[cfg(test)]
mod test_folder;

#[cfg(windows)]
pub use audio::{WasapiCapture, WasapiMicLevel, WasapiMicrophones, WasapiPlayer};
pub use clock::SystemClock;
#[cfg(windows)]
pub use data_folder::data_folder;
pub use exporter::HoundExporter;
/// The painter of Fexarium Kit: it draws the lists of the interface and measures its texts.
#[cfg(windows)]
pub use fx_win::{save_png, Painted, Painter};
#[cfg(windows)]
pub use local_time::WindowsLocalTime;
pub use log_console::install_stderr_log;
#[cfg(windows)]
pub use log_file::install_file_log;
/// The icon font the painter is given: the icons of the interface and of the kit, cut from Lucide.
pub const LUCIDE: &[u8] = include_bytes!("../assets/fonts/lucide.ttf");
#[cfg(windows)]
pub use save_dialog::WindowsSaveDialog;
pub use store::JsonProjectStore;
#[cfg(windows)]
pub use system::{open_log, system_lang};
pub use take_files::HoundTakeFiles;
