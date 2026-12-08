//! The foot: the summary, the secondary action and the primary action (V17).

use dictifex_domain::action::Action;
use dictifex_domain::choices::footer_summary;
use dictifex_domain::model::Model;
use dictifex_domain::modes::Mode;
use dictifex_domain::texts::{edit, record};
use dictifex_domain::timecode;
use fx_ui::arena::{ActionIcon, ButtonSize, PrimaryAction, SecondaryButton, State};
use fx_ui::draw::{Align, Rect};

use crate::focus::{order, state_of, FocusKey};
use crate::frame::{Painter, Target};
use crate::icons;
use crate::stage::foot_top;
use crate::tokens;

/// What the foot has in each of its three places.
struct Foot {
    summary: String,
    summary_hint: String,
    secondary: Button,
    primary: Button,
}

struct Button {
    icon: ActionIcon,
    title: &'static str,
    hint: String,
    action: Option<Action>,
}

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    // The settings have no foot: nothing is recorded or exported from there.
    if model.mode == Mode::Ajustes {
        return;
    }
    let mut foot = content(model);
    let width = if model.panel_open {
        p.cx.size.0 - p.rem(tokens::PANEL_W)
    } else {
        p.cx.size.0
    };
    let (y, h, gap) = (foot_top(p), p.rem(tokens::FOOT_H), p.rem(0.5));
    let (summary_w, secondary_w) = places(p, &mut foot, width);
    let primary_w = width - summary_w - secondary_w - 2 * gap;
    let summary = Rect::new(0, y, summary_w, h);
    let secondary = Rect::new(summary_w + gap, y, secondary_w, h);
    let primary = Rect::new(secondary.right() + gap, y, primary_w, h);
    draw_summary(p, summary, &foot, model);
    draw_secondary(p, secondary, &foot.secondary);
    draw_primary(p, primary, &foot.primary);
}

/// The widths of the summary and of the secondary button; the primary one has the rest. When a
/// title would not fit next to its icon (the kit cuts it), the buttons lose their icons and the
/// summary gives them the width they need.
fn places(p: &Painter<'_>, foot: &mut Foot, width: i32) -> (i32, i32) {
    let gaps = 2 * p.rem(0.5);
    // 23rem, 18rem and the rest; narrower, they share the width in the same proportions.
    let (summary, secondary) = if width >= p.rem(53.0) {
        (p.rem(23.0), p.rem(18.0))
    } else {
        ((width as f32 * 0.29) as i32, (width as f32 * 0.32) as i32)
    };
    // The padding of the kit's buttons, and what its large icon takes with its space.
    let (pad, icon) = (p.rem(4.0), p.rem(3.0));
    let words = |button: &Button, style| {
        p.width(button.title, style)
            .max(p.width(&button.hint, tokens::DATA))
    };
    let second = words(&foot.secondary, tokens::TITLE) + pad;
    let first = words(&foot.primary, tokens::ACTION) + pad;
    if secondary >= second + icon && width - summary - secondary - gaps >= first + icon {
        return (summary, secondary);
    }
    foot.secondary.icon = ActionIcon::None;
    foot.primary.icon = ActionIcon::None;
    ((width - second - first - gaps).min(summary), second)
}

fn content(model: &Model) -> Foot {
    match (model.mode, &model.recording) {
        (Mode::Grabar, Some(rec)) => Foot {
            summary: record::recording_take(model.lang, rec.number),
            summary_hint: record::WAV_PLAIN.get(model.lang).to_string(),
            secondary: Button {
                icon: ActionIcon::Glyph(icons::TRASH),
                title: record::DISCARD.get(model.lang),
                hint: record::DELETES_THIS_TAKE.get(model.lang).to_string(),
                action: Some(Action::DiscardRecording),
            },
            primary: Button {
                icon: ActionIcon::Record,
                title: record::STOP.get(model.lang),
                hint: record::stop_hint(&timecode::short(rec.elapsed_samples, 48_000)),
                action: Some(Action::StopRecording),
            },
        },
        (Mode::Grabar, None) => Foot {
            summary: record::will_be_saved_as(model.lang, model.next_number),
            summary_hint: record::WAV_PLAIN.get(model.lang).to_string(),
            secondary: Button {
                icon: ActionIcon::Glyph(icons::MIC),
                title: record::TEST_LEVEL.get(model.lang),
                hint: record::SPEAK_A_FEW_SECONDS.get(model.lang).to_string(),
                action: Some(Action::TestLevel),
            },
            primary: Button {
                icon: ActionIcon::Record,
                title: record::RECORD.get(model.lang),
                hint: record::SHORTCUT.get(model.lang).to_string(),
                action: model.mic.as_ref().map(|_| Action::StartRecording),
            },
        },
        (Mode::Editar | Mode::Ajustes, _) => edit_foot(model),
    }
}

fn edit_foot(model: &Model) -> Foot {
    let hint = if let Some(progress) = model.processing {
        edit::calculating(model.lang, (progress * 100.0).round() as u32)
    } else if model.too_quiet {
        edit::TOO_QUIET.get(model.lang).to_string()
    } else {
        edit::ORIGINAL_UNTOUCHED.get(model.lang).to_string()
    };
    let open = model.open.is_some();
    Foot {
        summary: footer_summary(
            model.lang,
            model.noise,
            model.echo,
            model.character,
            model.volume,
        ),
        summary_hint: hint,
        secondary: Button {
            icon: ActionIcon::Glyph(if model.playing {
                icons::PAUSE
            } else {
                icons::HEADPHONES
            }),
            title: if model.playing {
                edit::PAUSE.get(model.lang)
            } else {
                edit::LISTEN.get(model.lang)
            },
            hint: edit::LISTEN_HINT.get(model.lang).to_string(),
            action: open.then_some(Action::TogglePlay),
        },
        primary: Button {
            icon: ActionIcon::Glyph(icons::DOWNLOAD),
            title: edit::EXPORT.get(model.lang),
            hint: edit::EXPORT_HINT.get(model.lang).to_string(),
            action: open.then_some(Action::Export),
        },
    }
}

fn draw_summary(p: &mut Painter<'_>, area: Rect, foot: &Foot, model: &Model) {
    let pal = p.pal();
    p.fill(area, pal.panel);
    let pad = if area.w < p.rem(11.0) {
        p.rem(0.5)
    } else if area.w < p.rem(16.0) {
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

/// The state of a footer button, and its place for the keyboard when it does something.
fn footer_state(p: &mut Painter<'_>, area: Rect, button: &Button) -> State {
    let Some(action) = button.action.clone() else {
        return State::DISABLED;
    };
    let key = FocusKey::Do(action);
    let state = state_of(p.cx, &key, area, true);
    p.focusable(key, area, (order::FOOT, 0), None);
    state
}

/// What a click on the button does.
fn target(button: &Button) -> Target {
    button.action.clone().map_or(Target::Nothing, Target::Do)
}

fn draw_secondary(p: &mut Painter<'_>, area: Rect, button: &Button) {
    let state = footer_state(p, area, button);
    let kit = SecondaryButton {
        title: button.title,
        hint: Some(&button.hint),
        icon: match button.icon {
            ActionIcon::Glyph(glyph) => Some(glyph),
            ActionIcon::None | ActionIcon::Record => None,
        },
        size: ButtonSize::Large,
        target: target(button),
    };
    let theme = p.theme();
    kit.draw(&mut p.frame, p.cx.measure, &theme, area, state);
}

fn draw_primary(p: &mut Painter<'_>, area: Rect, button: &Button) {
    let state = footer_state(p, area, button);
    let kit = PrimaryAction {
        title: button.title,
        hint: Some(&button.hint),
        icon: button.icon,
        recording: button.action == Some(Action::StopRecording),
        target: target(button),
    };
    let theme = p.theme();
    kit.draw(&mut p.frame, p.cx.measure, &theme, area, state);
}
