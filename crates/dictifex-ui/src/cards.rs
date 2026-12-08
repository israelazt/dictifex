//! The four tool cards of the edit mode: "Quitar ruido", "Quitar eco", "Carácter de voz" and
//! "Volumen".

use dictifex_domain::action::Action;
use dictifex_domain::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use dictifex_domain::model::Model;
use dictifex_domain::texts::edit;
use dictifex_domain::timecode;
use fx_ui::arena::{self, Pointed, SegmentedControl};
use fx_ui::draw::{Align, Rect, Rgba};

use crate::focus::{order, state_of, FocusKey};
use crate::frame::{Painter, Target};
use crate::tokens;

/// One option of a group.
pub(crate) struct Choice {
    pub label: &'static str,
    pub selected: bool,
    pub enabled: bool,
    pub action: Action,
}

/// How a group of options looks and where the keyboard finds it.
pub(crate) struct Group<'a> {
    pub name: &'a str,
    /// Less air around each label, for a narrow window (V7).
    pub dense: bool,
    /// Its place in the order of `Tab` and the group `←` and `→` move within.
    pub place: (u8, u8),
}

/// The options as the kit takes them. The chosen one is not a place to click again.
fn kit_choices(choices: &[Choice]) -> Vec<arena::Choice<'static, Target>> {
    choices
        .iter()
        .map(|c| arena::Choice {
            label: c.label,
            target: Target::Do(c.action.clone()),
            enabled: c.enabled && !c.selected,
        })
        .collect()
}

fn width_of(p: &Painter<'_>, options: &[arena::Choice<'_, Target>], dense: bool) -> i32 {
    let control = SegmentedControl {
        name: "",
        options,
        selected: 0,
        dense,
    };
    control.width(p.cx.measure, &p.theme())
}

/// The kit's segmented control, ending at `right`, of the height of a control. Returns the area
/// it takes.
pub(crate) fn option_group(
    p: &mut Painter<'_>,
    (right, y): (i32, i32),
    group: &Group<'_>,
    choices: &[Choice],
) -> Rect {
    let options = kit_choices(choices);
    let total = width_of(p, &options, group.dense);
    let area = Rect::new(right - total, y, total, p.rem(tokens::CONTROL_H));
    let mut x = area.x;
    let mut on = Pointed::default();
    for (i, choice) in choices.iter().enumerate() {
        let w = width_of(p, &options[i..=i], group.dense);
        let cell = Rect::new(x, y, w, area.h);
        let key = FocusKey::Do(choice.action.clone());
        let state = state_of(p.cx, &key, cell, choice.enabled);
        if state.hover {
            on.hover = Some(i);
        }
        if state.focused {
            on.focus = Some(i);
        }
        if choice.enabled {
            p.focusable(key, cell, group.place, None);
        }
        x += w;
    }
    let control = SegmentedControl {
        name: group.name,
        options: &options,
        selected: choices.iter().position(|c| c.selected).unwrap_or(0),
        dense: group.dense,
    };
    let theme = p.theme();
    control.draw(&mut p.frame, p.cx.measure, &theme, area, on);
    area
}

pub(crate) fn draw_noise(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices: Vec<Choice> = NoiseChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(p.lang),
            selected: model.noise == choice,
            enabled: choice == NoiseChoice::No || model.noise_available,
            action: Action::SetNoise(choice),
        })
        .collect();
    title_and_options(
        p,
        card,
        edit::REMOVE_NOISE.get(p.lang),
        order::NOISE,
        &choices,
    );
    let (text, color) = noise_explanation(p, model);
    explanation(p, card, &text, color);
}

pub(crate) fn draw_echo(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices: Vec<Choice> = EchoChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(p.lang),
            selected: model.echo == choice,
            enabled: true,
            action: Action::SetEcho(choice),
        })
        .collect();
    title_and_options(
        p,
        card,
        edit::REMOVE_ECHO.get(p.lang),
        order::ECHO,
        &choices,
    );
    let text = if model.echo.removes_echo() {
        edit::ECHO_EXPLAINED.get(p.lang)
    } else {
        edit::ECHO_OFF_EXPLAINED.get(p.lang)
    };
    explanation(p, card, text, pal.text_secondary);
}

fn noise_explanation(p: &Painter<'_>, model: &Model) -> (String, Rgba) {
    let pal = p.pal();
    if !model.noise_available {
        return (edit::NO_SILENCE.get(p.lang).to_string(), pal.warning_text);
    }
    if model.noise == NoiseChoice::No {
        return (
            edit::NOISE_OFF_EXPLAINED.get(p.lang).to_string(),
            pal.text_secondary,
        );
    }
    // What was done, in numbers, once there is a result (and not while it is recalculated).
    let distance = model
        .open
        .as_ref()
        .and_then(|open| open.noise_distance)
        .filter(|_| model.processing.is_none());
    if let Some(distance) = distance {
        let text = edit::noise_distance(p.lang, distance.after_db, distance.before_db);
        return (text, pal.text_secondary);
    }
    let rate = model.open.as_ref().map_or(48_000, |open| open.rate);
    let interval = model.noise_range.map_or_else(String::new, |range| {
        timecode::interval(range.start as u64, range.end as u64, rate)
    });
    (edit::noise_explained(p.lang, &interval), pal.text_secondary)
}

pub(crate) fn draw_character(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices: Vec<Choice> = CharacterChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(p.lang),
            selected: model.character == choice,
            enabled: true,
            action: Action::SetCharacter(choice),
        })
        .collect();
    title_and_options(
        p,
        card,
        edit::CHARACTER.get(p.lang),
        order::CHARACTER,
        &choices,
    );
    explanation(
        p,
        card,
        model.character.explanation(p.lang),
        pal.text_secondary,
    );
}

pub(crate) fn draw_volume(p: &mut Painter<'_>, model: &Model, card: Rect) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let choices: Vec<Choice> = VolumeChoice::ALL
        .into_iter()
        .map(|choice| Choice {
            label: choice.label(p.lang),
            selected: model.volume == choice,
            enabled: true,
            action: Action::SetVolume(choice),
        })
        .collect();
    title_and_options(p, card, edit::VOLUME.get(p.lang), order::VOLUME, &choices);
    explanation(
        p,
        card,
        model.volume.explanation(p.lang),
        pal.text_secondary,
    );
}

/// The heading and the options of a card, side by side; if they do not fit, the options lose
/// air, and then the heading goes down a size.
pub(crate) fn title_and_options(
    p: &mut Painter<'_>,
    card: Rect,
    title: &str,
    place: u8,
    choices: &[Choice],
) {
    let pal = p.pal();
    let pad = p.rem(2.0);
    let room = card.w - 2 * pad - p.rem(1.0);
    let options = kit_choices(choices);
    let dense = p.width(title, tokens::TITLE) + width_of(p, &options, false) > room;
    let group = width_of(p, &options, dense);
    let style = p.fit(title, tokens::TITLE, room - group);
    let area = Rect::new(
        card.x + pad,
        top(p, card),
        room - group,
        p.rem(tokens::CONTROL_H),
    );
    p.text(area, Align::Start, title, style, pal.text);
    let look = Group {
        name: title,
        dense,
        place: (place, place),
    };
    option_group(p, (card.right() - pad, top(p, card)), &look, choices);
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

pub(crate) fn explanation(p: &mut Painter<'_>, card: Rect, text: &str, color: Rgba) {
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
