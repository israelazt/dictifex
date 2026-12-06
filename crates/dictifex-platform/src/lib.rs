//! The adapters of Dictifex: they implement the ports of `dictifex-domain`.
//! Nothing here knows the application. Calls to the system live in
//! `#[cfg(windows)]` modules; decoding what the system returns is plain code,
//! tested everywhere.

mod audio;
mod clock;
#[cfg(windows)]
mod data_folder;
mod exporter;
mod log_console;
#[cfg(windows)]
mod log_file;
mod store;
mod take_files;
#[cfg(test)]
mod test_folder;

#[cfg(windows)]
pub use audio::{WasapiCapture, WasapiMicrophones};
pub use clock::SystemClock;
#[cfg(windows)]
pub use data_folder::data_folder;
pub use exporter::HoundExporter;
pub use log_console::install_stderr_log;
#[cfg(windows)]
pub use log_file::install_file_log;
pub use store::JsonProjectStore;
pub use take_files::HoundTakeFiles;
