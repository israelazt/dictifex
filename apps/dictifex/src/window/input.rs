//! From winit's keys and positions to the interface's words: the shortcuts (V16) and the edges of
//! the window that resize it (V6).

use dictifex_domain::action::Action;
use dictifex_domain::model::Model;
use dictifex_domain::modes::Mode;
use dictifex_ui::keys::Nav;
use dictifex_ui::UiState;
use winit::event::KeyEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, ResizeDirection, Window};

/// The width in logical pixels of the borders that resize the window.
const EDGE: f64 = 6.0;

pub fn resize_edge(window: &Window, x: i32, y: i32) -> Option<ResizeDirection> {
    if window.is_maximized() {
        return None;
    }
    let size = window.inner_size();
    let edge = (EDGE * window.scale_factor()) as i32;
    let (w, h) = (size.width as i32, size.height as i32);
    let (left, right) = (x < edge, x >= w - edge);
    let (top, bottom) = (y < edge, y >= h - edge);
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (_, true, true, _) => Some(ResizeDirection::NorthEast),
        (true, _, _, true) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (true, ..) => Some(ResizeDirection::West),
        (_, true, ..) => Some(ResizeDirection::East),
        (_, _, true, _) => Some(ResizeDirection::North),
        (.., true) => Some(ResizeDirection::South),
        _ => None,
    }
}

pub fn cursor_for(direction: ResizeDirection) -> CursorIcon {
    match direction {
        ResizeDirection::East | ResizeDirection::West => CursorIcon::EwResize,
        ResizeDirection::North | ResizeDirection::South => CursorIcon::NsResize,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::NeswResize,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::NwseResize,
    }
}

/// The key that moves around the interface, if it is one (V16).
pub fn navigation(model: &Model, event: &KeyEvent) -> Option<Nav> {
    if model.renaming.is_some() {
        return None;
    }
    match &event.logical_key {
        Key::Named(NamedKey::Tab) => Some(Nav::Tab),
        Key::Named(NamedKey::ArrowLeft) => Some(Nav::Left),
        Key::Named(NamedKey::ArrowRight) => Some(Nav::Right),
        Key::Named(NamedKey::Enter | NamedKey::Space) => Some(Nav::Press),
        _ => None,
    }
}

/// What a key does. Typing in the rename field is handled here too, on the `UiState`.
pub fn shortcut(
    model: &Model,
    ui: &mut UiState,
    modifiers: ModifiersState,
    event: &KeyEvent,
) -> Option<Action> {
    if let Some(renaming) = &model.renaming {
        return renaming_key(renaming.id, ui, event);
    }
    let ctrl = modifiers.control_key();
    match &event.logical_key {
        Key::Named(NamedKey::Escape) => escape(model, ui),
        Key::Named(NamedKey::Space) if model.mode == Mode::Editar => Some(Action::TogglePlay),
        Key::Named(NamedKey::F2) => model.open.as_ref().map(|o| Action::StartRename(o.id)),
        Key::Named(NamedKey::Delete) => model.open.as_ref().map(|o| Action::AskDelete(o.id)),
        Key::Character(c) if ctrl && c.eq_ignore_ascii_case("r") => record_toggle(model),
        Key::Character(c) if ctrl && c.eq_ignore_ascii_case("e") && model.mode == Mode::Editar => {
            Some(Action::Export)
        }
        _ => None,
    }
}

fn escape(model: &Model, ui: &mut UiState) -> Option<Action> {
    if ui.mic_list_open {
        ui.mic_list_open = false;
        return None;
    }
    model.confirm_delete.map(|_| Action::CancelDelete)
}

fn record_toggle(model: &Model) -> Option<Action> {
    if model.mode != Mode::Grabar {
        return None;
    }
    Some(if model.recording.is_some() {
        Action::StopRecording
    } else {
        Action::StartRecording
    })
}

fn renaming_key(_id: u32, ui: &mut UiState, event: &KeyEvent) -> Option<Action> {
    match &event.logical_key {
        Key::Named(NamedKey::Enter) => Some(Action::CommitRename(ui.rename_text.clone())),
        Key::Named(NamedKey::Escape) => Some(Action::CancelRename),
        Key::Named(NamedKey::Backspace) => {
            ui.rename_text.pop();
            None
        }
        _ => {
            if let Some(text) = &event.text {
                ui.rename_text
                    .extend(text.chars().filter(|c| !c.is_control()));
            }
            None
        }
    }
}
