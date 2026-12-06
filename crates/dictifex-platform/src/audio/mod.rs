//! Audio through WASAPI: the microphones and the capture.

#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod microphones;

#[cfg(windows)]
pub use capture::WasapiCapture;
#[cfg(windows)]
pub use microphones::WasapiMicrophones;
