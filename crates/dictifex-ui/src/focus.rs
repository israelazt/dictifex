//! What the keyboard can reach: the controls that take the focus, in the order `Tab` visits them
//! (V16), and the ring that shows where the focus is (V18).

use dictifex_domain::action::Action;
use fx_ui::arena::{focus_outline, State, WindowButton};
use fx_ui::draw::{Rect, Rgba};

use crate::frame::{Ctx, Painter};

/// Which control has the focus; it stays the same from one frame to the next.
#[derive(Debug, Clone, PartialEq)]
pub enum FocusKey {
    /// A button or an option: `Enter` does this.
    Do(Action),
    Window(WindowButton),
    /// The arrows that close the takes panel (the "Tomas" button of the header has `Do`).
    ClosePanel,
    /// The input volume slider: `←` and `→` move it.
    Level,
    /// The microphone selector: `Enter` opens its list.
    MicSelect,
}

/// A control that can have the focus.
#[derive(Debug, Clone, PartialEq)]
pub struct Focusable {
    pub key: FocusKey,
    pub area: Rect,
    /// Where `Tab` visits it: the lower first, and in drawing order among equals.
    pub order: u8,
    /// Controls of one group (the options of a card) are moved among with `←` and `→`; 0 is none.
    pub group: u8,
    /// The colour of the ring Dictifex draws, the one of the control's own text; `None` for a
    /// piece of the kit, which draws its own.
    pub ring: Option<Rgba>,
}

/// The places of the order of `Tab`.
pub mod order {
    pub const MODES: u8 = 0;
    pub const TAKES: u8 = 1;
    pub const WINDOW: u8 = 2;
    /// The microphone selector and the slider (record), or the Listen group (edit).
    pub const TOP: u8 = 3;
    pub const NOISE: u8 = 4;
    pub const ECHO: u8 = 5;
    pub const CHARACTER: u8 = 6;
    pub const VOLUME: u8 = 7;
    pub const FOOT: u8 = 8;
    pub const ROWS: u8 = 9;
    pub const CLOSE_PANEL: u8 = 10;
    /// Whether the control lives in the main column, which scrolls.
    pub const fn in_column(order: u8) -> bool {
        order >= TOP && order <= VOLUME
    }
}

/// The groups that are not the card they are in.
pub const GROUP_LISTEN: u8 = 30;
pub const GROUP_MICS: u8 = 31;

/// The state of a control for the kit: whether the pointer is over `area`, and whether the
/// keyboard is on it and shows it (V18).
pub(crate) fn state_of(cx: &Ctx<'_>, key: &FocusKey, area: Rect, enabled: bool) -> State {
    let hover = cx.ui.pointer.is_some_and(|(x, y)| area.contains(x, y));
    State {
        hover,
        focused: cx.ui.focus_visible && cx.ui.focus.as_ref() == Some(key),
        enabled,
        // Dictifex does not animate: a control under the pointer is already all the way up.
        hover_ms: if hover { u32::MAX } else { 0 },
        ..State::IDLE
    }
}

/// The ring of a focused control that Dictifex draws itself: the kit's outline (V18).
pub(crate) fn draw_ring(p: &mut Painter<'_>, item: &Focusable) {
    let Some(ring) = item.ring else { return };
    let theme = p.theme();
    // The rows of the open list of microphones are on the layer over everything.
    if item.group == GROUP_MICS {
        focus_outline(&mut p.frame.list.floating(), item.area, ring, &theme);
    } else {
        focus_outline(&mut p.frame.list, item.area, ring, &theme);
    }
}
