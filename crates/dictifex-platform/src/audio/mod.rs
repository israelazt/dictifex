//! Audio through WASAPI: the microphones and the capture.

#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod microphones;
mod mixer;
#[cfg(windows)]
mod player;

#[cfg(windows)]
pub use capture::WasapiCapture;
#[cfg(windows)]
pub(crate) use com::ComThread;
#[cfg(windows)]
pub use microphones::WasapiMicrophones;
#[cfg(windows)]
pub use player::WasapiPlayer;
