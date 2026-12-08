//! The takes panel: the list, the buttons of each row, renaming and confirming a delete (P4–P6).

use dictifex_domain::action::Action;
use dictifex_domain::model::{Model, TakeRow};
use dictifex_domain::texts::{accessible, app, panel};
use dictifex_domain::timecode;
use fx_ui::arena::{active_bar, Field, IconButton, IconKind, ListRow, State};
use fx_ui::draw::{Align, Rect};
use fx_ui::shell::{SidePanel, SideWidth};
use fx_ui::tokens::scale;

use crate::focus::{order, state_of, FocusKey};
use crate::frame::{Painter, Target};
use crate::icons;
use crate::tokens::{self};

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    if !model.panel_open {
        return;
    }
    let (w, top) = (p.rem(tokens::PANEL_W), p.rem(tokens::HEADER_H));
    let slot = Rect::new(p.cx.size.0 - w, top, w, p.cx.size.1 - top);
    let content = frame_of_the_panel(p, slot);
    let pad = p.rem(2.0);
    let foot_h = p.rem(5.0);
    let foot = Rect::new(
        slot.x + pad,
        slot.bottom() - foot_h - p.rem(1.0),
        w - 2 * pad,
        foot_h,
    );
    let color = p.pal().text_secondary;
    let lines = p.lines_in(foot.h, tokens::DATA);
    p.paragraph(foot, panel::FOOT.get(p.lang), tokens::DATA, color, lines);
    rows(p, model, content, foot.y);
}

/// The kit's panel with its heading and the button that hides it; returns where the rows go.
fn frame_of_the_panel(p: &mut Painter<'_>, slot: Rect) -> Rect {
    let theme = p.theme();
    // Where the kit puts the button, to know whether the pointer or the keyboard is on it.
    let side = theme.px(scale::HEIGHT_STATUS);
    let close = Rect::new(
        slot.right() - theme.px(scale::SPACE_2) - side,
        slot.y + (theme.px(scale::HEIGHT_MEDIUM) - side) / 2,
        side,
        side,
    );
    let key = FocusKey::ClosePanel;
    let state = state_of(p.cx, &key, close, true);
    p.focusable(key, close, (order::CLOSE_PANEL, 0), None);
    let kit = SidePanel {
        title: app::TAKES_UPPER.get(p.lang),
        hide_name: accessible::HIDE_TAKES.get(p.lang),
        width: SideWidth::Px(slot.w),
        target: Target::Do(Action::TogglePanel),
    };
    kit.draw(&mut p.frame, p.cx.measure, &theme, slot, state)
}

fn rows(p: &mut Painter<'_>, model: &Model, content: Rect, limit: i32) {
    let row_h = ListRow::<Target>::height(&p.theme(), false);
    let gap = p.rem(0.5);
    let mut y = content.y;
    for take in &model.takes {
        if y + row_h > limit {
            break;
        }
        row(p, model, take, Rect::new(content.x, y, content.w, row_h));
        y += row_h + gap;
    }
}

fn row(p: &mut Painter<'_>, model: &Model, take: &TakeRow, area: Rect) {
    let open = model.open.as_ref().is_some_and(|o| o.id == take.id);
    if model.confirm_delete == Some(take.id) {
        own_row(p, take, area, open);
        confirm(p, take, area);
    } else if model.renaming.as_ref().is_some_and(|r| r.id == take.id) {
        own_row(p, take, area, open);
        rename(p, model, area);
    } else {
        normal(p, take, area, open);
    }
}

/// The background of a row that Dictifex fills itself, like the kit's row.
fn own_row(p: &mut Painter<'_>, take: &TakeRow, area: Rect, open: bool) {
    let pal = p.pal();
    p.fill(area, if open { pal.panel2 } else { pal.panel });
    if open {
        let theme = p.theme();
        active_bar(&mut p.frame.list, area, &theme);
    }
    p.act(area, Action::OpenTake(take.id));
    let key = FocusKey::Do(Action::OpenTake(take.id));
    p.focusable(key, area, (order::ROWS, 0), Some(pal.text));
}

fn normal(p: &mut Painter<'_>, take: &TakeRow, area: Rect, open: bool) {
    let key = FocusKey::Do(Action::OpenTake(take.id));
    let state = state_of(p.cx, &key, area, true);
    p.focusable(key, area, (order::ROWS, 0), None);
    let duration = timecode::short(take.duration_samples, 48_000);
    let status = take.status.text(p.lang);
    let kit = ListRow {
        name: &take.name,
        detail: Some(&status),
        // Under the pointer the buttons of the row take the place of the duration.
        trailing: (!state.hover).then_some(duration.as_str()),
        icon: None,
        current: open,
        dense: false,
        target: Target::Do(Action::OpenTake(take.id)),
    };
    let theme = p.theme();
    kit.draw(&mut p.frame, p.cx.measure, &theme, area, state);
    if state.hover {
        row_buttons(p, take, area);
    }
}

fn row_buttons(p: &mut Painter<'_>, take: &TakeRow, area: Rect) {
    let theme = p.theme();
    let side = theme.px(scale::HEIGHT_STATUS);
    let y = area.y + (area.h - side) / 2;
    let trash = Rect::new(
        area.right() - theme.px(scale::SPACE_1) - side,
        y,
        side,
        side,
    );
    let pencil = Rect::new(trash.x - side, y, side, side);
    let buttons = [
        (
            pencil,
            icons::PENCIL,
            accessible::RENAME.get(p.lang),
            Action::StartRename(take.id),
        ),
        (
            trash,
            icons::TRASH,
            accessible::DELETE.get(p.lang),
            Action::AskDelete(take.id),
        ),
    ];
    for (spot, glyph, name, action) in buttons {
        let state = if p.hovered(spot) {
            State::HOVER
        } else {
            State::IDLE
        };
        let kit = IconButton {
            kind: IconKind::App(glyph),
            name,
            target: Target::Do(action),
        };
        kit.draw(&mut p.frame, p.cx.measure, &theme, spot, state);
    }
}

fn confirm(p: &mut Painter<'_>, take: &TakeRow, area: Rect) {
    let pal = p.pal();
    let (x, w) = (area.x + p.rem(2.0), area.w - p.rem(4.0));
    let name = Rect::new(x, area.y + p.rem(0.25), w, p.rem(1.5));
    let status = Rect::new(x, area.y + p.rem(1.75), w, p.rem(1.75));
    p.text(
        name,
        Align::Start,
        &panel::confirm_delete(p.lang, &take.name),
        tokens::BODY_STRONG,
        pal.text,
    );
    let w = (status.w - p.rem(0.5)) / 2;
    let delete = Rect::new(status.x, status.y, w, status.h);
    let cancel = Rect::new(delete.right() + p.rem(0.5), status.y, w, status.h);
    p.fill(delete, pal.rec);
    p.text(
        delete,
        Align::Center,
        panel::DELETE.get(p.lang),
        tokens::BODY_STRONG,
        tokens::WHITE,
    );
    p.fill(cancel, pal.panel);
    p.text(
        cancel,
        Align::Center,
        panel::CANCEL.get(p.lang),
        tokens::BODY_STRONG,
        pal.text,
    );
    p.act(delete, Action::ConfirmDelete);
    p.act(cancel, Action::CancelDelete);
    let key = |action| FocusKey::Do(action);
    p.focusable(
        key(Action::ConfirmDelete),
        delete,
        (order::ROWS, 0),
        Some(tokens::WHITE),
    );
    p.focusable(
        key(Action::CancelDelete),
        cancel,
        (order::ROWS, 0),
        Some(pal.text),
    );
}

fn rename(p: &mut Painter<'_>, model: &Model, area: Rect) {
    let theme = p.theme();
    let error = model.renaming.as_ref().and_then(|r| r.error.as_ref());
    let kit = Field {
        label: None,
        name: accessible::RENAME.get(p.lang),
        value: &p.cx.ui.rename_text,
        placeholder: "",
        search: false,
        caret: Some(p.cx.ui.rename_text.len()),
        target: Target::Nothing,
    };
    let (x, w, h) = (area.x + p.rem(2.0), area.w - p.rem(4.0), kit.height(&theme));
    // Centred in the row, or at its top to leave room for what is wrong with the name.
    let y = match error {
        Some(_) => area.y,
        None => area.y + (area.h - h) / 2,
    };
    kit.draw(
        &mut p.frame,
        p.cx.measure,
        &theme,
        Rect::new(x, y, w, h),
        State::IDLE,
    );
    if let Some(error) = error {
        let line = Rect::new(x, y + h, w, area.bottom() - y - h);
        let color = p.pal().warning_text;
        p.text(line, Align::Start, error, tokens::DATA, color);
    }
}
