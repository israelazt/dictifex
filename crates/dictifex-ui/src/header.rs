//! The header: the kit's, with the logo, the two modes, the project and the format, the takes
//! button and the buttons of the window (V6, V9).

use dictifex_domain::action::Action;
use dictifex_domain::model::Model;
use dictifex_domain::modes::Mode;
use dictifex_domain::texts::{accessible, app};
use fx_ui::arena::{Choice, IconButton, IconKind, Logo, LogoInk, WindowButton};
use fx_ui::draw::{hit_at, Frame, Rect};
use fx_ui::shell::{Header, HeaderPart, Links, WindowButtons};

use crate::focus::{order, FocusKey};
use crate::frame::{Painter, Target};
use crate::icons;
use crate::logo::LOGO_FULL;
use crate::tokens;

const MODES: [Mode; 2] = [Mode::Grabar, Mode::Editar];

/// The controls of the header, in the order of `Tab`.
const PARTS: [HeaderPart; 6] = [
    HeaderPart::Link(0),
    HeaderPart::Link(1),
    HeaderPart::Action(0),
    HeaderPart::Window(0),
    HeaderPart::Window(1),
    HeaderPart::Window(2),
];

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    let area = Rect::new(0, 0, p.cx.size.0, p.rem(tokens::HEADER_H));
    let maximized = p.cx.ui.maximized;
    let (middle, middle_name) = if maximized {
        (WindowButton::Restore, accessible::RESTORE)
    } else {
        (WindowButton::Maximize, accessible::MAXIMIZE)
    };
    let link = |label, mode, enabled| Choice {
        label,
        target: Target::Do(Action::SetMode(mode)),
        enabled,
    };
    let links = [
        link(app::MODE_RECORD, MODES[0], true),
        // Editing is off while a take is being recorded.
        link(app::MODE_EDIT, MODES[1], model.recording.is_none()),
    ];
    let takes = [IconButton {
        kind: IconKind::App(icons::PANEL_RIGHT),
        name: if model.panel_open {
            accessible::HIDE_TAKES
        } else {
            accessible::SHOW_TAKES
        },
        target: Target::Do(Action::TogglePanel),
    }];
    let status = app::status(&model.project_name, 48, 24);
    let header = Header {
        logo: Some(Logo {
            // Inside the app the mark is the full one, at any size (brand guide).
            full: &LOGO_FULL,
            compact: &LOGO_FULL,
            ink: LogoInk::Theme,
        }),
        brand: app::NAME,
        links: Links::Modes(&links),
        active: usize::from(model.mode == Mode::Editar),
        status: &status,
        actions: &takes,
        window: Some(WindowButtons {
            names: [accessible::MINIMIZE, middle_name, accessible::CLOSE],
            targets: [WindowButton::Minimize, middle, WindowButton::Close].map(Target::Window),
            maximized,
        }),
        hover: None,
        focus: None,
    };
    place(p, header, area, middle);
}

/// Draws the header, saying which control has the pointer and which the keyboard.
fn place(p: &mut Painter<'_>, mut header: Header<'_, Target>, area: Rect, middle: WindowButton) {
    let theme = p.theme();
    // The kit does not say where its controls go, so it is drawn once aside to find them.
    let mut aside = Frame::default();
    header.draw(&mut aside, p.cx.measure, &theme, area);
    let under = p.cx.ui.pointer.and_then(|(x, y)| hit_at(&aside.hits, x, y));
    for part in PARTS {
        let (target, key, place) = control(part, middle);
        let Some(hit) = aside.hits.iter().find(|h| h.target == target) else {
            continue;
        };
        if under.as_ref() == Some(&target) {
            header.hover = Some(part);
        }
        if p.cx.ui.focus_visible && p.cx.ui.focus.as_ref() == Some(&key) {
            header.focus = Some(part);
        }
        p.focusable(key, hit.area, (place, 0), None);
    }
    header.draw(&mut p.frame, p.cx.measure, &theme, area);
}

/// What a click on a part does, what the keyboard calls it and where `Tab` visits it.
fn control(part: HeaderPart, middle: WindowButton) -> (Target, FocusKey, u8) {
    match part {
        HeaderPart::Link(i) => {
            let action = Action::SetMode(MODES[i]);
            (
                Target::Do(action.clone()),
                FocusKey::Do(action),
                order::MODES,
            )
        }
        HeaderPart::Action(_) => (
            Target::Do(Action::TogglePanel),
            FocusKey::Do(Action::TogglePanel),
            order::TAKES,
        ),
        HeaderPart::Window(i) => {
            // The focus stays on the middle button whether the window is maximized or not.
            let (button, key) = [
                (WindowButton::Minimize, WindowButton::Minimize),
                (middle, WindowButton::Maximize),
                (WindowButton::Close, WindowButton::Close),
            ][i];
            (Target::Window(button), FocusKey::Window(key), order::WINDOW)
        }
    }
}
