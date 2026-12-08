//! The keyboard on the interface (V16): `Tab` visits the controls, `←` and `→` move among the
//! options of a group or along the slider, `Enter` and `Space` press the control with the focus.
//! Pure: it reads the last frame and changes only the `UiState`.

use dictifex_domain::action::Action;
use dictifex_domain::model::Model;
use fx_ui::arena::WindowButton;

use crate::focus::{order, FocusKey, Focusable};
use crate::frame::{UiState, View};

/// The keys that move around the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Tab,
    Left,
    Right,
    /// `Enter` or `Space`.
    Press,
}

/// What the window must do after a key.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Nothing,
    Do(Action),
    Window(WindowButton),
    ToggleMicList,
}

/// The step of the slider: 1 %, or 10 % with `Shift`.
const STEP: f32 = 0.01;

/// The controls in the order of `Tab`.
fn ordered(frame: &View) -> Vec<&Focusable> {
    let mut items: Vec<&Focusable> = frame.focusables.iter().collect();
    items.sort_by_key(|item| item.order);
    items
}

/// Whether a key press that is not typing is for the control with the focus.
pub fn has_focus(ui: &UiState) -> bool {
    ui.focus_visible && ui.focus.is_some()
}

/// Presses `nav` (with `shift` held) on the last frame.
pub fn navigate(nav: Nav, shift: bool, model: &Model, frame: &View, ui: &mut UiState) -> Outcome {
    match nav {
        Nav::Tab => {
            visit(shift, frame, ui);
            Outcome::Nothing
        }
        Nav::Left => step(-1, shift, model, frame, ui),
        Nav::Right => step(1, shift, model, frame, ui),
        Nav::Press => press(ui),
    }
}

fn press(ui: &UiState) -> Outcome {
    match (&ui.focus, ui.focus_visible) {
        (Some(FocusKey::Do(action)), true) => Outcome::Do(action.clone()),
        (Some(FocusKey::Window(button)), true) => Outcome::Window(*button),
        (Some(FocusKey::MicSelect), true) => Outcome::ToggleMicList,
        (Some(FocusKey::ClosePanel), true) => Outcome::Do(Action::TogglePanel),
        _ => Outcome::Nothing,
    }
}

/// `Tab` goes to the next control and `Shift+Tab` to the previous, round the ring.
fn visit(backwards: bool, frame: &View, ui: &mut UiState) {
    let items = ordered(frame);
    if items.is_empty() {
        return;
    }
    let here = ui
        .focus
        .as_ref()
        .and_then(|key| items.iter().position(|item| &item.key == key));
    let n = items.len();
    let next = match (here, backwards) {
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
        (None, false) => 0,
        (None, true) => n - 1,
    };
    let item = items[next].clone();
    ui.focus = Some(item.key.clone());
    ui.focus_visible = true;
    show(&item, frame, ui);
}

/// `←` and `→`: the previous or next option of the group, or the slider.
fn step(direction: i32, shift: bool, model: &Model, frame: &View, ui: &mut UiState) -> Outcome {
    if !ui.focus_visible {
        return Outcome::Nothing;
    }
    let Some(key) = ui.focus.clone() else {
        return Outcome::Nothing;
    };
    if key == FocusKey::Level {
        let Some(level) = model.mic_level else {
            return Outcome::Nothing;
        };
        let amount = if shift { 10.0 * STEP } else { STEP };
        let next = (level + direction as f32 * amount).clamp(0.0, 1.0);
        return Outcome::Do(Action::SetMicLevel(next));
    }
    let items = ordered(frame);
    let Some(here) = items.iter().find(|item| item.key == key) else {
        return Outcome::Nothing;
    };
    if here.group == 0 {
        return Outcome::Nothing;
    }
    let group: Vec<&&Focusable> = items.iter().filter(|i| i.group == here.group).collect();
    let at = group.iter().position(|item| item.key == key).unwrap_or(0);
    let Some(target) = at
        .checked_add_signed(direction as isize)
        .and_then(|i| group.get(i))
    else {
        return Outcome::Nothing;
    };
    ui.focus = Some(target.key.clone());
    show(target, frame, ui);
    match &target.key {
        FocusKey::Do(action) => Outcome::Do(action.clone()),
        _ => Outcome::Nothing,
    }
}

/// If the control is in the main column and out of sight, scrolls to bring it in.
fn show(item: &Focusable, frame: &View, ui: &mut UiState) {
    if frame.scroll_max == 0 || !order::in_column(item.order) {
        return;
    }
    let (top, bottom) = frame.column;
    let mut scroll = ui.scroll_px;
    if item.area.y < top {
        scroll -= top - item.area.y;
    } else if item.area.bottom() > bottom {
        scroll += item.area.bottom() - bottom;
    }
    ui.scroll_px = scroll.clamp(0, frame.scroll_max);
}
