//! The microphone selector: the kit's select, with its list over everything else when open.

use dictifex_domain::action::Action;
use dictifex_domain::model::Model;
use dictifex_domain::texts::app;
use fx_ui::arena::{Choice, ListRow, Select};
use fx_ui::draw::Rect;

use crate::focus::{order, state_of, FocusKey, GROUP_MICS};
use crate::frame::{Painter, Target};
use crate::tokens;

/// The microphones as the kit takes them, and which one is shown. When none is chosen, a row
/// that cannot be picked says so.
fn options(model: &Model) -> (Vec<Choice<'_, Target>>, usize) {
    let chosen = model
        .mics
        .iter()
        .position(|mic| model.mic.as_ref() == Some(&mic.id));
    let mut options: Vec<Choice<'_, Target>> = model
        .mics
        .iter()
        .map(|mic| Choice {
            label: &mic.name,
            target: Target::Do(Action::SelectMic(mic.id.clone())),
            enabled: true,
        })
        .collect();
    if chosen.is_none() {
        options.push(Choice {
            label: app::NO_MIC.get(model.lang),
            target: Target::Nothing,
            enabled: false,
        });
    }
    let shown = chosen.unwrap_or(options.len() - 1);
    (options, shown)
}

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model, area: Rect) {
    let (options, selected) = options(model);
    let usable = model.recording.is_none();
    let open = usable && p.cx.ui.mic_list_open;
    let theme = p.theme();
    let (row_h, line) = (
        ListRow::<Target>::height(&theme, true),
        p.px(tokens::STROKE_FIELD),
    );
    let row = |i: usize| {
        let y = area.bottom() + line + row_h * i as i32;
        Rect::new(area.x + line, y, area.w - 2 * line, row_h)
    };
    let state = state_of(p.cx, &FocusKey::MicSelect, area, usable);
    let select = Select {
        label: None,
        name: app::MICROPHONE.get(p.lang),
        options: &options,
        selected,
        open,
        hover: (0..options.len()).find(|&i| p.hovered(row(i))),
        target: Target::ToggleMicList,
    };
    select.draw(&mut p.frame, p.cx.measure, &theme, area, state);
    if usable {
        p.focusable(FocusKey::MicSelect, area, (order::TOP, 0), None);
    }
    if open {
        let ring = p.pal().text;
        for (i, mic) in model.mics.iter().enumerate() {
            let key = FocusKey::Do(Action::SelectMic(mic.id.clone()));
            p.focusable(key, row(i), (order::TOP, GROUP_MICS), Some(ring));
        }
    }
}
