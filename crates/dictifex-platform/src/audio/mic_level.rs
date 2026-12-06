//! The input volume of a microphone: the slider of the sound settings of Windows.

use dictifex_domain::ports::MicLevel;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::System::Com::CLSCTX_ALL;

use super::com::ComThread;
use super::microphones::enumerator;

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("volumen de entrada, {what}: {error}")
}

/// Reads and sets the volume of a capture endpoint.
#[derive(Debug, Default)]
pub struct WasapiMicLevel;

impl WasapiMicLevel {
    pub fn new() -> Self {
        Self
    }
}

fn volume_of(mic_id: &str) -> Result<IAudioEndpointVolume, String> {
    let enumerator = enumerator()?;
    let wide: Vec<u16> = mic_id.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: a live enumerator and a NUL-terminated id.
    let device = unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
        .map_err(failed("el micrófono ya no está"))?;
    // SAFETY: a live device; no activation parameters.
    unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
        .map_err(failed("el dispositivo no tiene volumen"))
}

impl MicLevel for WasapiMicLevel {
    fn get(&self, mic_id: &str) -> Result<f32, String> {
        let _com = ComThread::enter();
        let volume = volume_of(mic_id)?;
        // SAFETY: a live endpoint volume.
        unsafe { volume.GetMasterVolumeLevelScalar() }.map_err(failed("no se pudo leer"))
    }

    fn set(&mut self, mic_id: &str, level: f32) -> Result<(), String> {
        let _com = ComThread::enter();
        let volume = volume_of(mic_id)?;
        // SAFETY: a live endpoint volume; no event context.
        unsafe { volume.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()) }
            .map_err(failed("no se pudo cambiar"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_microphone_that_does_not_exist_is_an_error_not_a_crash() {
        let mut level = WasapiMicLevel::new();
        assert!(level.get("{0.0.1.00000000}.{no-such-device}").is_err());
        assert!(level.set("{0.0.1.00000000}.{no-such-device}", 0.5).is_err());
    }
}
