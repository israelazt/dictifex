//! The takes panel: the list, the buttons of each row, renaming and confirming a delete (P4–P6).

use dictifex_domain::action::Action;
use dictifex_domain::model::{Model, TakeRow};
use dictifex_domain::texts::{accessible, app, panel};
use dictifex_domain::timecode;
use fx_ui::draw::{Align, Rect};

use crate::focus::{order, FocusKey};
use crate::frame::Painter;
use crate::icons;
use crate::tokens::{self};

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    if !model.panel_open {
        return;
    }
    let pal = p.pal();
    let (w, top) = (p.rem(tokens::PANEL_W), p.rem(tokens::HEADER_H));
    let area = Rect::new(p.cx.size.0 - w, top, w, p.cx.size.1 - top);
    p.fill(area, pal.panel);
    let pad = p.rem(2.0);
    let heading = Rect::new(area.x + pad, area.y + p.rem(1.0), w / 2, p.rem(3.0));
    p.text(
        heading,
        Align::Start,
        app::TAKES_UPPER,
        tokens::TITLE,
        pal.text,
    );
    let close = Rect::new(
        area.right() - pad - p.px(tokens::ICON),
        heading.y,
        p.px(tokens::ICON),
        heading.h,
    );
    let color = if p.hovered(close) {
        pal.text.mix(pal.panel, 0.75)
    } else {
        pal.text
    };
    p.icon(close, icons::CHEVRONS_RIGHT, tokens::ICON, color);
    p.act(close, Action::TogglePanel);
    let key = FocusKey::ClosePanel;
    p.focusable(key, close, (order::CLOSE_PANEL, 0), Some(pal.text));
    let _ = accessible::HIDE_TAKES;
    let foot_h = p.rem(5.0);
    let foot = Rect::new(
        area.x + pad,
        area.bottom() - foot_h - p.rem(1.0),
        w - 2 * pad,
        foot_h,
    );
    let lines = p.lines_in(foot.h, tokens::DATA);
    p.paragraph(foot, panel::FOOT, tokens::DATA, pal.text_secondary, lines);
    rows(p, model, area, foot.y);
}

fn rows(p: &mut Painter<'_>, model: &Model, area: Rect, limit: i32) {
    let (row_h, gap) = (p.rem(tokens::ROW_H), p.rem(0.5));
    let mut y = area.y + p.rem(5.0);
    for take in &model.takes {
        if y + row_h > limit {
            break;
        }
        row(p, model, take, Rect::new(area.x, y, area.w, row_h));
        y += row_h + gap;
    }
}

fn row(p: &mut Painter<'_>, model: &Model, take: &TakeRow, area: Rect) {
    let pal = p.pal();
    let open = model.open.as_ref().is_some_and(|o| o.id == take.id);
    if open {
        p.fill(area, pal.panel2);
        let bar = p.px(tokens::STROKE_MARK);
        p.fill(
            Rect::new(area.x, area.bottom() - bar, area.w, bar),
            pal.accent_text,
        );
    } else if p.hovered(area) {
        p.fill(area, pal.panel2.mix(pal.panel, 0.5));
    }
    p.act(area, Action::OpenTake(take.id));
    let key = FocusKey::Do(Action::OpenTake(take.id));
    p.focusable(key, area, (order::ROWS, 0), Some(pal.text));
    let pad = p.rem(2.0);
    let line = p.rem(1.75);
    let name_area = Rect::new(area.x + pad, area.y + p.rem(0.5), area.w - 2 * pad, line);
    let status_area = Rect::new(area.x + pad, area.y + p.rem(2.75), area.w - 2 * pad, line);
    if model.confirm_delete == Some(take.id) {
        confirm(p, take, name_area, status_area);
    } else if model.renaming.as_ref().is_some_and(|r| r.id == take.id) {
        rename(p, model, name_area, status_area);
    } else {
        normal(p, take, area, name_area, status_area);
    }
}

fn normal(p: &mut Painter<'_>, take: &TakeRow, area: Rect, name: Rect, status: Rect) {
    let pal = p.pal();
    p.text(
        name,
        Align::Start,
        &take.name,
        tokens::BODY_STRONG,
        pal.text,
    );
    p.text(
        status,
        Align::Start,
        &take.status.text(),
        tokens::DATA,
        pal.text,
    );
    if p.hovered(area) {
        let side = p.rem(2.5);
        let trash = Rect::new(name.right() - side, name.y - p.rem(0.25), side, side);
        let pencil = Rect::new(trash.x - side, trash.y, side, side);
        p.icon(pencil, icons::PENCIL, tokens::ICON, pal.text);
        p.icon(trash, icons::TRASH, tokens::ICON, pal.text);
        p.act(pencil, Action::StartRename(take.id));
        p.act(trash, Action::AskDelete(take.id));
        let _ = (accessible::RENAME, accessible::DELETE);
    } else {
        let duration = timecode::short(take.duration_samples, 48_000);
        p.text(
            name,
            Align::End,
            &duration,
            tokens::DATA.tabular(),
            pal.text,
        );
    }
}

fn confirm(p: &mut Painter<'_>, take: &TakeRow, name: Rect, status: Rect) {
    let pal = p.pal();
    p.text(
        name,
        Align::Start,
        &panel::confirm_delete(&take.name),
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
        panel::DELETE,
        tokens::BODY_STRONG,
        tokens::WHITE,
    );
    p.fill(cancel, pal.panel);
    p.text(
        cancel,
        Align::Center,
        panel::CANCEL,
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

fn rename(p: &mut Painter<'_>, model: &Model, name: Rect, status: Rect) {
    let pal = p.pal();
    let field = Rect::new(name.x, name.y, name.w, name.h);
    p.fill(field, pal.panel);
    p.outline(field, pal.border);
    let typed = format!("{}|", p.cx.ui.rename_text);
    p.text(
        field.inset(p.px(4.0)),
        Align::Start,
        &typed,
        tokens::BODY_STRONG,
        pal.text,
    );
    if let Some(error) = model.renaming.as_ref().and_then(|r| r.error.as_ref()) {
        p.text(status, Align::Start, error, tokens::DATA, pal.warning_text);
    }
}
