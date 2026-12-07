//! The window: winit's events go to the interface and the core, and what they answer goes back to
//! the real window and the painter. No decisions: the rules live in the core and the domain.

mod input;
mod parts;

use std::rc::Rc;
use std::time::{Duration, Instant};

use dictifex_app::core::Core;
use dictifex_domain::action::Action;
use dictifex_domain::draw::Rect;
use dictifex_domain::modes::Mode;
use dictifex_domain::settings::MIN_WINDOW;
use dictifex_domain::{log_error, log_info, log_warn};
use dictifex_platform::{Fonts, WindowRenderer};
use dictifex_ui::{
    seek_sample, slider_level, tokens, view, Ctx, Frame, Target, UiState, WindowButton,
};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::ModifiersState;
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{CursorIcon, Window, WindowId};

/// How often the core is ticked while something moves: about 30 times a second (V19).
const TICK: Duration = Duration::from_millis(33);
/// Two clicks on the bar this close in time maximize the window.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// Opens the window and stays until it is closed.
pub fn run() -> Result<(), String> {
    let core = Core::new(parts::ports()?)?;
    let events = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
    events.set_control_flow(ControlFlow::Wait);
    let fonts = Rc::new(Fonts::new()?);
    let mut app = App {
        core,
        fonts,
        ui: UiState::default(),
        frame: Frame::default(),
        shown: None,
        modifiers: ModifiersState::empty(),
        last_click: None,
        sliding: None,
        next_tick: Instant::now(),
        ticks: 0,
        frames: 0,
        stats: parts::Stats::new(),
        last_tick: Instant::now(),
    };
    let result = events
        .run_app(&mut app)
        .map_err(|e| format!("the event loop stopped: {e}"));
    log_info!("window closed after {} frames drawn", app.frames);
    result
}

struct Shown {
    window: Window,
    renderer: Option<WindowRenderer>,
}

struct App {
    core: Core,
    fonts: Rc<Fonts>,
    ui: UiState,
    /// The last frame painted: what a click means is read from it.
    frame: Frame,
    shown: Option<Shown>,
    modifiers: ModifiersState,
    last_click: Option<Instant>,
    /// The line of the volume slider while it is being dragged.
    sliding: Option<Rect>,
    next_tick: Instant,
    ticks: u64,
    frames: u64,
    stats: parts::Stats,
    last_tick: Instant,
}

fn hwnd(window: &Window) -> Result<isize, String> {
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(handle.hwnd.get()),
        _ => Err("the window has no Win32 handle".into()),
    }
}

impl App {
    fn window(&self) -> Option<&Window> {
        self.shown.as_ref().map(|s| &s.window)
    }

    fn redraw(&self) {
        if let Some(window) = self.window() {
            window.request_redraw();
        }
    }

    /// Does what the interface asked of the core.
    fn apply(&mut self, action: Action) {
        let take_name = |id: u32, core: &Core| {
            core.model()
                .takes
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.name.clone())
        };
        if let Action::StartRename(id) = &action {
            self.ui.rename_text = take_name(*id, &self.core).unwrap_or_default();
        }
        self.ui.mic_list_open = false;
        self.core.apply(action);
        self.redraw();
    }

    /// Whether anything on screen moves by itself: then the core is ticked.
    fn moving(&self) -> bool {
        let m = self.core.model();
        m.mode == Mode::Grabar
            || m.playing
            || m.processing.is_some()
            || m.loading
            || m.toast.is_some()
    }

    fn paint(&mut self) {
        // What moves by itself is brought up to date right before it is drawn.
        if self.moving() && self.last_tick.elapsed() >= Duration::from_millis(8) {
            self.tick();
        }
        let moving = self.moving();
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let size = shown.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let scale = shown.window.scale_factor() as f32;
        let cx = Ctx {
            size: (size.width as i32, size.height as i32),
            scale,
            palette: &tokens::DARK,
            measure: &*self.fonts,
            ui: &self.ui,
        };
        let started = Instant::now();
        self.frame = view(self.core.model(), &cx);
        let viewed = started.elapsed();
        if shown.renderer.is_none() {
            match hwnd(&shown.window).and_then(|h| {
                WindowRenderer::new(h, size.width, size.height, Rc::clone(&self.fonts))
            }) {
                Ok(renderer) => shown.renderer = Some(renderer),
                Err(error) => return log_error!("the window could not be painted: {error}"),
            }
        }
        let Some(renderer) = shown.renderer.as_mut() else {
            return;
        };
        let drawn = renderer.draw(&self.frame.list);
        let total = started.elapsed();
        if moving {
            self.stats.add(total);
        }
        if total > Duration::from_millis(40) {
            log_warn!("slow frame: {viewed:?} building the view, {total:?} in all");
        }
        self.after_draw(drawn, (size.width, size.height));
    }

    /// Counts a frame, or throws the painter away when the system asks for a new one.
    fn after_draw(&mut self, drawn: Result<(), String>, size: (u32, u32)) {
        match drawn {
            Ok(()) => {
                self.frames += 1;
                if self.frames == 1 {
                    log_info!("first frame painted at {}x{}", size.0, size.1);
                }
            }
            Err(error) => {
                if error != "recreate" {
                    log_warn!("a frame failed: {error}");
                }
                if let Some(shown) = self.shown.as_mut() {
                    shown.renderer = None;
                    shown.window.request_redraw();
                }
            }
        }
    }

    fn click(&mut self, event_loop: &ActiveEventLoop, x: i32, y: i32) {
        let Some(window) = self.window() else { return };
        if let Some(direction) = input::resize_edge(window, x, y) {
            let _ = window.drag_resize_window(direction);
            return;
        }
        let was_open = self.ui.mic_list_open;
        let target = self.frame.target_at(x, y).cloned();
        match target {
            Some(Target::Do(action)) => self.apply(action),
            Some(Target::Seek { area, total }) => {
                self.apply(Action::Seek(seek_sample(area, total, x)));
            }
            Some(Target::Level { track }) => {
                self.sliding = Some(track);
                self.apply(Action::SetMicLevel(slider_level(track, x)));
            }
            Some(Target::ToggleMicList) => {
                self.ui.mic_list_open = !was_open;
                self.redraw();
            }
            Some(Target::DragWindow) => self.drag(),
            Some(Target::Window(button)) => self.window_button(event_loop, button),
            Some(Target::Nothing) | None => {
                self.ui.mic_list_open = false;
                self.redraw();
            }
        }
    }

    fn drag(&mut self) {
        let double = self
            .last_click
            .is_some_and(|at| at.elapsed() < DOUBLE_CLICK);
        self.last_click = Some(Instant::now());
        let Some(window) = self.window() else { return };
        if double {
            window.set_maximized(!window.is_maximized());
        } else {
            let _ = window.drag_window();
        }
    }

    fn window_button(&mut self, event_loop: &ActiveEventLoop, button: WindowButton) {
        let Some(window) = self.window() else { return };
        match button {
            WindowButton::Minimize => window.set_minimized(true),
            WindowButton::ToggleMaximize => window.set_maximized(!window.is_maximized()),
            WindowButton::Close => self.close(event_loop),
        }
    }

    /// Closing while recording stops and keeps the take (D17).
    fn close(&mut self, event_loop: &ActiveEventLoop) {
        if self.core.model().recording.is_some() {
            self.core.apply(Action::StopRecording);
        }
        if let Some(size) = self.window().and_then(parts::remembered_size) {
            self.core.apply(Action::WindowClosed { size });
        }
        event_loop.exit();
    }

    fn tick(&mut self) {
        self.last_tick = Instant::now();
        self.core.apply(Action::Tick);
        self.ticks += 1;
        // Anything that changes by itself repaints; a quiet window checks now and then.
        if self.moving() || self.ticks.is_multiple_of(10) {
            self.redraw();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_some() {
            return;
        }
        let (width, height) = parts::first_size(event_loop, self.core.saved_window_size());
        let attributes = Window::default_attributes()
            .with_title("Dictifex")
            .with_inner_size(LogicalSize::new(f64::from(width), f64::from(height)))
            .with_min_inner_size(LogicalSize::new(
                f64::from(MIN_WINDOW.0),
                f64::from(MIN_WINDOW.1),
            ))
            .with_decorations(false)
            .with_undecorated_shadow(true)
            .with_visible(true);
        match event_loop.create_window(attributes) {
            Ok(window) => {
                window.request_redraw();
                self.shown = Some(Shown {
                    window,
                    renderer: None,
                });
            }
            Err(error) => {
                log_error!("no window: {error}");
                event_loop.exit();
            }
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            self.tick();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.moving() {
            // Drawing waits for the screen's refresh, which sets the pace: smooth, and idle between.
            self.redraw();
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            self.next_tick = Instant::now() + TICK;
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.close(event_loop),
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.shown.as_mut().and_then(|s| s.renderer.as_mut()) {
                    let _ = renderer.resize(size.width, size.height);
                }
                self.ui.maximized = self.window().is_some_and(Window::is_maximized);
                self.redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => self.moved(position),
            WindowEvent::CursorLeft { .. } => {
                self.ui.pointer = None;
                self.redraw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some((x, y)) = self.ui.pointer {
                    self.click(event_loop, x, y);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => self.sliding = None,
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(event_loop, &event);
            }
            _ => {}
        }
    }
}

impl App {
    /// The wheel scrolls the main column when it does not fit (V7).
    fn wheel(&mut self, delta: MouseScrollDelta) {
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

    fn moved(&mut self, position: PhysicalPosition<f64>) {
        let (x, y) = (position.x as i32, position.y as i32);
        let before = self
            .ui
            .pointer
            .and_then(|(px, py)| self.frame.target_at(px, py).cloned());
        let after = self.frame.target_at(x, y).cloned();
        self.ui.pointer = Some((x, y));
        if let Some(track) = self.sliding {
            self.apply(Action::SetMicLevel(slider_level(track, x)));
            return;
        }
        if let Some(window) = self.window() {
            let icon = input::resize_edge(window, x, y).map_or_else(
                || {
                    if self.frame.is_clickable_at(x, y) {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    }
                },
                input::cursor_for,
            );
            window.set_cursor(icon);
        }
        // Only what is under the pointer changing is worth a new frame.
        if before != after {
            self.redraw();
        }
    }

    fn key(&mut self, event_loop: &ActiveEventLoop, event: &winit::event::KeyEvent) {
        if let Some(action) =
            input::shortcut(self.core.model(), &mut self.ui, self.modifiers, event)
        {
            self.apply(action);
        } else {
            self.redraw();
        }
        let _ = event_loop;
    }
}
