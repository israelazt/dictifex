//! The active capture endpoints of the system.

use dictifex_domain::ports::{MicInfo, Microphones};
use windows::core::PWSTR;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::Storage::EnhancedStorage::PKEY_Devices_AudioDevice_RawProcessingSupported;
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantToBoolean, PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

use super::com::ComThread;

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("micrófonos, {what}: {error}")
}

/// Lists the microphones through WASAPI.
#[derive(Debug, Default)]
pub struct WasapiMicrophones;

impl WasapiMicrophones {
    pub fn new() -> Self {
        Self
    }
}

pub(super) fn enumerator() -> Result<IMMDeviceEnumerator, String> {
    // SAFETY: COM is initialized on this thread by the caller.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .map_err(failed("sin enumerador"))
}

/// The id of a device, as the text Windows gives it.
pub(super) fn device_id(device: &IMMDevice) -> Result<String, String> {
    // SAFETY: a live device; the string it returns is ours to free.
    let id = unsafe { device.GetId() }.map_err(failed("sin identificador"))?;
    Ok(take_string(id))
}

/// Copies a string allocated by COM and frees it.
fn take_string(text: PWSTR) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: a NUL-terminated string from the system, freed once and not used after.
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const _));
        copy
    }
}

fn property_text(device: &IMMDevice, key: &PROPERTYKEY) -> Result<String, String> {
    // SAFETY: a live device; the store and the value are released when dropped.
    unsafe {
        let store = device
            .OpenPropertyStore(STGM_READ)
            .map_err(failed("sin propiedades"))?;
        let value = store.GetValue(key).map_err(failed("sin valor"))?;
        let text = PropVariantToStringAlloc(&value).map_err(failed("sin texto"))?;
        Ok(take_string(text))
    }
}

pub(super) fn device_name(device: &IMMDevice) -> Result<String, String> {
    property_text(device, &PKEY_Device_FriendlyName)
}

/// Whether the endpoint allows raw processing (no AGC or noise suppression of Windows).
pub(super) fn supports_raw(device: &IMMDevice) -> bool {
    // SAFETY: a live device; the value is released when dropped.
    unsafe {
        let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
            return false;
        };
        let Ok(value) = store.GetValue(&PKEY_Devices_AudioDevice_RawProcessingSupported) else {
            return false;
        };
        PropVariantToBoolean(&value)
            .map(bool::from)
            .unwrap_or(false)
    }
}

impl Microphones for WasapiMicrophones {
    fn list(&self) -> Result<Vec<MicInfo>, String> {
        let _com = ComThread::enter();
        let enumerator = enumerator()?;
        // SAFETY: a live enumerator.
        let default_id = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
            .ok()
            .and_then(|device| device_id(&device).ok());
        // SAFETY: a live enumerator.
        let devices = unsafe { enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) }
            .map_err(failed("sin lista"))?;
        // SAFETY: a live collection.
        let count = unsafe { devices.GetCount() }.map_err(failed("sin cuenta"))?;
        let mut found = Vec::new();
        for index in 0..count {
            // SAFETY: an index below the count of a live collection.
            let Ok(device) = (unsafe { devices.Item(index) }) else {
                continue;
            };
            let Ok(id) = device_id(&device) else { continue };
            let name = device_name(&device).unwrap_or_else(|_| id.clone());
            let is_default = default_id.as_deref() == Some(id.as_str());
            found.push(MicInfo {
                id,
                name,
                is_default,
            });
        }
        Ok(found)
    }
}
