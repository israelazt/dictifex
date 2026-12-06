//! The services of Dictifex. They work only against the ports of
//! `dictifex-domain`, so they are tested with fakes and without touching the
//! system. See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

pub mod command;
pub mod status;
#[cfg(test)]
#[allow(
    dead_code,
    reason = "the fakes get their users in the services of block 3"
)]
mod testing;

pub use command::{Command, Output};
pub use status::StatusService;
