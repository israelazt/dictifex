//! What the keyboard can reach: the controls that take the focus, in the order `Tab` visits them
//! (V16), and the ring that shows where the focus is (V18).

use dictifex_domain::action::Action;
use fx_ui::arena::{focus_outline, WindowButton};
use fx_ui::draw::{Rect, Rgba};

use crate::frame::Painter;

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
    /// The colour of the ring: the one of the control's own text.
    pub ring: Rgba,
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

/// The ring of a focused control that Dictifex draws itself: the kit's outline (V18).
pub(crate) fn draw_ring(p: &mut Painter<'_>, item: &Focusable) {
    let theme = p.theme();
    focus_outline(&mut p.frame.list, item.area, item.ring, &theme);
}
