//! The interface of Dictifex: from the `Model` to a draw list and the places that can be clicked.
//! It knows no system: the window gives it the size, the scale and a way to measure texts.
//! See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

mod cards;
mod footer;
mod frame;
mod header;
mod meter;
mod panel;
mod stage;
mod toast;
mod wave;

pub mod icons;
pub mod tokens;

pub use frame::{seek_sample, slider_level, view, Ctx, Frame, Hit, Target, UiState, WindowButton};

#[cfg(test)]
mod tests;
