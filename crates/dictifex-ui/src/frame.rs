//! The frame: what is drawn and what can be clicked, built from the model.

use std::ops::Deref;

use dictifex_domain::action::Action;
use dictifex_domain::model::Model;
use fx_ui::arena::WindowButton;
use fx_ui::draw::{hit_at, Align, Frame, Measure, Rect, Rgba, TextRun};
use fx_ui::tokens::Mode as ThemeMode;

use crate::focus::{draw_ring, FocusKey, Focusable};
use crate::tokens::{self, DictifexPalette, Palette, TextStyle, Theme};

/// What a click on a place does.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Do(Action),
    /// A click on the waveform: the head goes to that sample.
    Seek {
        area: Rect,
        total: usize,
    },
    ToggleMicList,
    /// The input volume slider: the volume follows the pointer along `track`.
    Level {
        track: Rect,
    },
    /// The bar of the window: it is dragged from here.
    DragWindow,
    Window(WindowButton),
    /// Empty space of the interface that does nothing.
    Nothing,
}

/// What the window remembers about the interface that is not the model.
#[derive(Debug, Clone, Default)]
pub struct UiState {
    pub mic_list_open: bool,
    /// The name being typed in the takes panel.
    pub rename_text: String,
    /// The pointer, in physical pixels.
    pub pointer: Option<(i32, i32)>,
    pub maximized: bool,
    /// How far the main column is scrolled, in physical pixels (V7).
    pub scroll_px: i32,
    /// The control the keyboard is on, and whether to show it (only after a key, V18).
    pub focus: Option<FocusKey>,
    pub focus_visible: bool,
}

/// What the view needs besides the model.
pub struct Ctx<'a> {
    /// The size of the window in physical pixels.
    pub size: (i32, i32),
    pub scale: f32,
    pub palette: &'a Palette,
    pub own: &'a DictifexPalette,
    pub measure: &'a dyn Measure,
    pub ui: &'a UiState,
}

/// One frame of the interface: what the kit's frame holds, and what Dictifex adds to it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub frame: Frame<Target>,
    /// How far the main column can scroll: 0 when everything fits.
    pub scroll_max: i32,
    /// The controls the keyboard reaches.
    pub focusables: Vec<Focusable>,
    /// The top and the bottom of the main column, where a focused control must be seen.
    pub column: (i32, i32),
}

impl Deref for View {
    type Target = Frame<Target>;

    fn deref(&self) -> &Frame<Target> {
        &self.frame
    }
}

impl View {
    /// What a click at (`x`, `y`) does: the last place drawn there wins.
    pub fn target_at(&self, x: i32, y: i32) -> Option<Target> {
        hit_at(&self.frame.hits, x, y)
    }

    /// Whether the pointer is over something that does something (a hand, not an arrow).
    pub fn is_clickable_at(&self, x: i32, y: i32) -> bool {
        !matches!(
            self.target_at(x, y),
            None | Some(Target::Nothing | Target::DragWindow)
        )
    }
}

/// The volume, 0.0 to 1.0, that a pointer at `x` means on a slider whose line is `track`.
pub fn slider_level(track: Rect, x: i32) -> f32 {
    ((x - track.x) as f32 / track.w.max(1) as f32).clamp(0.0, 1.0)
}

/// The sample a click on a waveform means.
pub fn seek_sample(area: Rect, total: usize, x: i32) -> usize {
    if area.w <= 0 {
        return 0;
    }
    let fraction = f64::from((x - area.x).clamp(0, area.w)) / f64::from(area.w);
    ((fraction * total as f64) as usize).min(total)
}

/// Draws and records the places of one frame.
pub(crate) struct Painter<'a> {
    pub cx: &'a Ctx<'a>,
    pub frame: Frame<Target>,
    pub scroll_max: i32,
    pub focusables: Vec<Focusable>,
}

impl<'a> Painter<'a> {
    fn new(cx: &'a Ctx<'a>) -> Self {
        Self {
            cx,
            frame: Frame::default(),
            scroll_max: 0,
            focusables: Vec::new(),
        }
    }

    pub fn pal(&self) -> &'a Palette {
        self.cx.palette
    }

    pub fn own(&self) -> &'a DictifexPalette {
        self.cx.own
    }

    pub fn rem(&self, amount: f32) -> i32 {
        tokens::rem(amount, self.cx.scale)
    }

    pub fn px(&self, amount: f32) -> i32 {
        tokens::px(amount, self.cx.scale)
    }

    pub fn hovered(&self, area: Rect) -> bool {
        self.cx.ui.pointer.is_some_and(|(x, y)| area.contains(x, y))
    }

    pub fn fill(&mut self, area: Rect, color: Rgba) {
        self.frame.list.fill(area, color);
    }

    pub fn text(&mut self, area: Rect, align: Align, text: &str, style: TextStyle, color: Rgba) {
        let run = TextRun {
            align,
            ..TextRun::new(style.font(self.cx.scale), color)
        };
        if style.upper {
            self.frame.list.text_upper(area, text, run);
        } else {
            self.frame.list.text(area, text, run);
        }
    }

    /// A text of up to `max` lines, broken at words.
    pub fn paragraph(&mut self, area: Rect, text: &str, style: TextStyle, color: Rgba, max: u8) {
        let line = style.line_height(self.cx.scale) as u16;
        let run = TextRun::new(style.font(self.cx.scale), color).wrap(line, max);
        self.frame.list.text(area, text, run);
    }

    /// How many lines of `style` fit in `height`, one at least.
    pub fn lines_in(&self, height: i32, style: TextStyle) -> u8 {
        (height / style.line_height(self.cx.scale).max(1)).clamp(1, 8) as u8
    }

    pub fn width(&self, text: &str, style: TextStyle) -> i32 {
        let font = style.font(self.cx.scale);
        if style.upper {
            self.cx.measure.width(&text.to_uppercase(), font)
        } else {
            self.cx.measure.width(text, font)
        }
    }

    /// The biggest style, from `style` down the scale, with which `text` fits in `width`.
    pub fn fit(&self, text: &str, style: TextStyle, width: i32) -> TextStyle {
        let mut style = style;
        while self.width(text, style) > width {
            match tokens::smaller(style) {
                Some(next) => style = next,
                None => break,
            }
        }
        style
    }

    pub fn icon(&mut self, area: Rect, glyph: char, logical_px: f32, color: Rgba) {
        let size = tokens::px(logical_px, self.cx.scale) as u16;
        self.frame.list.icon(area, glyph, size, color);
    }

    pub fn hit(&mut self, area: Rect, target: Target) {
        self.frame.hit(area, target);
    }

    /// The style of the kit's components for this frame.
    pub fn theme(&self) -> Theme {
        let mode = if *self.cx.palette == tokens::LIGHT {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Theme {
            mode,
            palette: *self.cx.palette,
            scale: self.cx.scale,
            reduced_motion: false,
        }
    }

    /// A control the keyboard can reach.
    pub fn focusable(&mut self, key: FocusKey, area: Rect, place: (u8, u8), ring: Rgba) {
        self.focusables.push(Focusable {
            key,
            area,
            order: place.0,
            group: place.1,
            ring,
        });
    }

    pub fn act(&mut self, area: Rect, action: Action) {
        self.hit(area, Target::Do(action));
    }

    /// A rectangle with a 2 px outline inside it (V5).
    pub fn outline(&mut self, area: Rect, color: Rgba) {
        let thickness = self.px(tokens::STROKE_FIELD);
        self.frame.list.outline(area, thickness, color);
    }
}

/// The whole interface for this model.
pub fn view(model: &Model, cx: &Ctx<'_>) -> View {
    let mut p = Painter::new(cx);
    let (w, h) = cx.size;
    p.fill(Rect::new(0, 0, w, h), cx.palette.background);
    let header_h = p.rem(tokens::HEADER_H);
    p.hit(Rect::new(0, 0, w, header_h), Target::DragWindow);
    crate::stage::draw(&mut p, model);
    crate::panel::draw(&mut p, model);
    crate::footer::draw(&mut p, model);
    crate::header::draw(&mut p, model);
    crate::stage::draw_mic_list(&mut p, model);
    crate::toast::draw(&mut p, model);
    let column = (header_h, crate::stage::foot_top(&p) - p.rem(1.0));
    if let (true, Some(key)) = (cx.ui.focus_visible, &cx.ui.focus) {
        let seen = |f: &Focusable| {
            !crate::focus::order::in_column(f.order)
                || (f.area.y >= column.0 && f.area.bottom() <= column.1)
        };
        if let Some(item) = p
            .focusables
            .iter()
            .find(|f| &f.key == key && seen(f))
            .cloned()
        {
            draw_ring(&mut p, &item);
        }
    }
    View {
        frame: p.frame,
        scroll_max: p.scroll_max,
        focusables: p.focusables,
        column,
    }
}

/// The region of the window the main column uses: from the left edge to the takes panel.
pub(crate) fn main_width(p: &Painter<'_>, model: &Model) -> i32 {
    if model.panel_open {
        p.cx.size.0 - p.rem(tokens::PANEL_W)
    } else {
        p.cx.size.0
    }
}
