//! The letters: the text formats of Saira Condensed and Lucide, and how wide a text is.

use std::cell::RefCell;
use std::collections::HashMap;

use dictifex_domain::draw::{Align, Font, Measure, Metrics, Weight};
use dictifex_domain::log_warn;
use windows::core::{Interface, HSTRING};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory5, IDWriteFontCollection, IDWriteTextFormat,
    IDWriteTextFormat1, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_METRICS,
    DWRITE_FONT_STRETCH_CONDENSED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS,
};

use super::failed;
use super::fonts::{Embedded, ICONS, WORDS};

/// What the words use if the program's fonts cannot be loaded (V3).
const SPARE_WORDS: &str = "Arial Narrow";

type Key = (bool, Weight, u16, Align);

pub struct Fonts {
    factory: IDWriteFactory5,
    collection: IDWriteFontCollection,
    words: String,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    /// Last, so that the formats go before what reads their files.
    _own: Option<Embedded>,
}

impl Fonts {
    pub fn new() -> Result<Self, String> {
        // SAFETY: it only takes the kind of factory.
        let factory: IDWriteFactory5 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .map_err(failed("DWriteCreateFactory"))?;
        let own = match Embedded::load(&factory) {
            Ok(own) => Some(own),
            Err(error) => {
                log_warn!("the program's fonts: {error}");
                None
            }
        };
        let (collection, words) = match &own {
            Some(own) => (own.collection.clone(), WORDS.to_string()),
            None => {
                let mut system = None;
                // SAFETY: a live factory and a place for the collection.
                unsafe { factory.GetSystemFontCollection(false, &mut system, false) }
                    .map_err(failed("GetSystemFontCollection"))?;
                let system: IDWriteFontCollection = system
                    .ok_or("no system fonts")?
                    .cast()
                    .map_err(failed("IDWriteFontCollection"))?;
                (system, SPARE_WORDS.to_string())
            }
        };
        Ok(Self {
            factory,
            collection,
            words,
            formats: RefCell::new(HashMap::new()),
            _own: own,
        })
    }

    /// The format for these letters, made once. `None` if DirectWrite refuses.
    pub fn format(&self, font: Font, align: Align, icons: bool) -> Option<IDWriteTextFormat> {
        let key = (icons, font.weight, font.size_px, align);
        if let Some(format) = self.formats.borrow().get(&key) {
            return Some(format.clone());
        }
        match self.make(font, align, icons) {
            Ok(format) => {
                self.formats.borrow_mut().insert(key, format.clone());
                Some(format)
            }
            Err(error) => {
                log_warn!("a text format: {error}");
                None
            }
        }
    }

    fn make(&self, font: Font, align: Align, icons: bool) -> Result<IDWriteTextFormat, String> {
        let weight = DWRITE_FONT_WEIGHT(i32::from(font.weight.value()));
        let (family, stretch) = if icons {
            (HSTRING::from(ICONS), DWRITE_FONT_STRETCH_NORMAL)
        } else {
            (
                HSTRING::from(self.words.as_str()),
                DWRITE_FONT_STRETCH_CONDENSED,
            )
        };
        // SAFETY: a live factory and collection; the strings live through the call.
        let format = unsafe {
            self.factory.CreateTextFormat(
                &family,
                &self.collection,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                stretch,
                f32::from(font.size_px),
                &HSTRING::from("es-ES"),
            )
        }
        .map_err(failed("CreateTextFormat"))?;
        let alignment = match align {
            Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
            Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            Align::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        // SAFETY: plain calls on the format just made.
        unsafe {
            format
                .SetTextAlignment(alignment)
                .map_err(failed("SetTextAlignment"))?;
            format
                .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
                .map_err(failed("SetParagraphAlignment"))?;
        }
        if !icons {
            set_line_spacing(&format, f32::from(font.size_px));
        }
        Ok(format)
    }

    /// The ascent, descent and capital height of the interface's letters, in pixels.
    fn face_metrics(&self, font: Font) -> Result<Metrics, String> {
        let (mut index, mut exists) = (0_u32, false.into());
        let name = HSTRING::from(self.words.as_str());
        // SAFETY: a live collection; the name lives through the call.
        unsafe {
            self.collection
                .FindFamilyName(&name, &mut index, &mut exists)
        }
        .map_err(failed("FindFamilyName"))?;
        if !exists.as_bool() {
            return Err(format!("no family {}", self.words));
        }
        // SAFETY: the index was just given by the collection.
        let family =
            unsafe { self.collection.GetFontFamily(index) }.map_err(failed("GetFontFamily"))?;
        // SAFETY: a live family and plain values.
        let found = unsafe {
            family.GetFirstMatchingFont(
                DWRITE_FONT_WEIGHT(i32::from(font.weight.value())),
                DWRITE_FONT_STRETCH_CONDENSED,
                DWRITE_FONT_STYLE_NORMAL,
            )
        }
        .map_err(failed("GetFirstMatchingFont"))?;
        // SAFETY: a live font.
        let face = unsafe { found.CreateFontFace() }.map_err(failed("CreateFontFace"))?;
        let mut units = DWRITE_FONT_METRICS::default();
        // SAFETY: a live face and a place for the metrics.
        unsafe { face.GetMetrics(&mut units) };
        let scale = f32::from(font.size_px) / f32::from(units.designUnitsPerEm.max(1));
        let pixels = |value: u16| (f32::from(value) * scale).round() as i32;
        Ok(Metrics {
            ascent: pixels(units.ascent),
            descent: pixels(units.descent),
            cap_height: pixels(units.capHeight),
        })
    }

    fn line_count(&self, text: &str, font: Font, width: i32) -> Result<u32, String> {
        Ok(self
            .text_metrics(text, font, width.max(1) as f32)?
            .lineCount)
    }

    fn text_metrics(
        &self,
        text: &str,
        font: Font,
        width: f32,
    ) -> Result<DWRITE_TEXT_METRICS, String> {
        let format = self
            .format(font, Align::Start, false)
            .ok_or_else(|| "no format".to_string())?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: a live factory and format; the layout is only read.
        let layout = unsafe {
            self.factory
                .CreateTextLayout(&wide, &format, width, 10_000.0)
        }
        .map_err(failed("CreateTextLayout"))?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a live layout and a place for the metrics.
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(failed("GetMetrics"))?;
        Ok(metrics)
    }

    fn measure_text(&self, text: &str, font: Font) -> Result<i32, String> {
        let metrics = self.text_metrics(text, font, 100_000.0)?;
        Ok(metrics.widthIncludingTrailingWhitespace.ceil() as i32)
    }
}

impl Measure for Fonts {
    fn width(&self, text: &str, font: Font) -> i32 {
        self.measure_text(text, font).unwrap_or_else(|_| {
            (text.chars().count() as f32 * f32::from(font.size_px) * 0.45) as i32
        })
    }

    fn metrics(&self, font: Font) -> Metrics {
        self.face_metrics(font).unwrap_or_else(|error| {
            log_warn!("the metrics of the font: {error}");
            let size = i32::from(font.size_px);
            Metrics {
                ascent: size,
                descent: size / 4,
                cap_height: size * 7 / 10,
            }
        })
    }

    fn wrapped_height(&self, text: &str, font: Font, width: i32, line_height: i32) -> i32 {
        let lines = self.line_count(text, font, width).unwrap_or(1);
        i32::try_from(lines).unwrap_or(1) * line_height
    }
}

/// A line is 1.15 times the size of the letters, as in the design.
fn set_line_spacing(format: &IDWriteTextFormat, size: f32) {
    let spacing = size * 1.15;
    if let Ok(format1) = format.cast::<IDWriteTextFormat1>() {
        // SAFETY: a plain call on the format just made.
        let _ = unsafe {
            format1.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, spacing, spacing * 0.8)
        };
    }
}
