//! "Recently deleted" for tasks and events.
//!
//! Deleting only marks a record, so that it can be restored with everything it
//! had. A single date of a series is restored by taking back its cancelling.

use anyhow::Result;
use automerge::{ROOT, ReadDoc, transaction::Transactable};
use serde::Serialize;

use super::{EVENT_PREFIX, Kind, TASK_PREFIX, TaskDoc, note::NOTE_PREFIX};
use crate::{
    error::{ErrorCode, fail},
    now_ms,
    recur::{self, Item},
};

/// Synced, since what one device removes is gone on all of them.
const DAYS_KEY: &str = "trash_days";
/// How long deleted things are kept unless chosen otherwise.
pub const TRASH_DAYS: u32 = 30;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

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
        let prefix = match self.record(TASK_PREFIX, id) {
            Ok(_) => TASK_PREFIX,
            Err(_) => EVENT_PREFIX,
        };
        self.close_earlier(prefix, id)?;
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

    /// After how many days deleted things are removed for good; 0 for never.
    pub fn trash_days(&self) -> u32 {
        match self.scalar(&ROOT, DAYS_KEY).and_then(|v| v.as_i64()) {
            Some(days) => days.clamp(0, u32::MAX.into()) as u32,
            None => TRASH_DAYS,
        }
    }

    pub fn set_trash_days(&mut self, days: u32) -> Result<()> {
        self.doc.put(ROOT, DAYS_KEY, i64::from(days))?;
        self.commit()
    }

    /// The tasks, events and notes that have been deleted for too long.
    fn expired(&self, now: u64) -> Vec<(&'static str, String)> {
        let days = u64::from(self.trash_days());
        if days == 0 {
            return Vec::new();
        }
        let mut found = Vec::new();
        for prefix in [TASK_PREFIX, EVENT_PREFIX, NOTE_PREFIX] {
            for key in self.keys_with(prefix) {
                let id = &key[prefix.len()..];
                let Ok(obj) = self.record(prefix, id) else {
                    continue;
                };
                let at = self.timestamp(&obj, "deleted_at");
                if at > 0 && now.saturating_sub(at) > days * DAY_MS {
                    found.push((prefix, id.to_string()));
                }
            }
        }
        found
    }

    pub fn has_expired(&self) -> bool {
        !self.expired(now_ms()).is_empty()
    }

    /// Remove for good what has been deleted for too long at `now`.
    pub fn empty_expired(&mut self, now: u64) -> Result<()> {
        for (prefix, id) in self.expired(now) {
            if prefix == NOTE_PREFIX {
                self.purge_note(&id)?;
            } else {
                self.purge(&id)?;
            }
        }
        Ok(())
    }

    /// Remove for good everything deleted: the notes, or the tasks and events.
    /// Single dates of a series stay, as they can only be restored.
    pub fn empty_trash(&mut self, notes: bool) -> Result<()> {
        let prefixes: &[&str] = if notes {
            &[NOTE_PREFIX]
        } else {
            &[TASK_PREFIX, EVENT_PREFIX]
        };
        for prefix in prefixes {
            for key in self.keys_with(prefix) {
                let id = &key[prefix.len()..];
                if !self
                    .record(prefix, id)
                    .is_ok_and(|obj| self.is_trashed(&obj))
                {
                    continue;
                }
                if notes {
                    self.purge_note(id)?;
                } else {
                    self.purge(id)?;
                }
            }
        }
        Ok(())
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
    fn emptying_takes_one_list_and_only_what_is_deleted() {
        let mut doc = TaskDoc::new();
        let add = |doc: &mut TaskDoc, title| {
            let new = crate::NewTask {
                title,
                ..Default::default()
            };
            doc.add(new).unwrap().id
        };
        let gone = add(&mut doc, "gone");
        add(&mut doc, "kept");
        doc.trash(&gone).unwrap();
        doc.empty_trash(true).unwrap();
        assert_eq!(doc.trashed().len(), 1);
        doc.empty_trash(false).unwrap();
        assert!(doc.trashed().is_empty());
        assert_eq!(doc.tasks().len(), 1);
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
    fn what_was_deleted_long_ago_goes_unless_told_to_stay() {
        let mut doc = TaskDoc::new();
        let gone = task(&mut doc, None);
        let kept = task(&mut doc, None);
        let note = doc.add_note(None, None, None).unwrap();
        doc.trash(&gone).unwrap();
        doc.delete_note(&note).unwrap();
        let later = |days: u64| now_ms() + days * DAY_MS;

        doc.empty_expired(later(29)).unwrap();
        assert_eq!((doc.trashed().len(), doc.notes(true).len()), (1, 1));
        doc.set_trash_days(0).unwrap();
        doc.empty_expired(later(999)).unwrap();
        assert_eq!(doc.trashed().len(), 1);
        doc.set_trash_days(7).unwrap();
        doc.empty_expired(later(8)).unwrap();
        assert!(doc.trashed().is_empty() && doc.notes(true).is_empty());
        assert_eq!(doc.tasks()[0].id, kept);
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
