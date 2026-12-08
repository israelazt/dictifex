//! The edit mode: opening a take, the two cards, listening and exporting.

use std::sync::Arc;

use dictifex_domain::choices::{CharacterChoice, EchoChoice, NoiseChoice, VolumeChoice};
use dictifex_domain::events::CleanResult;
use dictifex_domain::local_date::recorded_phrase;
use dictifex_domain::log_warn;
use dictifex_domain::model::OpenView;
use dictifex_domain::modes::{Listen, Mode};
use dictifex_domain::peaks::Peaks;
use dictifex_domain::ports::LocalTime as _;
use dictifex_domain::take::Take;
use dictifex_domain::texts::edit;
use dictifex_domain::timecode;

use super::Core;
use crate::process_service::ProcessSettings;
use crate::takes_service::{OpenJob, OpenTake};

/// The rate every take is recorded at (D3).
const RATE: u32 = 48_000;

impl Core {
    /// Opens take `id` in the edit mode: its title shows at once and its audio is read on another
    /// thread (see [`Core::take_loaded`]).
    pub(super) fn open_take(&mut self, id: u32) {
        if self.record.is_recording() {
            return;
        }
        let job = match self.takes.open_in_background(&self.project, id) {
            Ok(job) => job,
            Err(error) => {
                log_warn!("no se pudo abrir la toma {id}: {error}");
                return;
            }
        };
        let Some(take) = self.project.take(id).cloned() else {
            return;
        };
        self.capture.close();
        self.playback_stop();
        // What was being calculated for the take that was open must not arrive in this one.
        self.process.close();
        self.clean = None;
        self.export_when_ready = false;
        self.model.open = Some(OpenView {
            id,
            name: take.name.clone(),
            subtitle: self.subtitle(&take),
            duration_samples: take.duration_samples,
            rate: RATE,
            peaks: Arc::new(Peaks::default()),
            clean_peaks: None,
            noise_distance: None,
        });
        self.model.mode = Mode::Editar;
        self.model.listen = Listen::Limpio;
        self.model.playing = false;
        self.model.position = 0;
        self.model.processing = None;
        self.model.too_quiet = false;
        self.model.noise_range = None;
        self.model.noise_available = false;
        self.model.noise = take.noise;
        self.model.echo = take.echo;
        self.model.character = take.character;
        self.model.volume = take.volume;
        self.model.loading = true;
        self.loading = Some(job);
        self.refresh_takes();
    }

    /// What goes under the name of an open take: how long it is and when it was recorded.
    pub(super) fn subtitle(&self, take: &Take) -> String {
        let lang = self.model.lang;
        let when = recorded_phrase(lang, self.time.now(), take.recorded_at);
        let length = timecode::short(take.duration_samples, RATE);
        edit::subtitle(lang, &length, &when)
    }

    /// Whether a take is still being read from disk.
    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Looks for the take that was being read: when it is there, it is drawn, heard and
    /// calculated.
    pub(super) fn poll_loading(&mut self) {
        let Some(result) = self.loading.as_ref().and_then(OpenJob::poll) else {
            return;
        };
        let job = self.loading.take();
        self.model.loading = false;
        match result {
            Ok(open) if job.as_ref().is_some_and(|j| j.id == open.id) => self.take_loaded(open),
            Ok(_) => {}
            Err(error) => {
                log_warn!("no se pudo abrir la toma: {error}");
                self.model.open = None;
            }
        }
    }

    fn take_loaded(&mut self, open: OpenTake) {
        let Some(take) = self.project.take(open.id).cloned() else {
            return;
        };
        if let Err(error) =
            self.playback
                .load(open.audio.rate, Arc::clone(&open.audio.samples), None)
        {
            log_warn!("no se pudo preparar la reproducción: {error}");
        }
        self.process.open(open.audio.clone());
        if let Some(view) = self.model.open.as_mut() {
            view.rate = open.audio.rate;
            view.peaks = Arc::new(open.peaks);
        }
        self.model.noise_range = self.process.noise_range();
        self.model.noise_available = self.process.noise_available();
        self.sync_choices(take.noise, take.echo, take.character, take.volume);
        let now = self.now_ms();
        self.process.request_now(self.process_settings(), now);
    }

    fn sync_choices(
        &mut self,
        noise: NoiseChoice,
        echo: EchoChoice,
        character: CharacterChoice,
        volume: VolumeChoice,
    ) {
        let settings = self.process.effective(ProcessSettings {
            noise,
            echo,
            character,
            volume,
        });
        self.model.noise = settings.noise;
        self.model.echo = settings.echo;
        self.model.character = settings.character;
        self.model.volume = settings.volume;
    }

    fn process_settings(&self) -> ProcessSettings {
        ProcessSettings {
            noise: self.model.noise,
            echo: self.model.echo,
            character: self.model.character,
            volume: self.model.volume,
        }
    }

    pub(super) fn set_noise(&mut self, choice: NoiseChoice) {
        let Some(id) = self.model.open.as_ref().map(|o| o.id) else {
            return;
        };
        if choice.removes_noise() && !self.model.noise_available {
            return;
        }
        if let Some(take) = self.project.take_mut(id) {
            take.noise = choice;
        }
        self.save_project();
        self.model.noise = choice;
        self.recalculate();
    }

    pub(super) fn set_echo(&mut self, choice: EchoChoice) {
        let Some(id) = self.model.open.as_ref().map(|o| o.id) else {
            return;
        };
        if let Some(take) = self.project.take_mut(id) {
            take.echo = choice;
        }
        self.save_project();
        self.model.echo = choice;
        self.recalculate();
    }

    pub(super) fn set_character(&mut self, choice: CharacterChoice) {
        let Some(id) = self.model.open.as_ref().map(|o| o.id) else {
            return;
        };
        if let Some(take) = self.project.take_mut(id) {
            take.character = choice;
        }
        self.save_project();
        self.model.character = choice;
        self.recalculate();
    }

    pub(super) fn set_volume(&mut self, choice: VolumeChoice) {
        let Some(id) = self.model.open.as_ref().map(|o| o.id) else {
            return;
        };
        if let Some(take) = self.project.take_mut(id) {
            take.volume = choice;
        }
        self.save_project();
        self.model.volume = choice;
        self.recalculate();
    }

    fn recalculate(&mut self) {
        let now = self.now_ms();
        self.process.request(self.process_settings(), now);
    }

    pub(super) fn set_listen(&mut self, listen: Listen) {
        self.model.listen = listen;
        self.playback.listen(listen);
    }

    pub(super) fn toggle_play(&mut self) {
        if self.model.open.is_none() {
            return;
        }
        if let Err(error) = self.playback.toggle() {
            log_warn!("no se pudo reproducir: {error}");
        }
        self.model.playing = self.playback.is_playing();
    }

    pub(super) fn seek(&mut self, sample: usize) {
        if self.model.open.is_none() {
            return;
        }
        if let Err(error) = self.playback.seek(sample) {
            log_warn!("no se pudo mover el cabezal: {error}");
        }
        self.model.position = self.playback.position();
    }

    /// The playback stops (leaving a mode or a take).
    pub(super) fn playback_stop(&mut self) {
        if self.playback.is_playing() {
            let _ = self.playback.toggle();
        }
        self.model.playing = false;
    }

    /// The clean version arrived: it is drawn and heard, and a waiting export goes on.
    pub(super) fn clean_ready(&mut self, result: CleanResult) {
        self.model.processing = None;
        self.model.too_quiet = result.gain_capped;
        if let Some(open) = self.model.open.as_mut() {
            open.clean_peaks = Some(Arc::clone(&result.peaks));
            open.noise_distance = result.noise_distance;
        }
        if let Err(error) = self.playback.set_clean(
            Arc::clone(&result.samples),
            (result.original_gain_db, result.clean_gain_db),
        ) {
            log_warn!("no se pudo cambiar a la versión limpia: {error}");
        }
        self.clean = Some(result);
        if self.export_when_ready {
            self.export_when_ready = false;
            self.export_now();
        }
    }

    /// "Exportar": waits for the calculation if it is still running (D16).
    pub(super) fn export(&mut self) {
        if self.model.open.is_none() {
            return;
        }
        if self.process.is_busy() || self.clean.is_none() {
            self.export_when_ready = true;
        } else {
            self.export_now();
        }
    }

    fn export_now(&mut self) {
        let (Some(id), Some(clean)) = (self.model.open.as_ref().map(|o| o.id), self.clean.as_ref())
        else {
            return;
        };
        let samples = Arc::clone(&clean.samples);
        let volume = self.model.volume;
        match self
            .export
            .export(&mut self.project, &mut self.settings, id, samples, volume)
        {
            Ok(events) => events.into_iter().for_each(|e| self.handle(e)),
            Err(error) => log_warn!("no se pudo exportar: {error}"),
        }
    }
}
