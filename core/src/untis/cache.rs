//! The last weeks that were fetched, so that the pane has something to show
//! offline. One file, encrypted like the document, never synced.

// Used by the device once WebUntis is wired into the commands (step 2 of
// docs/plans/webuntis.md).
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::model::WeekTable;
use crate::store::write_private;
use crate::vault::Vault;

/// More than a term; older weeks are dropped.
const KEEP: usize = 16;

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

    pub fn get(&self, week_start: &str) -> Option<&WeekTable> {
        self.weeks.get(week_start)
    }

    pub fn put(&mut self, table: WeekTable) {
        self.weeks.insert(table.week_start.clone(), table);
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
