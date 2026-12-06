//! The rules and the data of Dictifex. No Windows, no threads, no disk, no
//! network: the system is reached only through the traits in [`ports`].
//! See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

pub mod action;
pub mod audio;
pub mod choices;
pub mod draw;
pub mod events;
pub mod example;
pub mod local_date;
pub mod log;
pub mod meter;
pub mod model;
pub mod modes;
pub mod peaks;
pub mod png;
pub mod ports;
pub mod project;
pub mod settings;
pub mod take;
pub mod take_name;
pub mod texts;
pub mod timecode;
pub mod wav;
