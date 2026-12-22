//! Starting over: everything that was entered, gone for good.

use anyhow::Result;
use automerge::{ROOT, transaction::Transactable};

use super::{
    DONE_PREFIX, EVENT_PREFIX, EXCEPTION_PREFIX, TASK_PREFIX, TaskDoc, import::IMPORT_PREFIX,
    note::NOTE_PREFIX, preset::PRESET_PREFIX,
};

impl TaskDoc {
    /// Remove all tasks, events, notes and color presets, what is in "Recently
    /// deleted" included. Settings and revoked devices stay. As a change like
    /// any other, this reaches the paired devices too.
    pub fn erase_all(&mut self) -> Result<()> {
        for prefix in [
            TASK_PREFIX,
            EVENT_PREFIX,
            EXCEPTION_PREFIX,
            DONE_PREFIX,
            NOTE_PREFIX,
            PRESET_PREFIX,
            IMPORT_PREFIX,
        ] {
            for key in self.keys_with(prefix) {
                self.doc.delete(ROOT, key)?;
            }
        }
        self.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewEvent, NewTask, time::When};

    #[test]
    fn erasing_keeps_the_settings_only() {
        let mut doc = TaskDoc::new();
        let task = doc
            .add(NewTask {
                title: "a",
                ..Default::default()
            })
            .unwrap();
        doc.trash(&task.id).unwrap();
        doc.add_event(NewEvent {
            title: "b",
            start: When::parse("2027-01-15", Some("UTC")).unwrap(),
            end: None,
            rrule: Some("FREQ=WEEKLY"),
            color: None,
            description: None,
            preset: None,
        })
        .unwrap();
        doc.add_preset(Some("Maths"), "#123456").unwrap();
        doc.set_trash_days(7).unwrap();
        let mut other = doc.fork();

        doc.erase_all().unwrap();
        other.merge(&mut doc).unwrap();
        for doc in [&doc, &other] {
            assert!(doc.tasks().is_empty() && doc.events().is_empty());
            assert!(doc.trashed().is_empty() && doc.presets().is_empty());
            assert_eq!(doc.trash_days(), 7);
        }
    }
}
