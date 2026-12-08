//! What building one frame of the interface costs: only `view`, with the real text measures.
//!
//! `cargo run --release -p dictifex --example frame_cost`

#[cfg(windows)]
#[path = "scenes/mod.rs"]
mod scenes;

#[cfg(windows)]
fn main() {
    use dictifex_ui::{tokens, view, Ctx};
    use std::hint::black_box;
    use std::time::Instant;

    const FRAMES: usize = 200;
    let painter =
        dictifex_platform::Painter::offscreen(Some(dictifex_platform::LUCIDE)).expect("painter");
    let (model, ui) = scenes::scene("editar").expect("scene");
    let cx = Ctx {
        size: (2880, 1620),
        scale: 2.0,
        palette: &tokens::DARK,
        own: &tokens::DICTIFEX_DARK,
        measure: &painter,
        ui: &ui,
    };
    let mut micros: Vec<u128> = (0..FRAMES)
        .map(|_| {
            let started = Instant::now();
            black_box(view(black_box(&model), &cx));
            started.elapsed().as_micros()
        })
        .collect();
    micros.sort_unstable();
    println!(
        "view of editar at 2880x1620, {FRAMES} frames: p50 {} us, p99 {} us",
        micros[FRAMES / 2],
        micros[FRAMES * 99 / 100]
    );
}

#[cfg(not(windows))]
fn main() {}
