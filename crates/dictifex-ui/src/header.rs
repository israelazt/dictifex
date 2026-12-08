//! The header: the logo, the two modes and the project on the left; the format, the takes button
//! and the buttons of the window on the right (V6, V9).

use dictifex_domain::action::Action;
use dictifex_domain::model::Model;
use dictifex_domain::modes::Mode;
use dictifex_domain::texts::{accessible, app};
use fx_ui::arena::WindowButton;
use fx_ui::draw::{Align, Rect};

use crate::focus::{order, FocusKey};
use crate::frame::{Painter, Target};
use crate::icons;
use crate::tokens::{self};

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    let left = draw_left(p, model);
    let right = draw_right(p, model);
    let _ = (left, right);
}

/// The logo: four bars of 5 px, 4 px apart, 16, 32, 24 and 8 px high (V9).
fn logo(p: &mut Painter<'_>, x: i32, center_y: i32) {
    for (i, height) in [16.0, 32.0, 24.0, 8.0].into_iter().enumerate() {
        let (bw, gap) = (p.px(5.0), p.px(4.0));
        let h = p.px(height);
        let bx = x + i as i32 * (bw + gap);
        p.fill(Rect::new(bx, center_y - h / 2, bw, h), p.pal().accent);
    }
}

fn draw_left(p: &mut Painter<'_>, model: &Model) -> Rect {
    let pal = p.pal();
    let (h, pad) = (p.rem(tokens::HEADER_H), p.rem(2.0));
    let name_w = p.width(app::NAME, tokens::BRAND);
    let tabs = [
        (app::MODE_RECORD, Mode::Grabar),
        (app::MODE_EDIT, Mode::Editar),
    ];
    let tab_widths: Vec<i32> = tabs
        .iter()
        .map(|(label, _)| p.width(label, tokens::BODY_STRONG) + 2 * pad)
        .collect();
    let project = app::project(&model.project_name);
    let project_w = p.width(&project, tokens::BODY);
    let logo_w = p.px(5.0) * 4 + p.px(4.0) * 3;
    let name_x = pad + logo_w + p.rem(1.0);
    let tabs_x = name_x + name_w + pad;
    let project_x = tabs_x + tab_widths.iter().sum::<i32>() + pad / 2;
    let piece = Rect::new(0, 0, project_x + project_w + pad, h);
    p.fill(piece, pal.panel);
    p.hit(piece, Target::DragWindow);
    logo(p, pad, h / 2);
    p.text(
        Rect::new(name_x, 0, name_w + 4, h),
        Align::Start,
        app::NAME,
        tokens::BRAND,
        pal.text,
    );
    let mut x = tabs_x;
    for ((label, mode), width) in tabs.into_iter().zip(tab_widths) {
        mode_tab(p, model, Rect::new(x, 0, width, h), label, mode);
        x += width;
    }
    let label = Rect::new(project_x, 0, project_w + 4, h);
    p.text(
        label,
        Align::Start,
        &project,
        tokens::BODY,
        pal.text_secondary,
    );
    piece
}

fn mode_tab(p: &mut Painter<'_>, model: &Model, area: Rect, label: &str, mode: Mode) {
    let pal = p.pal();
    let active = model.mode == mode;
    // Editing is off while a take is being recorded.
    let disabled = mode == Mode::Editar && model.recording.is_some();
    let (style, color) = match (active, disabled) {
        (true, _) => (tokens::BODY_STRONG, pal.text),
        (false, true) => (tokens::BODY, p.own().wave_off),
        (false, false) => (tokens::BODY, pal.text_secondary),
    };
    let color = if !active && !disabled && p.hovered(area) {
        pal.text
    } else {
        color
    };
    p.text(area, Align::Center, label, style, color);
    if active {
        let bar = p.px(tokens::STROKE_MARK);
        p.fill(
            Rect::new(area.x, area.bottom() - bar, area.w, bar),
            pal.accent_text,
        );
    }
    if !active && !disabled {
        p.act(area, Action::SetMode(mode));
    }
    if !disabled {
        let key = FocusKey::Do(Action::SetMode(mode));
        p.focusable(key, area, (order::MODES, 0), Some(pal.text));
    }
}

fn draw_right(p: &mut Painter<'_>, model: &Model) -> Rect {
    let pal = p.pal();
    let w = p.cx.size.0;
    let (h, pad, btn_w) = (
        p.rem(tokens::RIGHT_PIECE_H),
        p.rem(2.0),
        p.rem(tokens::WINDOW_BTN_W),
    );
    let buttons_x = w - 3 * btn_w;
    let takes_label = app::TAKES;
    let takes_w = p.width(takes_label, tokens::BODY_STRONG);
    let icon_w = p.px(tokens::ICON);
    let takes_btn_w = icon_w + p.rem(0.75) + takes_w + p.rem(1.5);
    let takes_x = buttons_x - takes_btn_w - p.rem(0.5);
    let format = app::format(48, 24);
    let format_w = p.width(&format, tokens::DATA);
    let format_x = takes_x - format_w - p.rem(1.5);
    let piece = Rect::new(format_x - pad, 0, w - format_x + pad, h);
    p.fill(piece, pal.panel);
    p.hit(piece, Target::DragWindow);
    p.text(
        Rect::new(format_x, 0, format_w + 4, h),
        Align::Start,
        &format,
        tokens::DATA,
        pal.text_secondary,
    );
    takes_button(p, model, Rect::new(takes_x, 0, takes_btn_w, h));
    window_buttons(p, Rect::new(buttons_x, 0, 3 * btn_w, h));
    piece
}

fn takes_button(p: &mut Painter<'_>, model: &Model, area: Rect) {
    let pal = p.pal();
    let color = if p.hovered(area) {
        pal.text.mix(pal.panel, 0.75)
    } else {
        pal.text
    };
    let icon_area = Rect::new(area.x, area.y, p.px(tokens::ICON), area.h);
    p.icon(icon_area, icons::PANEL_RIGHT, tokens::ICON, color);
    let text_x = area.x + p.px(tokens::ICON) + p.rem(0.75);
    let label = Rect::new(text_x, area.y, area.right() - text_x, area.h);
    p.text(label, Align::Start, app::TAKES, tokens::BODY_STRONG, color);
    let _ = (
        accessible::SHOW_TAKES,
        accessible::HIDE_TAKES,
        model.panel_open,
    );
    p.act(area, Action::TogglePanel);
    let key = FocusKey::Do(Action::TogglePanel);
    p.focusable(key, area, (order::TAKES, 0), Some(pal.text));
}

fn window_buttons(p: &mut Painter<'_>, area: Rect) {
    let pal = p.pal();
    let w = area.w / 3;
    // The focus stays on the middle button whether the window is maximized or not.
    let (maximize, toggle) = if p.cx.ui.maximized {
        (icons::COPY, WindowButton::Restore)
    } else {
        (icons::SQUARE, WindowButton::Maximize)
    };
    let items = [
        (icons::MINUS, WindowButton::Minimize, WindowButton::Minimize),
        (maximize, toggle, WindowButton::Maximize),
        (icons::X, WindowButton::Close, WindowButton::Close),
    ];
    for (i, (glyph, button, key)) in items.into_iter().enumerate() {
        let cell = Rect::new(area.x + i as i32 * w, area.y, w, area.h);
        let color = if p.hovered(cell) {
            pal.text.mix(pal.panel, 0.75)
        } else {
            pal.text
        };
        p.icon(cell, glyph, tokens::ICON, color);
        p.hit(cell, Target::Window(button));
        p.focusable(
            FocusKey::Window(key),
            cell,
            (order::WINDOW, 0),
            Some(pal.text),
        );
    }
}
