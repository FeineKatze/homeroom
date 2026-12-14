//! "Recently deleted" for tasks and events.
//!
//! Deleting only marks a record, so that it can be restored with everything it
//! had. A single date of a series is restored by taking back its cancelling.

use anyhow::Result;
use automerge::{ReadDoc, transaction::Transactable};
use serde::Serialize;

use super::{EVENT_PREFIX, Kind, TASK_PREFIX, TaskDoc};
use crate::{
    error::{ErrorCode, fail},
    now_ms,
    recur::{self, Item},
};

/// One line of "Recently deleted".
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Trashed {
    pub kind: Kind,
    /// With a `date`: that one date of a series, which is otherwise still there.
    pub item: Item,
    /// Not recorded for single dates.
    pub deleted_at: Option<u64>,
}

impl TaskDoc {
    fn any_record(&self, id: &str) -> Result<automerge::ObjId> {
        self.record(TASK_PREFIX, id)
            .or_else(|_| self.record(EVENT_PREFIX, id))
    }

    /// Move a task or event to "Recently deleted".
    pub fn trash(&mut self, id: &str) -> Result<()> {
        let obj = self.any_record(id)?;
        self.doc.put(&obj, "deleted_at", now_ms() as i64)?;
        self.commit()
    }

    pub fn untrash(&mut self, id: &str) -> Result<()> {
        let obj = self.any_record(id)?;
        if self.scalar(&obj, "deleted_at").is_some() {
            self.doc.delete(&obj, "deleted_at")?;
        }
        self.commit()
    }

    /// Delete for good. Only what has been deleted already.
    pub fn purge(&mut self, id: &str) -> Result<()> {
        let obj = self.any_record(id)?;
        if self.scalar(&obj, "deleted_at").is_none() {
            return Err(fail(ErrorCode::InvalidInput, "delete it first"));
        }
        if self.record(TASK_PREFIX, id).is_ok() {
            self.delete(id)
        } else {
            self.delete_event(id)
        }
    }

    pub(super) fn is_trashed(&self, obj: &automerge::ObjId) -> bool {
        self.doc.get(obj, "deleted_at").ok().flatten().is_some()
    }

    /// Deleted records, last deleted first, then the deleted dates of the
    /// series that are still there.
    pub fn trashed(&self) -> Vec<Trashed> {
        let mut found = Vec::new();
        for task in self.tasks_where(true) {
            let deleted_at = self
                .record(TASK_PREFIX, &task.id)
                .map(|obj| self.timestamp(&obj, "deleted_at"))
                .ok();
            found.push(Trashed {
                kind: Kind::Task,
                item: recur::single_task(&task),
                deleted_at,
            });
        }
        for event in self.events_where(true) {
            let deleted_at = self
                .record(EVENT_PREFIX, &event.id)
                .map(|obj| self.timestamp(&obj, "deleted_at"))
                .ok();
            found.push(Trashed {
                kind: Kind::Event,
                item: recur::single_event(&event),
                deleted_at,
            });
        }
        found.sort_by(|a, b| (b.deleted_at, &a.item.title).cmp(&(a.deleted_at, &b.item.title)));

        let series = self
            .tasks()
            .into_iter()
            .filter(|t| t.rrule.is_some())
            .map(|t| (Kind::Task, t.id))
            .chain(
                self.events()
                    .into_iter()
                    .filter(|e| e.rrule.is_some())
                    .map(|e| (Kind::Event, e.id)),
            );
        for (kind, id) in series {
            let dates = self.cancelled_occurrences(&id).unwrap_or_default();
            found.extend(dates.into_iter().map(|item| Trashed {
                kind,
                item,
                deleted_at: None,
            }));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewTask, time::When};

    fn task(doc: &mut TaskDoc, rrule: Option<&str>) -> String {
        let new = NewTask {
            title: "read",
            due: Some(When::parse("2026-12-07", Some("Europe/Berlin")).unwrap()),
            rrule,
            ..NewTask::default()
        };
        doc.add(new).unwrap().id
    }

    #[test]
    fn a_deleted_task_is_listed_nowhere_but_in_the_trash_until_restored() {
        let mut a = TaskDoc::new();
        let id = task(&mut a, None);
        let mut b = a.fork();
        a.trash(&id).unwrap();
        // Ticked elsewhere meanwhile: stays deleted, and keeps the tick.
        b.set_done(&id, true).unwrap();
        a.merge(&mut b).unwrap();
        assert!(a.tasks().is_empty());
        assert!(a.item_by_id(&id).is_err());
        assert_eq!(a.trashed().len(), 1);

        a.untrash(&id).unwrap();
        assert!(a.tasks()[0].done);
        assert!(a.purge(&id).is_err());
        a.trash(&id).unwrap();
        a.purge(&id).unwrap();
        assert!(a.trashed().is_empty());
    }

    #[test]
    fn a_skipped_date_shows_in_the_trash() {
        let mut doc = TaskDoc::new();
        let id = task(&mut doc, Some("FREQ=DAILY"));
        let date = "2026-12-09".parse().unwrap();
        doc.set_cancelled(&id, date, true).unwrap();
        let trashed = doc.trashed();
        assert_eq!(trashed[0].item.date.as_deref(), Some("2026-12-09"));
        doc.set_cancelled(&id, date, false).unwrap();
        assert!(doc.trashed().is_empty());
    }
}
