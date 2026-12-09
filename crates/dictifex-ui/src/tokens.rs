//! The only place with a colour, a measure or a size of letter (V1). The palettes, the scale and
//! the text styles are the ones of Fexarium Kit; here is only what is Dictifex's own.

use fx_ui::draw::{Rgba, Weight};

pub use fx_ui::tokens::scale::{STROKE_FIELD, STROKE_MARK};
pub use fx_ui::tokens::{
    contrast, px, rem, Palette, TextStyle, Theme, ACTION, BODY, BRAND, DARK, DATA, LIGHT, ROW,
    TITLE, WHITE,
};

/// The colours only Dictifex has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictifexPalette {
    /// The wave that is not being listened to, and a mode that cannot be chosen.
    pub wave_off: Rgba,
}

pub const DICTIFEX_DARK: DictifexPalette = DictifexPalette {
    wave_off: Rgba::hex(0x5E7385),
};

pub const DICTIFEX_LIGHT: DictifexPalette = DictifexPalette {
    wave_off: Rgba::hex(0x8FA2AF),
};

/// The colours of the light theme or of the dark one: the kit's and Dictifex's own.
pub fn palettes(light: bool) -> (&'static Palette, &'static DictifexPalette) {
    if light {
        (&LIGHT, &DICTIFEX_LIGHT)
    } else {
        (&DARK, &DICTIFEX_DARK)
    }
}

pub const HEADER_H: f32 = 4.0;
pub const CONTROL_H: f32 = 3.0;
pub const FOOT_H: f32 = 6.0;
pub const PANEL_W: f32 = 22.0;
pub const OUTER: f32 = 2.0;
pub const WAVE_MIN_H: f32 = 6.0;
pub const RULER_H: f32 = 2.0;
/// The waveform of half a screen: enough to see that it is recording.
pub const STRIP_H: f32 = 7.0;
pub const MIC_MIN_W: f32 = 16.0;
/// The row of the input volume under the meter.
pub const LEVEL_ROW_H: f32 = 3.0;
pub const CARD_H: f32 = 7.0;
/// The height of a card when the window is low.
pub const CARD_COMPACT_H: f32 = 5.5;
/// The height of the wave that the cards leave before they go compact.
pub const WAVE_ROOMY_H: f32 = 12.0;

/// Body text in the heaviest weight: the active mode, the options and the names of takes.
pub const BODY_STRONG: TextStyle = BODY.sized(BODY.size_px, Weight::ExtraBold);
/// The summary of the footer.
pub const SUMMARY: TextStyle = ROW.sized(ROW.size_px, Weight::ExtraBold);

/// The next size down of the scale, for text that does not fit; `None` at the smallest.
pub fn smaller(style: TextStyle) -> Option<TextStyle> {
    const SIZES: [u16; 5] = [48, 32, 24, 20, 16];
    let next = SIZES.iter().position(|size| *size <= style.size_px)? + 1;
    SIZES.get(next).map(|&size| style.sized(size, style.weight))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(p: &Palette) -> Vec<(&'static str, Rgba, Rgba)> {
        vec![
            ("text/background", p.text, p.background),
            ("text/panel", p.text, p.panel),
            ("text/panel2", p.text, p.panel2),
            ("text_secondary/background", p.text_secondary, p.background),
            ("text_secondary/panel", p.text_secondary, p.panel),
            ("text_secondary/panel2", p.text_secondary, p.panel2),
            ("accent_text/panel", p.accent_text, p.panel),
            ("warning_text/panel", p.warning_text, p.panel),
            ("warning_text/band", p.warning_text, p.band),
            ("on_accent/accent", p.on_accent, p.accent),
            ("white/rec", WHITE, p.rec),
            ("panel/text", p.panel, p.text),
        ]
    }

    #[test]
    fn every_text_pair_has_enough_contrast() {
        for (theme, palette) in [("dark", &DARK), ("light", &LIGHT)] {
            for (name, fg, bg) in pairs(palette) {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{theme} {name}: {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn the_dark_palette_is_the_one_of_the_design() {
        assert_eq!(DARK.background, Rgba::hex(0x0A121A));
        assert_eq!(DARK.accent, Rgba::hex(0x00E5A8));
    }

    #[test]
    fn rem_follows_the_scale() {
        assert_eq!(rem(3.0, 1.0), 48);
        assert_eq!(rem(3.0, 2.0), 96);
        assert_eq!(rem(1.25, 1.5), 30);
    }

    #[test]
    fn a_text_that_does_not_fit_goes_down_the_scale_until_the_smallest() {
        assert_eq!(smaller(ACTION).map(|s| s.size_px), Some(32));
        assert_eq!(smaller(SUMMARY).map(|s| s.size_px), Some(20));
        assert_eq!(smaller(DATA), None);
    }

    #[test]
    fn tokens_are_the_only_source() {
        let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let loose = fx_ui::tokens::guard::only_tokens_in(&sources, &["tokens.rs"]);
        assert!(loose.is_empty(), "a colour outside tokens.rs: {loose:?}");
    }
}
