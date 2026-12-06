//! The rules and the data of Dictifex. No Windows, no threads, no disk, no
//! network: the system is reached only through the traits in [`ports`].
//! See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

pub mod audio;
pub mod example;
pub mod local_date;
pub mod log;
pub mod meter;
pub mod peaks;
pub mod ports;
pub mod texts;
pub mod timecode;
