//! The keyboard and the wheel on the window: the shortcuts, `Tab` and the arrows (V16) and the
//! scroll of the main column (V7).

use dictifex_ui::keys::{self, Nav, Outcome};
use winit::event::MouseScrollDelta;
use winit::event_loop::ActiveEventLoop;

use super::{input, App};

impl App {
    /// The wheel scrolls the main column when it does not fit (V7).
    pub(super) fn wheel(&mut self, delta: MouseScrollDelta) {
        let step = match delta {
            MouseScrollDelta::LineDelta(_, lines) => {
                lines * 3.0 * 16.0 * self.window().map_or(1.0, |w| w.scale_factor() as f32)
            }
            MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32,
        };
        let scroll = (self.ui.scroll_px - step.round() as i32).clamp(0, self.frame.scroll_max);
        if scroll != self.ui.scroll_px {
            self.ui.scroll_px = scroll;
            self.redraw();
        }
    }

    pub(super) fn key(&mut self, event_loop: &ActiveEventLoop, event: &winit::event::KeyEvent) {
        if self.navigate(event_loop, event) {
            return;
        }
        if let Some(action) =
            input::shortcut(self.core.model(), &mut self.ui, self.modifiers, event)
        {
            self.apply(action);
        } else {
            self.redraw();
        }
    }

    /// `Tab`, the arrows and `Enter`/`Space` on the control with the focus (V16). `false` when the
    /// key is not for the interface, so that the shortcuts see it.
    fn navigate(&mut self, event_loop: &ActiveEventLoop, event: &winit::event::KeyEvent) -> bool {
        let Some(nav) = input::navigation(self.core.model(), event) else {
            return false;
        };
        // Without a focus, Space still listens or pauses.
        if nav == Nav::Press && !keys::has_focus(&self.ui) {
            return false;
        }
        let shift = self.modifiers.shift_key();
        let outcome = keys::navigate(nav, shift, self.core.model(), &self.frame, &mut self.ui);
        match outcome {
            Outcome::Do(action) => self.apply(action),
            Outcome::Window(button) => self.window_button(event_loop, button),
            Outcome::ToggleMicList => {
                self.ui.mic_list_open = !self.ui.mic_list_open;
                self.redraw();
            }
            Outcome::Nothing => self.redraw(),
        }
        true
    }
}
