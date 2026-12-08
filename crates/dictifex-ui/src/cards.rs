//! The four tool cards of the edit mode: "Quitar ruido", "Quitar eco", "Carácter de voz" and
//! "Volumen".

use dictifex_domain::action::Action;
use dictifex_domain::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use dictifex_domain::model::Model;
use dictifex_domain::texts::edit;
use dictifex_domain::timecode;
use fx_ui::draw::{Align, Rect, Rgba};

use crate::focus::{order, FocusKey};
use crate::frame::Painter;
use crate::tokens::{self};

/// One option of a group.
pub(crate) struct Choice {
    pub label: &'static str,
    pub selected: bool,
    pub enabled: bool,
    pub action: Action,
}

/// The width the buttons of a group take with `side` rem of air on each side of their text.
fn group_width(p: &Painter<'_>, side: f32, choices: &[Choice]) -> i32 {
    choices
        .iter()
        .map(|c| p.width(c.label, tokens::BODY_STRONG) + 2 * p.rem(side))
        .sum()
}

/// Option buttons side by side, ending at `right`, of the height of a control; each as wide as its
/// text plus `side` rem on each side (or a fixed width). `look` is that fixed width, `side` and
/// the place of the group in the order of `Tab`. Returns the area they take.
pub(crate) fn option_group(
    p: &mut Painter<'_>,
    right: i32,
    y: i32,
    look: (Option<i32>, f32, (u8, u8)),
    choices: Vec<Choice>,
) -> Rect {
    let (fixed, side, place) = look;
    let pal = p.pal();
    let h = p.rem(tokens::CONTROL_H);
    let widths: Vec<i32> = choices
        .iter()
        .map(|c| fixed.unwrap_or_else(|| p.width(c.label, tokens::BODY_STRONG) + 2 * p.rem(side)))
        .collect();
    let total: i32 = widths.iter().sum();
    let mut x = right - total;
    let group = Rect::new(x, y, total, h);
    for (choice, width) in choices.into_iter().zip(widths) {
        let cell = Rect::new(x, y, width, h);
        let (bg, fg, style): (Rgba, Rgba, _) = match (choice.selected, choice.enabled) {
            (true, _) => (pal.accent, pal.on_accent, tokens::BODY_STRONG),
            (false, true) => (pal.panel2, pal.text, tokens::BODY),
            (false, false) => (pal.panel2, pal.text_secondary, tokens::BODY),
        };
        let bg = if !choice.selected && choice.enabled && p.hovered(cell) {
            pal.panel2.mix(pal.text, 0.9)
        } else {
            bg
        };
        p.fill(cell, bg);
        p.text(cell, Align::Center, choice.label, style, fg);
        if choice.enabled {
            p.focusable(FocusKey::Do(choice.action.clone()), cell, place, Some(fg));
        }
        if choice.enabled && !choice.selected {
            p.act(cell, choice.action);
        }
        x += width;
    }
    group
}

pub(crate) fn draw_noise(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices = NoiseChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(),
            selected: model.noise == choice,
            enabled: choice == NoiseChoice::No || model.noise_available,
            action: Action::SetNoise(choice),
        })
        .collect();
    title_and_options(p, card, edit::REMOVE_NOISE, order::NOISE, choices);
    let (text, color) = noise_explanation(p, model);
    explanation(p, card, &text, color);
}

pub(crate) fn draw_echo(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices = EchoChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(),
            selected: model.echo == choice,
            enabled: true,
            action: Action::SetEcho(choice),
        })
        .collect();
    title_and_options(p, card, edit::REMOVE_ECHO, order::ECHO, choices);
    let text = if model.echo.removes_echo() {
        edit::ECHO_EXPLAINED
    } else {
        edit::ECHO_OFF_EXPLAINED
    };
    explanation(p, card, text, pal.text_secondary);
}

fn noise_explanation(p: &Painter<'_>, model: &Model) -> (String, Rgba) {
    let pal = p.pal();
    if !model.noise_available {
        return (edit::NO_SILENCE.to_string(), pal.warning_text);
    }
    if model.noise == NoiseChoice::No {
        return (edit::NOISE_OFF_EXPLAINED.to_string(), pal.text_secondary);
    }
    // What was done, in numbers, once there is a result (and not while it is recalculated).
    let distance = model
        .open
        .as_ref()
        .and_then(|open| open.noise_distance)
        .filter(|_| model.processing.is_none());
    if let Some(distance) = distance {
        let text = edit::noise_distance(distance.after_db, distance.before_db);
        return (text, pal.text_secondary);
    }
    let rate = model.open.as_ref().map_or(48_000, |open| open.rate);
    let interval = model.noise_range.map_or_else(String::new, |range| {
        timecode::interval(range.start as u64, range.end as u64, rate)
    });
    (edit::noise_explained(&interval), pal.text_secondary)
}

pub(crate) fn draw_character(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices = CharacterChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(),
            selected: model.character == choice,
            enabled: true,
            action: Action::SetCharacter(choice),
        })
        .collect();
    title_and_options(p, card, edit::CHARACTER, order::CHARACTER, choices);
    explanation(p, card, model.character.explanation(), pal.text_secondary);
}

pub(crate) fn draw_volume(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices = VolumeChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(),
            selected: model.volume == choice,
            enabled: true,
            action: Action::SetVolume(choice),
        })
        .collect();
    title_and_options(p, card, edit::VOLUME, order::VOLUME, choices);
    explanation(p, card, model.volume.explanation(), pal.text_secondary);
}

/// The heading and the options of a card, side by side; if they do not fit, the options lose
/// air, and then the heading goes down a size.
fn title_and_options(
    p: &mut Painter<'_>,
    card: Rect,
    title: &str,
    place: u8,
    choices: Vec<Choice>,
) {
    let pal = p.pal();
    let pad = p.rem(2.0);
    let room = card.w - 2 * pad - p.rem(1.0);
    let side = if p.width(title, tokens::TITLE) + group_width(p, 2.0, &choices) <= room {
        2.0
    } else {
        1.0
    };
    let group = group_width(p, side, &choices);
    let style = p.fit(title, tokens::TITLE, room - group);
    let area = Rect::new(
        card.x + pad,
        top(p, card),
        room - group,
        p.rem(tokens::CONTROL_H),
    );
    p.text(area, Align::Start, title, style, pal.text);
    let look = (None, side, (place, place));
    option_group(p, card.right() - pad, top(p, card), look, choices);
}

/// A card that is short (the window is low) uses less air above and between its lines.
fn compact(p: &Painter<'_>, card: Rect) -> bool {
    card.h < p.rem(6.5)
}

/// Where the first line of a card starts.
fn top(p: &Painter<'_>, card: Rect) -> i32 {
    card.y
        + if compact(p, card) {
            p.rem(0.5)
        } else {
            p.rem(1.0)
        }
}

fn explanation(p: &mut Painter<'_>, card: Rect, text: &str, color: Rgba) {
    let pad = p.rem(2.0);
    let y =
        top(p, card) + p.rem(tokens::CONTROL_H) + if compact(p, card) { 0 } else { p.rem(0.25) };
    let area = Rect::new(
        card.x + pad,
        y,
        card.w - 2 * pad,
        card.bottom() - y - p.rem(0.5),
    );
    let lines = p.lines_in(area.h, tokens::DATA);
    p.paragraph(area, text, tokens::DATA, color, lines);
}
