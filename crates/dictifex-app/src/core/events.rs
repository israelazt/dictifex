//! What the core does when a service reports something, and what a tick does.

use dictifex_domain::events::AppEvent;
use dictifex_domain::texts::toast;
use dictifex_domain::{log_error, log_warn};

use super::Core;

impl Core {
    /// Time passes: empties the capture, follows the calculation and the sound, and lets old
    /// notices go.
    pub(super) fn tick(&mut self) {
        let now = self.now_ms();
        self.model.now_ms = now;
        if self.model.toast.as_ref().is_some_and(|t| now >= t.until_ms) {
            self.model.toast = None;
        }
        self.poll_loading();
        self.pump_capture(now);
        self.follow_mic_level(now);
        for event in self.process.poll(now) {
            self.handle(event);
        }
        if self.playback.poll() {
            self.model.playing = false;
        }
        if self.model.open.is_some() {
            self.model.playing = self.playback.is_playing();
            self.model.position = self.playback.position();
        }
    }

    fn pump_capture(&mut self, now: u64) {
        let drained = self.capture.pump(now);
        if drained.meter_changed {
            self.model.meter = self.capture.meter().clone();
        }
        if self.record.is_recording() {
            match self.record.feed(&drained, now, &mut self.project) {
                Ok(events) => events.into_iter().for_each(|e| self.handle(e)),
                Err(error) => log_error!("no se pudo guardar la grabación: {error}"),
            }
            self.refresh_recording();
        } else if let Some(why) = drained.lost {
            log_warn!("el micrófono se perdió: {why}");
            self.mic_gone();
        }
    }

    pub(super) fn handle(&mut self, event: AppEvent) {
        match event {
            AppEvent::Meter => {}
            AppEvent::TakeSaved(n) => {
                self.toast(toast::saved(self.model.lang, n));
                self.finish_recording_view(n);
            }
            AppEvent::TakeDiscarded => {
                self.toast(toast::DISCARDED.get(self.model.lang));
                self.model.recording = None;
            }
            AppEvent::MicLost { saved } => {
                self.toast(toast::MIC_LOST.get(self.model.lang));
                self.mic_gone();
                if let Some(n) = saved {
                    self.finish_recording_view(n);
                }
            }
            AppEvent::WriteFailed { saved } => {
                self.toast(toast::WRITE_FAILED.get(self.model.lang));
                self.model.recording = None;
                if let Some(n) = saved {
                    self.finish_recording_view(n);
                }
            }
            AppEvent::TwoHours => self.toast(toast::TWO_HOURS.get(self.model.lang)),
            AppEvent::TakeDeleted(name) => self.toast(toast::deleted(self.model.lang, &name)),
            AppEvent::ProcessProgress(p) => self.model.processing = Some(p),
            AppEvent::ProcessDone(result) => self.clean_ready(result),
            AppEvent::ProcessFailed(error) => {
                log_error!("la versión limpia falló: {error}");
                self.model.processing = None;
            }
            AppEvent::Exported(file) => {
                self.toast(toast::exported(self.model.lang, &file));
                self.refresh_takes();
            }
        }
    }
}
