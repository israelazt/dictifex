//! The record mode: microphone, meter, recording and discarding.

use dictifex_domain::model::RecordingView;
use dictifex_domain::modes::Mode;
use dictifex_domain::texts;
use dictifex_domain::{log_info, log_warn};

use super::Core;

impl Core {
    pub(super) fn refresh_mics(&mut self) {
        self.model.mics = self.microphones.list().unwrap_or_else(|error| {
            log_warn!("no se pudo listar los micrófonos: {error}");
            Vec::new()
        });
        let remembered = self.settings.mic_id.clone();
        let usable = |id: &str| self.model.mics.iter().any(|m| m.id == id);
        self.model.mic = remembered
            .filter(|id| usable(id))
            .or_else(|| {
                self.model
                    .mics
                    .iter()
                    .find(|m| m.is_default)
                    .map(|m| m.id.clone())
            })
            .or_else(|| self.model.mics.first().map(|m| m.id.clone()));
    }

    /// Opens the microphone (the meter is always on in this mode) and shows the record mode.
    pub(super) fn enter_record_mode(&mut self) {
        self.playback_stop();
        self.model.mode = Mode::Grabar;
        self.model.open = None;
        self.model.next_number = self.project.next_number;
        self.refresh_takes();
        if let Some(mic) = self.model.mic.clone() {
            match self.capture.open(&mic) {
                Ok(info) => log_info!(
                    "micrófono abierto (dispositivo a {} Hz, RAW: {})",
                    info.device_rate,
                    info.raw
                ),
                Err(error) => {
                    log_warn!("no se pudo abrir el micrófono: {error}");
                    self.model.mic = None;
                }
            }
        }
    }

    /// The microphone went away: there is none until the user chooses one.
    pub(super) fn mic_gone(&mut self) {
        self.capture.close();
        self.model.mic = None;
        self.model.recording = None;
        self.refresh_mics_after_loss();
    }

    fn refresh_mics_after_loss(&mut self) {
        let was = self.settings.mic_id.take();
        self.refresh_mics();
        self.settings.mic_id = was;
        // The device that went away may still be listed for a moment: nothing is open now.
        self.model.mic = None;
    }

    pub(super) fn set_mode(&mut self, mode: Mode) {
        if self.record.is_recording() || mode == self.model.mode {
            return;
        }
        match (mode, self.project.latest().map(|t| t.id)) {
            (Mode::Editar, Some(id)) => self.open_take(id),
            (Mode::Editar, None) => {}
            (Mode::Grabar, _) => self.enter_record_mode(),
        }
    }

    pub(super) fn select_mic(&mut self, id: &str) {
        if !self.model.mics.iter().any(|m| m.id == id) || self.record.is_recording() {
            return;
        }
        self.settings.mic_id = Some(id.to_string());
        self.save_settings();
        self.model.mic = Some(id.to_string());
        if self.model.mode == Mode::Grabar {
            self.enter_record_mode();
        }
    }

    pub(super) fn test_level(&mut self) {
        self.toast(texts::toast::TEST_LEVEL);
    }

    pub(super) fn start_recording(&mut self) {
        if self.model.mode != Mode::Grabar || self.model.mic.is_none() || self.record.is_recording()
        {
            return;
        }
        let now = self.now_ms();
        match self.record.start(&self.project, now) {
            Ok(()) => self.refresh_recording(),
            Err(error) => log_warn!("no se pudo empezar a grabar: {error}"),
        }
    }

    pub(super) fn stop_recording(&mut self) {
        match self.record.stop(&mut self.project) {
            Ok(events) => events.into_iter().for_each(|e| self.handle(e)),
            Err(error) => log_warn!("no se pudo guardar la toma: {error}"),
        }
    }

    pub(super) fn discard_recording(&mut self) {
        match self.record.discard() {
            Ok(events) => events.into_iter().for_each(|e| self.handle(e)),
            Err(error) => log_warn!("no se pudo descartar la toma: {error}"),
        }
        self.model.next_number = self.project.next_number;
    }

    /// Keeps the recording view (clock and waveform) up to date.
    pub(super) fn refresh_recording(&mut self) {
        self.model.recording = self.record.peaks().map(|peaks| RecordingView {
            number: self.project.next_number,
            elapsed_samples: self.record.elapsed_samples(),
            peaks: peaks.clone(),
        });
    }

    /// A take was saved: the app goes to edit it.
    pub(super) fn finish_recording_view(&mut self, id: u32) {
        self.model.recording = None;
        self.open_take(id);
    }
}
