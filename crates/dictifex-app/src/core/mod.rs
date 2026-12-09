//! The core: it owns the services and the `Model`, and turns each `Action` into calls to the
//! services. It decides nothing by itself; the rules live in the domain and the services.

mod editing;
mod events;
mod panel;
mod recording;
mod settings;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;

use dictifex_domain::action::Action;
use dictifex_domain::events::CleanResult;
use dictifex_domain::i18n::Lang;
use dictifex_domain::model::{Model, Toast};
use dictifex_domain::ports::{
    Capture, Clock, Exporter, LocalTime, MicLevel, Microphones, Player, ProjectStore, SaveDialog,
    TakeFiles,
};
use dictifex_domain::project::Project;
use dictifex_domain::settings::Settings;
use dictifex_domain::{log_info, log_warn};

use crate::capture_service::CaptureService;
use crate::export_service::ExportService;
use crate::playback_service::PlaybackService;
use crate::process_service::ProcessService;
use crate::record_service::RecordService;
use crate::shared::{SharedFiles, SharedStore, SharedTime};
use crate::takes_service::{OpenJob, TakesService};

/// How long a short notice stays on screen.
const TOAST_MS: u64 = 2400;

/// The real (or fake) adapters of every port.
pub struct Ports {
    pub clock: Box<dyn Clock>,
    pub time: Box<dyn LocalTime>,
    pub microphones: Box<dyn Microphones>,
    pub mic_level: Box<dyn MicLevel>,
    pub capture: Box<dyn Capture>,
    pub files: Box<dyn TakeFiles>,
    pub exporter: Box<dyn Exporter>,
    pub player: Box<dyn Player>,
    pub store: Box<dyn ProjectStore>,
    pub dialog: Box<dyn SaveDialog>,
    /// The language of Windows, which "automatic" means.
    pub system_lang: Lang,
}

pub struct Core {
    clock: Box<dyn Clock>,
    time: SharedTime,
    microphones: Box<dyn Microphones>,
    mic_level: Box<dyn MicLevel>,
    /// When the volume of the microphone was last read from the system.
    level_read_ms: u64,
    store: SharedStore,
    capture: CaptureService,
    record: RecordService,
    takes: TakesService,
    process: ProcessService,
    playback: PlaybackService,
    export: ExportService,
    project: Project,
    settings: Settings,
    system_lang: Lang,
    model: Model,
    /// The last clean version computed for the open take.
    clean: Option<CleanResult>,
    /// "Exportar" was pressed while the clean version was still being computed.
    export_when_ready: bool,
    /// The take that is being read from disk.
    loading: Option<OpenJob>,
    /// The window has the shape of half a screen.
    narrow: bool,
}

impl Core {
    /// Starts the app: loads the settings and the project, recovers unfinished recordings and
    /// chooses the first mode (P10).
    pub fn new(ports: Ports) -> Result<Self, String> {
        let files = SharedFiles::new(ports.files);
        let store = SharedStore::new(ports.store);
        let time = SharedTime::new(ports.time);
        let mut takes = TakesService::new(
            Box::new(files.clone()),
            Box::new(store.clone()),
            Box::new(time.clone()),
        );
        let (project, recovered) = takes.load()?;
        if recovered > 0 {
            log_info!("{recovered} toma(s) recuperada(s) al abrir");
        }
        let settings = store.load_settings().unwrap_or_else(|error| {
            log_warn!("no se pudieron leer los ajustes: {error}");
            Settings::default()
        });
        let mut core = Self {
            clock: ports.clock,
            time: time.clone(),
            microphones: ports.microphones,
            mic_level: ports.mic_level,
            level_read_ms: 0,
            store: store.clone(),
            capture: CaptureService::new(ports.capture),
            record: RecordService::new(Box::new(files), Box::new(store.clone()), Box::new(time)),
            takes,
            process: ProcessService::default(),
            playback: PlaybackService::new(ports.player),
            export: ExportService::new(ports.dialog, ports.exporter, Box::new(store)),
            project,
            settings,
            system_lang: ports.system_lang,
            model: Model::default(),
            clean: None,
            export_when_ready: false,
            loading: None,
            narrow: false,
        };
        core.start();
        Ok(core)
    }

    /// What the window paints.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The milliseconds on the clock of the app.
    pub fn now_ms(&self) -> u64 {
        u64::try_from(self.clock.monotonic().as_millis()).unwrap_or(u64::MAX)
    }

    /// Does what the interface asked. It only delegates.
    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Tick => self.tick(),
            Action::SetMode(mode) => self.set_mode(mode),
            Action::StartRecording => self.start_recording(),
            Action::StopRecording => self.stop_recording(),
            Action::DiscardRecording => self.discard_recording(),
            Action::TestLevel => self.test_level(),
            Action::SelectMic(id) => self.select_mic(&id),
            Action::SetMicLevel(level) => self.set_mic_level(level),
            Action::OpenTake(id) => self.open_take(id),
            Action::WindowClosed { size } => {
                self.settings.window_size = Some(size);
                self.save_settings();
            }
            Action::SetNoise(choice) => self.set_noise(choice),
            Action::SetEcho(choice) => self.set_echo(choice),
            Action::SetCharacter(choice) => self.set_character(choice),
            Action::SetVolume(choice) => self.set_volume(choice),
            Action::SetListen(listen) => self.set_listen(listen),
            Action::TogglePlay => self.toggle_play(),
            Action::Seek(sample) => self.seek(sample),
            Action::Export => self.export(),
            Action::SetTheme(theme) => self.set_theme(theme),
            Action::SetLanguage(language) => self.set_language(language),
            other => self.apply_to_panel(other),
        }
    }

    fn start(&mut self) {
        self.show_look();
        self.model.project_name.clone_from(&self.project.name);
        self.model.panel_open = self.settings.panel_open;
        self.refresh_mics();
        match self.project.latest().map(|t| t.id) {
            Some(id) => self.open_take(id),
            None => self.enter_record_mode(),
        }
    }

    /// Shows `text` as a short notice.
    fn toast(&mut self, text: impl Into<String>) {
        let until_ms = self.now_ms() + TOAST_MS;
        self.model.toast = Some(Toast {
            text: text.into(),
            until_ms,
        });
    }

    fn save_project(&mut self) {
        use dictifex_domain::ports::ProjectStore as _;
        if let Err(error) = self.store.save_project(&self.project) {
            log_warn!("no se pudo guardar el proyecto: {error}");
        }
    }

    /// The size the window was last closed at, if there is one.
    pub fn saved_window_size(&self) -> Option<(u32, u32)> {
        self.settings.window_size
    }

    fn save_settings(&mut self) {
        use dictifex_domain::ports::ProjectStore as _;
        if let Err(error) = self.store.save_settings(&self.settings) {
            log_warn!("no se pudieron guardar los ajustes: {error}");
        }
    }
}
