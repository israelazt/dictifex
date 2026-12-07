//! The only place with a colour, a measure or a size of letter (V1): the palettes, the scale and
//! the text styles.

use dictifex_domain::draw::{Font, Rgb, Weight};

/// One field per token. All colours are opaque (V2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub fondo: Rgb,
    pub panel: Rgb,
    pub panel2: Rgb,
    pub banda: Rgb,
    pub texto: Rgb,
    pub texto_sec: Rgb,
    pub acento_texto: Rgb,
    pub borde: Rgb,
    pub alerta_texto: Rgb,
    pub onda_apagada: Rgb,
}

const fn hex(value: u32) -> Rgb {
    Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

pub const DARK: Palette = Palette {
    fondo: hex(0x0A121A),
    panel: hex(0x142230),
    panel2: hex(0x22364A),
    banda: hex(0x3A2C1A),
    texto: hex(0xF2F8FB),
    texto_sec: hex(0xA3B4C0),
    acento_texto: hex(0x00E5A8),
    borde: hex(0x7C90A0),
    alerta_texto: hex(0xFFB45C),
    onda_apagada: hex(0x5E7385),
};

pub const LIGHT: Palette = Palette {
    fondo: hex(0xD5E0E6),
    panel: hex(0xFFFFFF),
    panel2: hex(0xE6EDF1),
    banda: hex(0xFFE8CC),
    texto: hex(0x0D1A24),
    texto_sec: hex(0x465663),
    acento_texto: hex(0x00583F),
    borde: hex(0x5C6E7B),
    alerta_texto: hex(0x8A3B00),
    onda_apagada: hex(0x8FA2AF),
};

/// The colours that are the same in both themes.
pub const ACENTO: Rgb = hex(0x00E5A8);
pub const TINTA_ACENTO: Rgb = hex(0x04231A);
pub const GRABAR: Rgb = hex(0xC9302A);
pub const ONDA_GRABANDO: Rgb = hex(0xF0473C);
pub const MEDIDOR_MEDIO: Rgb = hex(0xFFB45C);
pub const BLANCO: Rgb = hex(0xFFFFFF);

/// Logical pixels in a rem.
pub const REM_PX: f32 = 16.0;

/// Rem to physical pixels for a screen scale.
pub fn rem(amount: f32, scale: f32) -> i32 {
    (amount * REM_PX * scale).round() as i32
}

/// Logical pixels to physical.
pub fn px(amount: f32, scale: f32) -> i32 {
    (amount * scale).round().max(1.0) as i32
}

pub const STROKE_BAR: f32 = 4.0;
pub const STROKE_LINE: f32 = 2.0;
/// How far inside a control the focus ring is drawn.
pub const FOCUS_INSET: f32 = 6.0;
pub const ICON: f32 = 24.0;
pub const ICON_FOOT: f32 = 32.0;

pub const HEADER_H: f32 = 4.0;
pub const RIGHT_PIECE_H: f32 = 3.0;
pub const CONTROL_H: f32 = 3.0;
pub const FOOT_H: f32 = 6.0;
pub const PANEL_W: f32 = 22.0;
pub const OUTER: f32 = 2.0;
pub const WAVE_MIN_H: f32 = 6.0;
pub const RULER_H: f32 = 2.0;
pub const LISTEN_BTN_W: f32 = 9.0;
pub const MIC_MIN_W: f32 = 16.0;
pub const METER_STATUS_W: f32 = 12.0;
pub const METER_SEG_H: f32 = 2.0;
/// The row of the input volume under the meter.
pub const LEVEL_ROW_H: f32 = 3.0;
pub const TOAST_TOP: f32 = 6.0;
pub const CARD_H: f32 = 7.0;
/// The height of a card when the window is low.
pub const CARD_COMPACT_H: f32 = 5.5;
/// The height of the wave that the cards leave before they go compact.
pub const WAVE_ROOMY_H: f32 = 12.0;
pub const ROW_H: f32 = 5.25;
pub const WINDOW_BTN_W: f32 = 3.5;

/// A text style: size in rem and weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size_rem: f32,
    pub weight: Weight,
    pub upper: bool,
}

impl TextStyle {
    pub fn font(self, scale: f32) -> Font {
        Font {
            size_px: rem(self.size_rem, scale).max(1) as u32,
            weight: self.weight,
        }
    }

    /// The next size down of the scale, for text that does not fit; `None` at the smallest.
    pub fn smaller(self) -> Option<Self> {
        const SIZES: [f32; 5] = [3.0, 2.0, 1.5, 1.25, 1.0];
        let next = SIZES.iter().position(|s| *s <= self.size_rem + 0.001)? + 1;
        SIZES.get(next).map(|size_rem| Self {
            size_rem: *size_rem,
            ..self
        })
    }

    /// The text as the style writes it.
    pub fn apply(self, text: &str) -> String {
        if self.upper {
            text.to_uppercase()
        } else {
            text.to_string()
        }
    }
}

const fn style(size_rem: f32, weight: Weight, upper: bool) -> TextStyle {
    TextStyle {
        size_rem,
        weight,
        upper,
    }
}

pub const TITLE: TextStyle = style(3.0, Weight::ExtraBold, true);
pub const FOOT_PRIMARY: TextStyle = style(3.0, Weight::ExtraBold, true);
pub const HEADING: TextStyle = style(2.0, Weight::ExtraBold, true);
pub const TOAST: TextStyle = style(2.0, Weight::ExtraBold, false);
pub const SUMMARY: TextStyle = style(1.5, Weight::ExtraBold, false);
pub const APP_NAME: TextStyle = style(1.5, Weight::ExtraBold, true);
pub const BODY: TextStyle = style(1.25, Weight::SemiBold, false);
pub const BODY_STRONG: TextStyle = style(1.25, Weight::ExtraBold, false);
pub const SMALL: TextStyle = style(1.0, Weight::SemiBold, false);

/// The relative luminance of a colour (WCAG).
pub fn luminance(color: Rgb) -> f64 {
    let channel = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.0) + 0.7152 * channel(color.1) + 0.0722 * channel(color.2)
}

/// The WCAG contrast ratio of two colours.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(p: &Palette) -> Vec<(&'static str, Rgb, Rgb)> {
        vec![
            ("texto/fondo", p.texto, p.fondo),
            ("texto/panel", p.texto, p.panel),
            ("texto/panel2", p.texto, p.panel2),
            ("texto_sec/fondo", p.texto_sec, p.fondo),
            ("texto_sec/panel", p.texto_sec, p.panel),
            ("texto_sec/panel2", p.texto_sec, p.panel2),
            ("acento_texto/panel", p.acento_texto, p.panel),
            ("alerta_texto/panel", p.alerta_texto, p.panel),
            ("alerta_texto/banda", p.alerta_texto, p.banda),
            ("tinta/acento", TINTA_ACENTO, ACENTO),
            ("blanco/grabar", BLANCO, GRABAR),
            ("panel/texto", p.panel, p.texto),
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
        assert_eq!(DARK.fondo, Rgb(0x0A, 0x12, 0x1A));
        assert_eq!(ACENTO, Rgb(0x00, 0xE5, 0xA8));
    }

    #[test]
    fn rem_follows_the_scale() {
        assert_eq!(rem(3.0, 1.0), 48);
        assert_eq!(rem(3.0, 2.0), 96);
        assert_eq!(rem(1.25, 1.5), 30);
    }

    #[test]
    fn upper_case_styles_write_in_capitals() {
        assert_eq!(TITLE.apply("Toma 3"), "TOMA 3");
        assert_eq!(BODY.apply("Toma 3"), "Toma 3");
    }
}
