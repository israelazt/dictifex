//! The adapters of Dictifex: they implement the ports of `dictifex-domain`.
//! Nothing here knows the application. Calls to the system live in
//! `#[cfg(windows)]` modules; decoding what the system returns is plain code,
//! tested everywhere.

mod clock;
mod log_console;

pub use clock::SystemClock;
pub use log_console::install_stderr_log;
