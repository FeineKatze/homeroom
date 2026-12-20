//! The last weeks that were fetched, so that the pane has something to show
//! offline. One file, encrypted like the document, never synced.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::model::WeekTable;
use crate::store::write_private;
use crate::vault::Vault;

/// More than a term, of both timetables; older weeks are dropped.
const KEEP: usize = 32;

#[derive(Default, Serialize, Deserialize)]
pub struct Cache {
    weeks: BTreeMap<String, WeekTable>,
}

impl Cache {
    /// A missing file is an empty cache. A file that cannot be read (another
    /// key, damaged) is an error: the caller may delete it, it only costs a fetch.
    pub fn load(path: &Path, vault: &Vault) -> Result<Self> {
        match std::fs::read(path) {
            Ok(sealed) => Ok(serde_json::from_slice(&vault.open_sealed(&sealed)?)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// The class's weeks are kept beside one's own.
    fn key(week_start: &str, whole_class: bool) -> String {
        let of = if whole_class { " class" } else { "" };
        format!("{week_start}{of}")
    }

    pub fn get(&self, week_start: &str, whole_class: bool) -> Option<&WeekTable> {
        self.weeks.get(&Self::key(week_start, whole_class))
    }

    /// Every saved week of one's own timetable.
    pub fn own_weeks(&self) -> impl Iterator<Item = &WeekTable> {
        self.weeks
            .iter()
            .filter(|(key, _)| !key.ends_with(" class"))
            .map(|(_, table)| table)
    }

    pub fn put(&mut self, table: WeekTable, whole_class: bool) {
        let key = Self::key(&table.week_start, whole_class);
        self.weeks.insert(key, table);
        // The Mondays sort as text; keep the newest.
        while self.weeks.len() > KEEP {
            self.weeks.pop_first();
        }
    }

    pub fn save(&self, path: &Path, vault: &Vault) -> Result<()> {
        write_private(path, &vault.seal(&serde_json::to_vec(self)?)?)
    }

    pub fn clear(path: &Path) {
        let _ = std::fs::remove_file(path);
    }
}
