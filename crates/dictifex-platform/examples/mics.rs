//! Lists the microphones; with `--open <text>` it also opens the first one whose
//! name contains the text for `--seconds` (2 by default) and reports what arrived.
//! Opening the microphone listens to the room: it needs the author's permission.

#[cfg(windows)]
fn main() {
    use dictifex_domain::ports::Microphones;
    use dictifex_platform::WasapiMicrophones;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let mics = match WasapiMicrophones::new().list() {
        Ok(mics) => mics,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    for mic in &mics {
        println!(
            "{} {}  [{}]",
            if mic.is_default { "*" } else { " " },
            mic.name,
            mic.id
        );
    }
    let Some(wanted) = after("--open") else {
        return;
    };
    let seconds: u64 = after("--seconds").and_then(|s| s.parse().ok()).unwrap_or(2);
    let Some(mic) = mics
        .iter()
        .find(|m| m.name.to_lowercase().contains(&wanted.to_lowercase()))
    else {
        eprintln!("No microphone contains «{wanted}».");
        std::process::exit(1);
    };
    listen(&mic.id, seconds);
}

#[cfg(windows)]
fn listen(mic_id: &str, seconds: u64) {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use dictifex_domain::ports::{Capture, CaptureEvent};
    use dictifex_platform::WasapiCapture;

    let counts = Arc::new(Mutex::new((0_usize, 0_usize, 0_usize, 0.0_f32)));
    let sink_counts = Arc::clone(&counts);
    let mut capture = WasapiCapture::new();
    let info = capture.open(
        mic_id,
        Box::new(move |event| {
            let mut c = sink_counts.lock().unwrap_or_else(|e| e.into_inner());
            match event {
                CaptureEvent::Samples(s) => {
                    c.0 += 1;
                    c.1 += s.len();
                    c.3 = s.iter().fold(c.3, |peak, x| peak.max(x.abs()));
                }
                CaptureEvent::Discontinuity => c.2 += 1,
                CaptureEvent::Lost(message) => eprintln!("lost: {message}"),
            }
        }),
    );
    println!("{info:?}");
    std::thread::sleep(Duration::from_secs(seconds));
    capture.close();
    let c = counts.lock().unwrap_or_else(|e| e.into_inner());
    println!(
        "{} packets, {} samples ({:.2} s), {} discontinuities, peak {:.1} dBFS",
        c.0,
        c.1,
        c.1 as f64 / 48_000.0,
        c.2,
        20.0 * c.3.max(1e-9).log10()
    );
}

#[cfg(not(windows))]
fn main() {}
