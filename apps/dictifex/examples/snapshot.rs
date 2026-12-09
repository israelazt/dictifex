//! Paints the real interface off screen with made-up data and writes a PNG, to compare it with
//! the design (V11). All the sample content of the program lives here.
//!
//! `cargo run -p dictifex --example snapshot -- --scene editar --scale 2 --out samples/shots/editar.png`

#[cfg(windows)]
#[path = "scenes/mod.rs"]
mod scenes;

#[cfg(windows)]
fn main() {
    use dictifex_ui::{tokens, view, Ctx, UiState};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let scene = after("--scene").unwrap_or_else(|| "editar".to_string());
    let scale: f32 = after("--scale").and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let light = after("--theme").is_some_and(|t| t == "light");
    let (w, h) = after("--size")
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
        })
        .unwrap_or((1440.0, 810.0));
    let out = after("--out").unwrap_or_else(|| format!("samples/shots/{scene}.png"));
    let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);

    let mut painter =
        dictifex_platform::Painter::offscreen(Some(dictifex_platform::LUCIDE)).expect("painter");
    let Some((mut model, ui)) = scenes::scene(&scene) else {
        eprintln!("unknown scene {scene}: grabar, grabando, editar, editar-sin-silencio, ajustes");
        std::process::exit(2);
    };
    // `--lang en` shows the words in English (the made-up data stays as it is).
    if after("--lang").is_some_and(|l| l == "en") {
        model.lang = dictifex_domain::i18n::Lang::En;
    }
    // As the program does it: in half a screen the takes start hidden (`--takes` shows them).
    if dictifex_ui::is_half((pw, ph)) {
        model.panel_open = args.iter().any(|a| a == "--takes");
    }
    let (palette, own) = tokens::palettes(light);
    // `--scroll max` shows the bottom of a column that does not fit (V7).
    let scroll = after("--scroll").map_or(0, |s| s.parse().unwrap_or(i32::MAX));
    let ui = UiState {
        scroll_px: scroll,
        ..ui
    };
    let cx = Ctx {
        size: (pw, ph),
        scale,
        palette,
        own,
        measure: &painter,
        ui: &ui,
    };
    let frame = view(&model, &cx);
    let pixels = painter
        .snapshot(&frame.list, pw as u32, ph as u32, palette.background)
        .expect("snapshot");
    save(&out, &pixels, (pw as u32, ph as u32));
    println!("{out}: {pw}x{ph}, {} draws", frame.list.items().count());
}

/// The pixels as a PNG, making its folder.
#[cfg(windows)]
fn save(out: &str, pixels: &[u8], (width, height): (u32, u32)) {
    let path = std::path::Path::new(out);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("folder");
    }
    dictifex_platform::save_png(path, pixels, width, height).expect("png");
}

#[cfg(not(windows))]
fn main() {}
