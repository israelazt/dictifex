//! Painting the window: the painter of the kit, made for the window the first time and again
//! when it fails.

use std::time::{Duration, Instant};

use dictifex_domain::{log_error, log_info, log_warn};
use dictifex_platform::{Painted, Painter, LUCIDE};
use dictifex_ui::{tokens, view, Ctx};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Theme, Window};

use super::{App, Shown};

fn drop_painter(shown: &mut Shown) {
    if let Some(mut painter) = shown.painter.take() {
        painter.release_target();
    }
}

fn hwnd(window: &Window) -> Result<isize, String> {
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(handle.hwnd.get()),
        _ => Err("the window has no Win32 handle".into()),
    }
}

impl App {
    pub(super) fn paint(&mut self) {
        self.last_paint = Instant::now();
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
        let started = Instant::now();
        // The painter also measures the texts, so it is made before the view.
        if shown.painter.is_none() {
            match hwnd(&shown.window)
                .and_then(|h| Painter::for_window(h, size.width, size.height, Some(LUCIDE)))
            {
                Ok(painter) => shown.painter = Some(painter),
                Err(error) => return log_error!("the window could not be painted: {error}"),
            }
        }
        let Some(painter) = shown.painter.as_mut() else {
            return;
        };
        let system_light = shown.window.theme() == Some(Theme::Light);
        let (palette, own) = tokens::palettes(self.core.model().theme.is_light(system_light));
        let cx = Ctx {
            size: (size.width as i32, size.height as i32),
            scale: shown.window.scale_factor() as f32,
            palette,
            own,
            measure: &*painter,
            ui: &self.ui,
        };
        let building = Instant::now();
        self.frame = view(self.core.model(), &cx);
        let viewed = building.elapsed();
        let drawn = painter.present(&self.frame.list, palette.background);
        let total = started.elapsed();
        if moving {
            self.stats.add(total);
        }
        if total > Duration::from_millis(40) {
            log_warn!("slow frame: {viewed:?} building the view, {total:?} in all");
        }
        self.after_draw(drawn, (size.width, size.height));
    }

    /// Counts a frame, or throws the painter away so that the next one makes it again.
    fn after_draw(&mut self, drawn: Result<Painted, String>, size: (u32, u32)) {
        match drawn {
            // A frame equal to the one on screen counts as painted.
            Ok(_) => {
                self.frames += 1;
                if self.frames == 1 {
                    log_info!("first frame painted at {}x{}", size.0, size.1);
                }
            }
            Err(error) => {
                log_warn!("a frame failed: {error}");
                if let Some(shown) = self.shown.as_mut() {
                    drop_painter(shown);
                    shown.window.request_redraw();
                }
            }
        }
    }

    pub(super) fn resized(&mut self, width: u32, height: u32) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let Some(painter) = shown.painter.as_mut() else {
            return;
        };
        // A minimized window has no size: the buffers stay as they were.
        if width == 0 || height == 0 {
            return;
        }
        if let Err(error) = painter.resize(width, height) {
            log_warn!("the window could not be resized: {error}");
            drop_painter(shown);
        }
    }
}
