//! The foot: the summary, the secondary action and the primary action (V17).

use dictifex_domain::action::Action;
use dictifex_domain::choices::footer_summary;
use dictifex_domain::model::Model;
use dictifex_domain::modes::Mode;
use dictifex_domain::texts::{edit, record};
use dictifex_domain::timecode;
use fx_ui::draw::{Align, Rect, Rgba};

use crate::focus::{order, FocusKey};
use crate::frame::Painter;
use crate::icons;
use crate::stage::foot_top;
use crate::tokens::{self, TextStyle};

/// What the foot has in each of its three places.
struct Foot {
    summary: String,
    summary_hint: String,
    secondary: Button,
    primary: Button,
}

struct Button {
    glyph: char,
    title: &'static str,
    hint: String,
    action: Option<Action>,
    /// The record icon has a red disc under its ring, the stop icon a white square (V8).
    fill: IconFill,
}

enum IconFill {
    None,
    Disc,
    Square,
}

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    let foot = content(model);
    let width = if model.panel_open {
        p.cx.size.0 - p.rem(tokens::PANEL_W)
    } else {
        p.cx.size.0
    };
    let (y, h, gap) = (foot_top(p), p.rem(tokens::FOOT_H), p.rem(0.5));
    // 23rem, 18rem and the rest; narrower, they share the width in the same proportions.
    let wide = width >= p.rem(53.0);
    let summary_w = if wide {
        p.rem(23.0)
    } else {
        (width as f32 * 0.29) as i32
    };
    let secondary_w = if wide {
        p.rem(18.0)
    } else {
        (width as f32 * 0.32) as i32
    };
    let primary_w = width - summary_w - secondary_w - 2 * gap;
    let summary = Rect::new(0, y, summary_w, h);
    let secondary = Rect::new(summary_w + gap, y, secondary_w, h);
    let primary = Rect::new(secondary.right() + gap, y, primary_w, h);
    draw_summary(p, summary, &foot, model);
    draw_button(p, secondary, &foot.secondary, false, model);
    draw_button(p, primary, &foot.primary, true, model);
}

fn content(model: &Model) -> Foot {
    match (model.mode, &model.recording) {
        (Mode::Grabar, Some(rec)) => Foot {
            summary: record::recording_take(rec.number),
            summary_hint: record::WAV_PLAIN.to_string(),
            secondary: Button {
                glyph: icons::TRASH,
                title: record::DISCARD,
                hint: record::DELETES_THIS_TAKE.to_string(),
                action: Some(Action::DiscardRecording),
                fill: IconFill::None,
            },
            primary: Button {
                glyph: icons::SQUARE,
                title: record::STOP,
                hint: record::stop_hint(&timecode::short(rec.elapsed_samples, 48_000)),
                action: Some(Action::StopRecording),
                fill: IconFill::Square,
            },
        },
        (Mode::Grabar, None) => Foot {
            summary: record::will_be_saved_as(model.next_number),
            summary_hint: record::WAV_PLAIN.to_string(),
            secondary: Button {
                glyph: icons::MIC,
                title: record::TEST_LEVEL,
                hint: record::SPEAK_A_FEW_SECONDS.to_string(),
                action: Some(Action::TestLevel),
                fill: IconFill::None,
            },
            primary: Button {
                glyph: icons::CIRCLE,
                title: record::RECORD,
                hint: record::SHORTCUT.to_string(),
                action: model.mic.as_ref().map(|_| Action::StartRecording),
                fill: IconFill::Disc,
            },
        },
        (Mode::Editar, _) => edit_foot(model),
    }
}

fn edit_foot(model: &Model) -> Foot {
    let hint = if let Some(progress) = model.processing {
        edit::calculating((progress * 100.0).round() as u32)
    } else if model.too_quiet {
        edit::TOO_QUIET.to_string()
    } else {
        edit::ORIGINAL_UNTOUCHED.to_string()
    };
    let open = model.open.is_some();
    Foot {
        summary: footer_summary(model.noise, model.echo, model.character, model.volume),
        summary_hint: hint,
        secondary: Button {
            glyph: if model.playing {
                icons::PAUSE
            } else {
                icons::HEADPHONES
            },
            title: if model.playing {
                edit::PAUSE
            } else {
                edit::LISTEN
            },
            hint: edit::LISTEN_HINT.to_string(),
            action: open.then_some(Action::TogglePlay),
            fill: IconFill::None,
        },
        primary: Button {
            glyph: icons::DOWNLOAD,
            title: edit::EXPORT,
            hint: edit::EXPORT_HINT.to_string(),
            action: open.then_some(Action::Export),
            fill: IconFill::None,
        },
    }
}

fn draw_summary(p: &mut Painter<'_>, area: Rect, foot: &Foot, model: &Model) {
    let pal = p.pal();
    p.fill(area, pal.panel);
    let pad = if area.w < p.rem(16.0) {
        p.rem(1.0)
    } else {
        p.rem(2.0)
    };
    let inner_w = area.w - 2 * pad;
    let hint_h = p.rem(1.5);
    let title_h = area.h - hint_h - p.rem(1.0);
    let title = Rect::new(area.x + pad, area.y + p.rem(0.5), inner_w, title_h);
    // Two lines are allowed; a longer summary goes down a size.
    let style = p.fit(&foot.summary, tokens::SUMMARY, 2 * inner_w - p.rem(2.0));
    p.paragraph(title, &foot.summary, style, pal.text, 2);
    let hint = Rect::new(
        area.x + pad,
        area.bottom() - hint_h - p.rem(0.5),
        inner_w,
        hint_h,
    );
    let color = if model.too_quiet && model.mode == Mode::Editar {
        pal.warning_text
    } else {
        pal.text_secondary
    };
    p.text(hint, Align::Start, &foot.summary_hint, tokens::DATA, color);
}

fn draw_button(p: &mut Painter<'_>, area: Rect, button: &Button, primary: bool, model: &Model) {
    let pal = p.pal();
    let enabled = button.action.is_some();
    let (bg, fg) = button_colors(p, button, primary, enabled, model);
    // It rises 4 px when the pointer is over it (V17).
    let lift = if enabled && p.hovered(area) {
        -p.px(4.0)
    } else {
        0
    };
    let area = area.down(lift);
    p.fill(area, bg);
    let pad = if area.w < p.rem(16.0) {
        p.rem(1.0)
    } else {
        p.rem(2.0)
    };
    let icon_size = tokens::ICON_LARGE;
    let icon_w = p.px(icon_size);
    let icon_area = Rect::new(area.x + pad, area.y, icon_w, area.h);
    icon_fill(p, icon_area, &button.fill, icon_w, primary);
    p.icon(icon_area, button.glyph, icon_size, fg);
    let text_x = icon_area.right()
        + if pad < p.rem(2.0) {
            p.rem(0.5)
        } else {
            p.rem(1.0)
        };
    let hint_color = if primary || !enabled {
        fg
    } else {
        pal.text_secondary
    };
    let words = (button, primary, fg, hint_color);
    button_words(p, area, text_x, words);
    if let Some(action) = button.action.clone() {
        p.act(area, action.clone());
        p.focusable(FocusKey::Do(action), area, (order::FOOT, 0), Some(fg));
    }
}

/// The title and the hint of a button, from `text_x` to its right edge.
fn button_words(
    p: &mut Painter<'_>,
    area: Rect,
    text_x: i32,
    (button, primary, fg, hint_color): (&Button, bool, Rgba, Rgba),
) {
    let pad = if area.w < p.rem(16.0) {
        p.rem(1.0)
    } else {
        p.rem(2.0)
    };
    let style: TextStyle = if primary {
        tokens::ACTION
    } else {
        tokens::TITLE
    };
    let w = area.right() - text_x - pad / 2;
    let style = p.fit(button.title, style, w);
    let hint_h = p.rem(1.5);
    let title_h = p.px(f32::from(style.size_px) + 8.0);
    let block = title_h + hint_h;
    let top = area.y + (area.h - block) / 2;
    p.text(
        Rect::new(text_x, top, w, title_h),
        Align::Start,
        button.title,
        style,
        fg,
    );
    p.text(
        Rect::new(text_x, top + title_h, w, hint_h),
        Align::Start,
        &button.hint,
        tokens::DATA,
        hint_color,
    );
}

fn button_colors(
    p: &Painter<'_>,
    button: &Button,
    primary: bool,
    enabled: bool,
    model: &Model,
) -> (Rgba, Rgba) {
    let pal = p.pal();
    if !enabled {
        return (pal.panel2, pal.text_secondary);
    }
    if !primary {
        return (pal.panel, pal.text);
    }
    if model.recording.is_some() && matches!(button.fill, IconFill::Square) {
        return (pal.rec, tokens::WHITE);
    }
    (pal.accent, pal.on_accent)
}

/// The fills under the ring and the square of the icons (V8).
fn icon_fill(p: &mut Painter<'_>, icon: Rect, fill: &IconFill, size: i32, primary: bool) {
    let _ = primary;
    let side = |fraction: f32| (size as f32 * fraction).round() as i32;
    let cx = icon.x + icon.w / 2;
    let cy = icon.y + icon.h / 2;
    match fill {
        IconFill::None => {}
        IconFill::Disc => {
            let d = side(20.0 / 24.0);
            p.frame
                .list
                .disc(Rect::new(cx - d / 2, cy - d / 2, d, d), p.pal().rec);
        }
        IconFill::Square => {
            let d = side(18.0 / 24.0);
            p.fill(Rect::new(cx - d / 2, cy - d / 2, d, d), tokens::WHITE);
        }
    }
}
