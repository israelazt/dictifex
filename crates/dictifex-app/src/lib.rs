//! The services of Dictifex. They work only against the ports of
//! `dictifex-domain`, so they are tested with fakes and without touching the
//! system. See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

pub mod capture_service;
pub mod clean_file;
pub mod command;
pub mod console;
pub mod core;
pub mod export_service;
pub mod playback_service;
pub mod process_report;
pub mod process_service;
pub mod record_service;
pub mod shared;
pub mod status;
pub mod takes_service;
#[cfg(test)]
#[allow(
    dead_code,
    reason = "the fakes get their users in the services of block 3"
)]
mod testing;

pub use command::{Command, Output};
pub use status::StatusService;
