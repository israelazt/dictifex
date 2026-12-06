//! Prints the input volume that Windows has for every microphone. It only reads: it opens
//! no microphone and changes nothing.

#[cfg(windows)]
fn main() {
    use dictifex_domain::ports::{MicLevel, Microphones};
    use dictifex_platform::{WasapiMicLevel, WasapiMicrophones};

    let mics = WasapiMicrophones::new().list().unwrap_or_default();
    let level = WasapiMicLevel::new();
    for mic in &mics {
        match level.get(&mic.id) {
            Ok(value) => println!("{:>4.0} %  {}", value * 100.0, mic.name),
            Err(error) => println!(" n/d    {}  ({error})", mic.name),
        }
    }
}

#[cfg(not(windows))]
fn main() {}
