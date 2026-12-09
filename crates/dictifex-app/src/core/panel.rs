//! The takes panel: showing it, renaming and deleting.

use dictifex_domain::action::Action;
use dictifex_domain::log_warn;
use dictifex_domain::model::{Renaming, TakeRow};
use dictifex_domain::project::Project;

use super::Core;
use crate::takes_service::TakesError;

impl Core {
    pub(super) fn apply_to_panel(&mut self, action: Action) {
        match action {
            Action::TogglePanel => self.toggle_panel(),
            Action::SetNarrow(narrow) => self.set_narrow(narrow),
            Action::StartRename(id) => self.start_rename(id),
            Action::CommitRename(name) => self.commit_rename(&name),
            Action::CancelRename => self.model.renaming = None,
            Action::AskDelete(id) => self.ask_delete(id),
            Action::ConfirmDelete => self.confirm_delete(),
            Action::CancelDelete => self.model.confirm_delete = None,
            _ => {}
        }
    }

    /// Rebuilds the rows of the panel and the number of the next take.
    pub(super) fn refresh_takes(&mut self) {
        let open = self.model.open.as_ref().map(|o| o.id);
        self.model.takes = self
            .project
            .takes
            .iter()
            .map(|take| TakeRow {
                id: take.id,
                name: take.name.clone(),
                duration_samples: take.duration_samples,
                status: Project::status(take, open),
            })
            .collect();
        self.model.next_number = self.project.next_number;
    }

    /// In half a screen the takes are out of sight until asked for; back to a whole one, the
    /// panel is as it was left there.
    fn set_narrow(&mut self, narrow: bool) {
        if self.narrow != narrow {
            self.narrow = narrow;
            self.model.panel_open = !narrow && self.settings.panel_open;
        }
    }

    fn toggle_panel(&mut self) {
        self.model.panel_open = !self.model.panel_open;
        // What is done in half a screen does not change how a whole one is left.
        if self.narrow {
            return;
        }
        self.settings.panel_open = self.model.panel_open;
        self.save_settings();
    }

    fn start_rename(&mut self, id: u32) {
        if self.project.take(id).is_some() {
            self.model.confirm_delete = None;
            self.model.renaming = Some(Renaming { id, error: None });
        }
    }

    fn commit_rename(&mut self, name: &str) {
        let Some(id) = self.model.renaming.as_ref().map(|r| r.id) else {
            return;
        };
        match self.takes.rename(&mut self.project, id, name) {
            Ok(kept) => {
                self.model.renaming = None;
                if let Some(open) = self.model.open.as_mut().filter(|o| o.id == id) {
                    open.name = kept;
                }
                self.refresh_takes();
            }
            Err(TakesError::Name(error)) => {
                self.model.renaming = Some(Renaming {
                    id,
                    error: Some(error.text(self.model.lang).to_string()),
                });
            }
            Err(TakesError::System(error)) => log_warn!("no se pudo renombrar: {error}"),
        }
    }

    fn ask_delete(&mut self, id: u32) {
        if self.project.take(id).is_some() && !self.record.is_recording() {
            self.model.renaming = None;
            self.model.confirm_delete = Some(id);
        }
    }

    fn confirm_delete(&mut self) {
        let Some(id) = self.model.confirm_delete.take() else {
            return;
        };
        let was_open = self.model.open.as_ref().is_some_and(|o| o.id == id);
        if was_open {
            self.playback_stop();
        }
        match self.takes.delete(&mut self.project, id) {
            Ok(events) => events.into_iter().for_each(|e| self.handle(e)),
            Err(error) => {
                log_warn!("no se pudo borrar la toma: {error}");
                return;
            }
        }
        self.refresh_takes();
        if was_open {
            match self.project.latest().map(|t| t.id) {
                Some(next) => self.open_take(next),
                None => self.enter_record_mode(),
            }
        }
    }
}
