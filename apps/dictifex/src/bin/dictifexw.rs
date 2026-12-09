//! The same window as `dictifex`, as a program without a console: what the Start menu opens.
//! The console commands are `dictifex`'s.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../window/mod.rs"]
mod window;

#[cfg(windows)]
fn main() {
    window::open();
}

/// Dictifex only has its system adapters for Windows so far.
#[cfg(not(windows))]
fn main() {
    dictifex_platform::install_stderr_log();
    dictifex_domain::log_error!("Dictifex does not have an adapter for this system yet.");
    std::process::exit(1);
}
