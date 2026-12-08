//! The project: its takes and the number of the next one (P1, P3).

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::local_date::LocalDateTime;
use crate::take::{Take, TakeStatus};
use crate::take_name::{self, NameError};

/// The name of the only project of the first version.
pub const DEFAULT_NAME: &str = "Mis tomas";

/// The project as it is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub name: String,
    /// The number the next take gets; it only grows, so numbers are never reused.
    pub next_number: u32,
    pub takes: Vec<Take>,
    /// The language new takes are named in. It follows the interface and is not saved.
    #[serde(skip)]
    pub lang: Lang,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: DEFAULT_NAME.to_string(),
            next_number: 1,
            takes: Vec::new(),
            lang: Lang::default(),
        }
    }
}

impl Eq for Take {}

/// The file of take `number`.
pub fn take_file(number: u32) -> String {
    format!("toma-{number:04}.wav")
}

impl Project {
    /// The default name of take `number`.
    pub fn default_name(lang: Lang, number: u32) -> String {
        match lang {
            Lang::Es => format!("Toma {number}"),
            Lang::En => format!("Take {number}"),
        }
    }

    /// Adds a take that was recorded at `recorded_at`, and returns it.
    pub fn new_take(&mut self, recorded_at: LocalDateTime, duration_samples: u64) -> Take {
        let number = self.next_number;
        self.next_number += 1;
        let take = Take {
            id: number,
            number,
            name: Self::default_name(self.lang, number),
            file: take_file(number),
            duration_samples,
            recorded_at,
            ..Take::default()
        };
        self.takes.push(take.clone());
        take
    }

    pub fn take(&self, id: u32) -> Option<&Take> {
        self.takes.iter().find(|t| t.id == id)
    }

    pub fn take_mut(&mut self, id: u32) -> Option<&mut Take> {
        self.takes.iter_mut().find(|t| t.id == id)
    }

    /// Gives a take a new name, if the rules allow it; returns the name kept.
    pub fn rename(&mut self, id: u32, name: &str) -> Result<String, NameError> {
        let others = self
            .takes
            .iter()
            .filter(|t| t.id != id)
            .map(|t| t.name.as_str());
        let valid = take_name::validate(name, others)?;
        if let Some(take) = self.take_mut(id) {
            take.name.clone_from(&valid);
        }
        Ok(valid)
    }

    /// Takes a take out of the project (its file is the caller's business).
    pub fn remove(&mut self, id: u32) -> Option<Take> {
        let at = self.takes.iter().position(|t| t.id == id)?;
        Some(self.takes.remove(at))
    }

    /// The take recorded last (the one that opens with the app); on a tie, the highest number.
    pub fn latest(&self) -> Option<&Take> {
        self.takes.iter().max_by_key(|t| (t.recorded_at, t.number))
    }

    /// What the panel says about `take`, given the one that is open.
    pub fn status(take: &Take, open_id: Option<u32>) -> TakeStatus {
        if open_id == Some(take.id) {
            TakeStatus::Editing
        } else if let Some(export) = take.last_export {
            TakeStatus::Cleaned(export.volume)
        } else {
            TakeStatus::Unprocessed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choices::{NoiseChoice, VolumeChoice};
    use crate::take::ExportInfo;

    fn at(hour: u8) -> LocalDateTime {
        LocalDateTime {
            year: 2026,
            month: 12,
            day: 5,
            hour,
            minute: 0,
        }
    }

    fn project_with(n: u8) -> Project {
        let mut project = Project::default();
        for hour in 1..=n {
            project.new_take(at(hour), 48_000);
        }
        project
    }

    #[test]
    fn a_new_take_gets_the_next_number_its_name_and_its_file() {
        let mut project = Project::default();
        let take = project.new_take(at(10), 96_000);
        assert_eq!(
            (take.number, take.name.as_str(), take.file.as_str()),
            (1, "Toma 1", "toma-0001.wav")
        );
        assert_eq!(project.takes.len(), 1);
        assert_eq!(project.next_number, 2);
        assert_eq!(
            (take.noise, take.volume),
            (NoiseChoice::Medio, VolumeChoice::VozEnOff)
        );
    }

    #[test]
    fn numbers_are_not_reused_after_deleting() {
        let mut project = project_with(3);
        assert!(project.remove(3).is_some());
        assert_eq!(project.new_take(at(9), 1).number, 4);
        assert!(project.remove(99).is_none());
    }

    #[test]
    fn renaming_follows_the_name_rules_and_keeps_the_file() {
        let mut project = project_with(2);
        assert_eq!(project.rename(1, "  Intro  "), Ok("Intro".to_string()));
        assert_eq!(project.take(1).unwrap().name, "Intro");
        assert_eq!(project.take(1).unwrap().file, "toma-0001.wav");
        assert_eq!(project.rename(2, "intro"), Err(NameError::Taken));
        assert_eq!(project.rename(2, "Toma 2"), Ok("Toma 2".to_string()));
    }

    #[test]
    fn the_latest_take_is_the_one_recorded_last() {
        let mut project = project_with(3);
        project.take_mut(2).unwrap().recorded_at = at(23);
        assert_eq!(project.latest().unwrap().id, 2);
        assert!(Project::default().latest().is_none());
    }

    #[test]
    fn the_status_is_editing_cleaned_or_unprocessed() {
        let mut project = project_with(2);
        project.take_mut(1).unwrap().last_export = Some(ExportInfo {
            volume: VolumeChoice::Video,
        });
        let first = project.take(1).unwrap();
        let second = project.take(2).unwrap();
        assert_eq!(
            Project::status(first, Some(1)).text(crate::i18n::Lang::Es),
            "Editando"
        );
        assert_eq!(
            Project::status(first, None).text(crate::i18n::Lang::Es),
            "Limpia, \u{2212}14 LUFS"
        );
        assert_eq!(
            Project::status(second, None).text(crate::i18n::Lang::Es),
            "Sin procesar"
        );
    }

    #[test]
    fn the_project_survives_a_round_trip_through_json() {
        let mut project = project_with(3);
        project.take_mut(2).unwrap().noise = NoiseChoice::Fuerte;
        let json = serde_json::to_string_pretty(&project).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);
    }

    #[test]
    fn an_old_file_without_new_fields_loads_with_their_defaults() {
        let old = r#"{"name":"Mis tomas","next_number":2,"takes":[{"id":1,"number":1,"name":"Toma 1",
            "file":"toma-0001.wav","duration_samples":48000,
            "recorded_at":{"year":2026,"month":12,"day":5,"hour":10,"minute":24}}]}"#;
        let project: Project = serde_json::from_str(old).unwrap();
        let take = &project.takes[0];
        assert_eq!(
            (take.noise, take.volume, take.last_export),
            (NoiseChoice::Medio, VolumeChoice::VozEnOff, None)
        );
        assert_eq!(
            serde_json::from_str::<Project>("{}").unwrap(),
            Project::default()
        );
    }
}
