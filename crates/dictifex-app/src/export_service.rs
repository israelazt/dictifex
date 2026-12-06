//! Exports the clean version of a take to a WAV the user chooses (P7, D3). The original is
//! never written: this service has no access to the take files at all.

use std::path::Path;
use std::sync::Arc;

use dictifex_domain::audio::Audio;
use dictifex_domain::choices::VolumeChoice;
use dictifex_domain::events::AppEvent;
use dictifex_domain::ports::{Exporter, ProjectStore, SaveDialog};
use dictifex_domain::project::Project;
use dictifex_domain::settings::Settings;
use dictifex_domain::take::ExportInfo;

/// The sample rate of what is exported.
const RATE: u32 = 48_000;

pub struct ExportService {
    dialog: Box<dyn SaveDialog>,
    exporter: Box<dyn Exporter>,
    store: Box<dyn ProjectStore>,
}

impl ExportService {
    pub fn new(
        dialog: Box<dyn SaveDialog>,
        exporter: Box<dyn Exporter>,
        store: Box<dyn ProjectStore>,
    ) -> Self {
        Self {
            dialog,
            exporter,
            store,
        }
    }

    /// Asks where to save the clean audio of take `id` and writes it there. If the user cancels,
    /// nothing happens and there is no notice.
    pub fn export(
        &mut self,
        project: &mut Project,
        settings: &mut Settings,
        id: u32,
        clean: Arc<[f32]>,
        volume: VolumeChoice,
    ) -> Result<Vec<AppEvent>, String> {
        let name = project.take(id).ok_or("la toma no existe")?.name.clone();
        let start = settings.export_dir.as_deref().map(Path::new);
        let Some(path) = self.dialog.ask(&format!("{name}.wav"), start) else {
            return Ok(Vec::new());
        };
        self.exporter.write(
            &path,
            &Audio {
                rate: RATE,
                samples: clean,
            },
        )?;
        if let Some(take) = project.take_mut(id) {
            take.last_export = Some(ExportInfo { volume });
        }
        self.store.save_project(project)?;
        if let Some(dir) = path.parent() {
            settings.export_dir = Some(dir.display().to_string());
            self.store.save_settings(settings)?;
        }
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(vec![AppEvent::Exported(file)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeExporter, FakeSaveDialog, FakeStore};
    use dictifex_domain::local_date::LocalDateTime;
    use std::path::PathBuf;

    struct Rig {
        service: ExportService,
        dialog: FakeSaveDialog,
        exporter: FakeExporter,
        store: FakeStore,
        project: Project,
        settings: Settings,
    }

    fn rig() -> Rig {
        let mut project = Project::default();
        project.new_take(
            LocalDateTime {
                year: 2026,
                month: 12,
                day: 5,
                hour: 10,
                minute: 24,
            },
            1000,
        );
        let (dialog, exporter, store) = (
            FakeSaveDialog::default(),
            FakeExporter::default(),
            FakeStore::default(),
        );
        Rig {
            service: ExportService::new(
                Box::new(dialog.clone()),
                Box::new(exporter.clone()),
                Box::new(store.clone()),
            ),
            dialog,
            exporter,
            store,
            project,
            settings: Settings::default(),
        }
    }

    fn export(rig: &mut Rig, volume: VolumeChoice) -> Result<Vec<AppEvent>, String> {
        rig.service.export(
            &mut rig.project,
            &mut rig.settings,
            1,
            Arc::from(vec![0.1; 1000]),
            volume,
        )
    }

    #[test]
    fn it_writes_the_clean_audio_where_the_user_chose_and_says_so() {
        let mut rig = rig();
        rig.dialog
            .answer(Some(PathBuf::from("C:/Audio/Toma 1.wav")));
        let events = export(&mut rig, VolumeChoice::Video).unwrap();
        assert_eq!(events, vec![AppEvent::Exported("Toma 1.wav".into())]);
        assert_eq!(
            rig.exporter.written(),
            vec![(PathBuf::from("C:/Audio/Toma 1.wav"), 1000)]
        );
        assert_eq!(rig.dialog.asked(), vec![("Toma 1.wav".to_string(), None)]);
    }

    #[test]
    fn the_take_remembers_the_target_and_the_folder_is_remembered() {
        let mut rig = rig();
        rig.dialog
            .answer(Some(PathBuf::from("C:/Audio/Toma 1.wav")));
        export(&mut rig, VolumeChoice::Emision).unwrap();
        let take = rig.store.project().takes[0].clone();
        assert_eq!(
            take.last_export,
            Some(ExportInfo {
                volume: VolumeChoice::Emision
            })
        );
        assert!(rig
            .store
            .settings()
            .export_dir
            .unwrap()
            .replace('\\', "/")
            .ends_with("C:/Audio"));
        // The next time the dialog starts in that folder.
        rig.dialog.answer(None);
        export(&mut rig, VolumeChoice::Emision).unwrap();
        assert!(rig.dialog.asked()[1].1.is_some());
    }

    #[test]
    fn cancelling_changes_nothing_and_gives_no_notice() {
        let mut rig = rig();
        rig.dialog.answer(None);
        assert_eq!(export(&mut rig, VolumeChoice::Video).unwrap(), vec![]);
        assert!(rig.exporter.written().is_empty());
        assert_eq!(rig.store.saves(), (0, 0));
        assert_eq!(rig.project.takes[0].last_export, None);
    }

    #[test]
    fn a_write_that_fails_is_an_error_and_the_take_is_not_marked() {
        let mut rig = rig();
        rig.dialog
            .answer(Some(PathBuf::from("C:/Audio/Toma 1.wav")));
        rig.exporter.fail_next("disco lleno");
        assert_eq!(
            export(&mut rig, VolumeChoice::Video),
            Err("disco lleno".to_string())
        );
        assert_eq!(rig.project.takes[0].last_export, None);
    }

    #[test]
    fn a_take_that_does_not_exist_is_an_error() {
        let mut rig = rig();
        let result = rig.service.export(
            &mut rig.project,
            &mut rig.settings,
            9,
            Arc::from(vec![]),
            VolumeChoice::Video,
        );
        assert!(result.is_err());
    }
}
