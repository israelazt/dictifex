//! The keyboard reaches everything the pointer does (V16, V18).

use dictifex_domain::action::Action;
use dictifex_domain::choices::NoiseChoice;
use dictifex_domain::model::Model;
use dictifex_domain::modes::Mode;

use crate::focus::{order, FocusKey};
use crate::keys::{navigate, Nav, Outcome};
use crate::tests::{editing, frame, frame_at};
use crate::{Frame, Target, UiState};

fn press(nav: Nav, model: &Model, ui: &mut UiState) -> Outcome {
    navigate(nav, false, model, &frame_at_ui(model, ui), ui)
}

fn frame_at_ui(model: &Model, ui: &UiState) -> Frame {
    frame(model, ui)
}

fn recording_screen() -> Model {
    Model {
        mode: Mode::Grabar,
        panel_open: true,
        mic_level: Some(0.5),
        ..Model::default()
    }
}

#[test]
fn tab_visits_the_controls_in_the_order_of_the_plan_and_comes_back_round() {
    let model = editing();
    let mut ui = UiState::default();
    let total = frame(&model, &ui).focusables.len();
    let mut orders = Vec::new();
    for _ in 0..total {
        press(Nav::Tab, &model, &mut ui);
        let f = frame(&model, &ui);
        let key = ui.focus.clone().unwrap();
        orders.push(f.focusables.iter().find(|i| i.key == key).unwrap().order);
    }
    assert!(orders.windows(2).all(|w| w[0] <= w[1]), "{orders:?}");
    for place in [
        order::MODES,
        order::TAKES,
        order::WINDOW,
        order::TOP,
        order::NOISE,
        order::ECHO,
        order::CHARACTER,
        order::VOLUME,
        order::FOOT,
        order::ROWS,
        order::CLOSE_PANEL,
    ] {
        assert!(orders.contains(&place), "nothing at {place} in {orders:?}");
    }
    let first = ui.focus.clone();
    press(Nav::Tab, &model, &mut ui);
    assert_ne!(ui.focus, first);
    assert!(ui.focus_visible, "after a key the ring shows");
    // Shift+Tab goes back to where it was.
    let frame_now = frame(&model, &ui);
    navigate(Nav::Tab, true, &model, &frame_now, &mut ui);
    assert_eq!(ui.focus, first);
}

#[test]
fn the_arrows_change_the_option_of_the_group_and_stop_at_its_ends() {
    let model = editing();
    let mut ui = UiState {
        focus: Some(FocusKey::Do(Action::SetNoise(NoiseChoice::Suave))),
        focus_visible: true,
        ..UiState::default()
    };
    assert_eq!(
        press(Nav::Right, &model, &mut ui),
        Outcome::Do(Action::SetNoise(NoiseChoice::Medio))
    );
    assert_eq!(
        ui.focus,
        Some(FocusKey::Do(Action::SetNoise(NoiseChoice::Medio)))
    );
    press(Nav::Right, &model, &mut ui);
    assert_eq!(
        press(Nav::Right, &model, &mut ui),
        Outcome::Nothing,
        "the last"
    );
    ui.focus = Some(FocusKey::Do(Action::SetNoise(NoiseChoice::No)));
    assert_eq!(
        press(Nav::Left, &model, &mut ui),
        Outcome::Nothing,
        "the first"
    );
}

#[test]
fn enter_presses_what_has_the_focus_and_nothing_without_it() {
    let model = editing();
    let mut ui = UiState::default();
    assert_eq!(press(Nav::Press, &model, &mut ui), Outcome::Nothing);
    ui.focus = Some(FocusKey::Do(Action::Export));
    assert_eq!(
        press(Nav::Press, &model, &mut ui),
        Outcome::Nothing,
        "not shown yet"
    );
    ui.focus_visible = true;
    assert_eq!(
        press(Nav::Press, &model, &mut ui),
        Outcome::Do(Action::Export)
    );
}

#[test]
fn the_slider_moves_one_percent_and_ten_with_shift() {
    let model = recording_screen();
    let mut ui = UiState {
        focus: Some(FocusKey::Level),
        focus_visible: true,
        ..UiState::default()
    };
    let f = frame(&model, &ui);
    let Outcome::Do(Action::SetMicLevel(one)) = navigate(Nav::Right, false, &model, &f, &mut ui)
    else {
        panic!("the slider moves");
    };
    assert!((one - 0.51).abs() < 1e-4);
    let Outcome::Do(Action::SetMicLevel(ten)) = navigate(Nav::Left, true, &model, &f, &mut ui)
    else {
        panic!("the slider moves");
    };
    assert!((ten - 0.40).abs() < 1e-4);
}

#[test]
fn everything_the_pointer_can_press_can_be_reached_with_the_keyboard() {
    for model in [editing(), recording_screen()] {
        let ui = UiState::default();
        let f = frame(&model, &ui);
        for hit in &f.hits {
            let Target::Do(action) = &hit.target else {
                continue;
            };
            // Renaming and deleting have F2 and Supr; the wave has none (V16).
            if matches!(action, Action::StartRename(_) | Action::AskDelete(_)) {
                continue;
            }
            assert!(
                f.focusables
                    .iter()
                    .any(|i| i.key == FocusKey::Do(action.clone())),
                "{action:?} cannot be reached with the keyboard"
            );
        }
    }
}

#[test]
fn the_ring_is_drawn_only_after_a_key_and_a_control_out_of_sight_is_scrolled_to() {
    let model = editing();
    let hidden = UiState {
        focus: Some(FocusKey::Do(Action::Export)),
        ..UiState::default()
    };
    let shown = UiState {
        focus_visible: true,
        ..hidden.clone()
    };
    let drawn = |ui: &UiState| frame(&model, ui).list.items().count();
    assert!(drawn(&shown) > drawn(&hidden));
    // In a low window the last card is out of sight until the focus gets there.
    let low = frame_at(&model, (960, 600), 0);
    assert!(low.scroll_max > 0);
    let mut sorted: Vec<_> = low.focusables.iter().collect();
    sorted.sort_by_key(|i| i.order);
    let at = sorted
        .iter()
        .position(|i| i.order == order::VOLUME)
        .unwrap();
    let mut ui = UiState {
        focus: Some(sorted[at - 1].key.clone()),
        focus_visible: true,
        ..UiState::default()
    };
    navigate(Nav::Tab, false, &model, &low, &mut ui);
    assert_eq!(ui.focus.as_ref(), Some(&sorted[at].key));
    assert!(ui.scroll_px > 0, "the column scrolled to show it");
    let after = frame_at(&model, (960, 600), ui.scroll_px);
    let item = after
        .focusables
        .iter()
        .find(|i| Some(&i.key) == ui.focus.as_ref());
    assert!(
        item.unwrap().area.bottom() <= after.column.1,
        "and now it is in sight"
    );
}
