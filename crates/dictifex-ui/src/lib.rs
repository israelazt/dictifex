//! The interface of Dictifex: from the `Model` to a draw list and the places that can be clicked.
//! It knows no system: the window gives it the size, the scale and a way to measure texts.
//! See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

mod cards;
mod footer;
mod frame;
mod header;
mod logo;
mod meter;
mod mics;
mod panel;
mod settings;
mod shape;
mod stage;
mod toast;
mod wave;

pub mod focus;
pub mod icons;
pub mod keys;
pub mod tokens;

pub use focus::FocusKey;
pub use frame::{seek_sample, view, Ctx, Target, UiState, View};
/// The volume, 0.0 to 1.0, that a pointer at `x` means on a slider whose line is `track`.
pub use fx_ui::arena::value_at as slider_level;
pub use fx_ui::arena::WindowButton;
pub use fx_ui::draw::Hit;
pub use fx_ui::draw::Rect;
pub use shape::is_half;

#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod tests;
