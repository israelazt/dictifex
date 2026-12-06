//! Plays a WAV for 6 s: the original, and from second 3 the same take 12 dB quieter, switched
//! at the same sample. It sounds through the speakers: it needs the author's permission.
//! Usage: `cargo run -p dictifex-platform --example play -- <wav>`

#[cfg(windows)]
fn main() {
    use std::sync::Arc;
    use std::time::Duration;

    use dictifex_domain::modes::Listen;
    use dictifex_domain::ports::{Player, TakeFiles};
    use dictifex_platform::{HoundTakeFiles, WasapiPlayer};

    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: play <wav>");
        std::process::exit(2);
    };
    let audio = match HoundTakeFiles::new().read(std::path::Path::new(&path)) {
        Ok(audio) => audio,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    let quiet: Arc<[f32]> = audio.samples.iter().map(|s| s * 0.25).collect();
    let mut player = WasapiPlayer::new();
    let started = player
        .load(audio.rate, Arc::clone(&audio.samples), Some(quiet))
        .and_then(|()| player.play(0, Listen::Original));
    if let Err(error) = started {
        eprintln!("{error}");
        std::process::exit(1);
    }
    std::thread::sleep(Duration::from_secs(3));
    println!("switch at sample {}", player.position());
    player.switch(Listen::Limpio);
    std::thread::sleep(Duration::from_secs(3));
    println!("end at sample {}", player.position());
}

#[cfg(not(windows))]
fn main() {}
