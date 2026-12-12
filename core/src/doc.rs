//! The shared Automerge document.
//!
//! Each task is a map stored at the document root under `task:<id>`. There is
//! deliberately no shared "tasks" container: two devices that create such a
//! container independently (before they ever synced) would end up with two
//! conflicting objects, and one side's tasks would be hidden.

use anyhow::{Result, anyhow};
use automerge::{
    AutoCommit, ChangeHash, ObjId, ObjType, ROOT, ReadDoc, ScalarValue, Value,
    sync::{self, SyncDoc},
    transaction::Transactable,
};
use data_encoding::HEXLOWER;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::{
    now_ms,
    recur::{self, Agenda, Exception, Records},
    revoke::Revocation,
    time::{When, check_rrule},
};

const TASK_PREFIX: &str = "task:";
const EVENT_PREFIX: &str = "event:";
// Per-date records of a series: `<prefix><id>:<date>`, each a single value.
const EXCEPTION_PREFIX: &str = "except:";
const DONE_PREFIX: &str = "done:";
const REVOKE_PREFIX: &str = "revoke:";
const SCHEMA_KEY: &str = "schema_version";

/// The newest document layout this build understands. Raise it whenever an
/// older build would misread or damage what a newer one writes. A document
/// without the field is version 1.
///
/// * 2: signed revocations, which older builds would not enforce.
/// * 3: due dates with time zones, recurrence and calendar events.
/// * 4: exceptions to a series and per-date completion.
pub const SCHEMA_VERSION: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub done: bool,
    pub due: Option<When>,
    /// RFC 5545 recurrence rule, without the `RRULE:` prefix.
    pub rrule: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub start: When,
    pub end: Option<When>,
    pub rrule: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Default)]
pub struct NewTask<'a> {
    pub title: &'a str,
    pub due: Option<When>,
    pub rrule: Option<&'a str>,
}

#[derive(Clone, Debug)]
pub struct NewEvent<'a> {
    pub title: &'a str,
    pub start: When,
    pub end: Option<When>,
    pub rrule: Option<&'a str>,
}

/// When an event happens. Stored as one value, so that concurrent edits cannot
/// pair one device's start with another's end.
#[derive(Serialize, Deserialize)]
struct Span {
    start: When,
    end: Option<When>,
}

#[derive(Default)]
pub struct TaskDoc {
    doc: AutoCommit,
}

impl TaskDoc {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(bytes: &[u8]) -> Result<Self> {
        Ok(Self {
            doc: AutoCommit::load(bytes)?,
        })
    }

    pub fn save(&mut self) -> Vec<u8> {
        self.doc.save()
    }

    pub fn heads(&mut self) -> Vec<ChangeHash> {
        let mut heads = self.doc.get_heads();
        heads.sort();
        heads
    }

    /// Merge all changes from `other`. Returns true if anything was new.
    pub fn merge(&mut self, other: &mut TaskDoc) -> Result<bool> {
        let before = self.heads();
        self.doc.merge(&mut other.doc)?;
        Ok(self.heads() != before)
    }

    /// An independent copy, as if on another device.
    pub fn fork(&mut self) -> Self {
        Self {
            doc: self.doc.fork(),
        }
    }

    /// The version of the newest build that has written to this document.
    pub fn schema_version(&self) -> u32 {
        // Devices that never synced each write the field, so take the highest
        // of the conflicting values, not Automerge's arbitrary winner.
        self.doc
            .get_all(ROOT, SCHEMA_KEY)
            .into_iter()
            .flatten()
            .filter_map(|(value, _)| value.as_i64())
            .max()
            .map_or(1, |v| v.clamp(1, u32::MAX as i64) as u32)
    }

    /// Fail if a newer build has written to this document.
    pub fn check_writable(&self) -> Result<()> {
        let found = self.schema_version();
        if found > SCHEMA_VERSION {
            return Err(anyhow!(
                "the data is in format {found}, this app understands {SCHEMA_VERSION}: \
                 update the app to make changes"
            ));
        }
        Ok(())
    }

    /// Record our version, as part of the change being made.
    fn stamp_schema(&mut self) -> Result<()> {
        let written = self.doc.get(ROOT, SCHEMA_KEY)?.is_some();
        if !written || self.schema_version() < SCHEMA_VERSION {
            self.doc.put(ROOT, SCHEMA_KEY, i64::from(SCHEMA_VERSION))?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn set_schema_version(&mut self, version: u32) {
        self.doc.put(ROOT, SCHEMA_KEY, i64::from(version)).unwrap();
        self.doc.commit();
    }

    /// Allowed even on a document from a newer build: it is about safety.
    pub fn add_revocation(&mut self, revocation: &Revocation) -> Result<()> {
        let key = format!("{REVOKE_PREFIX}{}", revocation.key_suffix()?);
        self.doc
            .put(ROOT, key, serde_json::to_string(revocation)?)?;
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    /// Entries as written. The caller must verify them.
    pub fn revocations(&self) -> Vec<Revocation> {
        self.doc
            .keys(ROOT)
            .filter(|k| k.starts_with(REVOKE_PREFIX))
            .filter_map(|k| {
                let text = self.doc.get(ROOT, k).ok()??.0.as_str()?.to_string();
                serde_json::from_str(&text).ok()
            })
            .collect()
    }

    /// Create `<prefix><id>` with the fields every record has.
    fn create(&mut self, prefix: &str, title: &str) -> Result<(String, ObjId, u64)> {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|e| anyhow!("random: {e}"))?;
        let id = HEXLOWER.encode(&random);
        let now = now_ms();
        let obj = self
            .doc
            .put_object(ROOT, format!("{prefix}{id}"), ObjType::Map)?;
        self.doc.put(&obj, "title", title)?;
        self.doc.put(&obj, "created_at", now as i64)?;
        self.doc.put(&obj, "updated_at", now as i64)?;
        Ok((id, obj, now))
    }

    pub fn add(&mut self, new: NewTask<'_>) -> Result<Task> {
        // Validate first: a failure must not leave half a task behind.
        if let Some(due) = &new.due {
            due.validate()?;
        }
        if let Some(rule) = new.rrule {
            check_rrule(rule)?;
            if new.due.is_none() {
                return Err(anyhow!("a repeating task needs a date"));
            }
        }
        let (id, obj, now) = self.create(TASK_PREFIX, new.title)?;
        self.doc.put(&obj, "done", false)?;
        if let Some(due) = &new.due {
            self.doc.put(&obj, "due_at", serde_json::to_string(due)?)?;
        }
        if let Some(rule) = new.rrule {
            self.doc.put(&obj, "rrule", rule)?;
        }
        self.stamp_schema()?;
        self.doc.commit();

        Ok(Task {
            id,
            title: new.title.into(),
            done: false,
            due: new.due,
            rrule: new.rrule.map(Into::into),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn add_event(&mut self, new: NewEvent<'_>) -> Result<CalendarEvent> {
        new.start.validate()?;
        if let Some(end) = &new.end {
            end.validate()?;
            if end.utc_ms < new.start.utc_ms {
                return Err(anyhow!("an event cannot end before it starts"));
            }
        }
        if let Some(rule) = new.rrule {
            check_rrule(rule)?;
        }
        let (id, obj, now) = self.create(EVENT_PREFIX, new.title)?;
        let span = Span {
            start: new.start,
            end: new.end,
        };
        self.doc.put(&obj, "time", serde_json::to_string(&span)?)?;
        if let Some(rule) = new.rrule {
            self.doc.put(&obj, "rrule", rule)?;
        }
        self.stamp_schema()?;
        self.doc.commit();

        Ok(CalendarEvent {
            id,
            title: new.title.into(),
            start: span.start,
            end: span.end,
            rrule: new.rrule.map(Into::into),
            created_at: now,
            updated_at: now,
        })
    }

    fn record(&self, prefix: &str, id: &str) -> Result<ObjId> {
        match self.doc.get(ROOT, format!("{prefix}{id}"))? {
            Some((Value::Object(ObjType::Map), obj)) => Ok(obj),
            _ => Err(anyhow!("nothing with id {id}")),
        }
    }

    fn task_obj(&self, id: &str) -> Result<ObjId> {
        self.record(TASK_PREFIX, id)
    }

    fn remove(&mut self, prefix: &str, id: &str) -> Result<()> {
        self.record(prefix, id)?;
        self.doc.delete(ROOT, format!("{prefix}{id}"))?;
        let per_date = [
            format!("{EXCEPTION_PREFIX}{id}:"),
            format!("{DONE_PREFIX}{id}:"),
        ];
        let keys: Vec<String> = per_date.iter().flat_map(|p| self.keys_with(p)).collect();
        for key in keys {
            self.doc.delete(ROOT, key)?;
        }
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    pub fn set_done(&mut self, id: &str, done: bool) -> Result<()> {
        if self.string(&self.task_obj(id)?, "rrule").is_some() {
            return Err(anyhow!("a repeating task is ticked off one date at a time"));
        }
        let obj = self.task_obj(id)?;
        self.doc.put(&obj, "done", done)?;
        self.doc.put(&obj, "updated_at", now_ms() as i64)?;
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    pub fn set_title(&mut self, id: &str, title: &str) -> Result<()> {
        let obj = self.task_obj(id)?;
        self.doc.put(&obj, "title", title)?;
        self.doc.put(&obj, "updated_at", now_ms() as i64)?;
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    /// Deleting wins over a concurrent edit of the same task.
    pub fn delete(&mut self, id: &str) -> Result<()> {
        self.remove(TASK_PREFIX, id)
    }

    pub fn delete_event(&mut self, id: &str) -> Result<()> {
        self.remove(EVENT_PREFIX, id)
    }

    /// All events, earliest first. Entries without a readable time are skipped.
    pub fn events(&self) -> Vec<CalendarEvent> {
        let mut events: Vec<CalendarEvent> = self
            .doc
            .keys(ROOT)
            .filter_map(|key| {
                let id = key.strip_prefix(EVENT_PREFIX)?;
                let obj = self.record(EVENT_PREFIX, id).ok()?;
                let span: Span = serde_json::from_str(&self.string(&obj, "time")?).ok()?;
                Some(CalendarEvent {
                    id: id.to_string(),
                    title: self.string(&obj, "title").unwrap_or_default(),
                    start: span.start,
                    end: span.end,
                    rrule: self.string(&obj, "rrule"),
                    created_at: self.timestamp(&obj, "created_at"),
                    updated_at: self.timestamp(&obj, "updated_at"),
                })
            })
            .collect();
        events.sort_by(|a, b| (a.start.utc_ms, &a.id).cmp(&(b.start.utc_ms, &b.id)));
        events
    }

    /// The first occurrence time and rule of a repeating task or event.
    fn series(&self, id: &str) -> Result<(When, String)> {
        let task = self.record(TASK_PREFIX, id).ok().and_then(|obj| {
            let rule = self.string(&obj, "rrule")?;
            Some((self.due(&obj)?, rule))
        });
        let event = || {
            let obj = self.record(EVENT_PREFIX, id).ok()?;
            let span: Span = serde_json::from_str(&self.string(&obj, "time")?).ok()?;
            Some((span.start, self.string(&obj, "rrule")?))
        };
        task.or_else(event)
            .ok_or_else(|| anyhow!("nothing repeating with id {id}"))
    }

    /// Root keys starting with `prefix`, without looking at the others.
    fn keys_with(&self, prefix: &str) -> Vec<String> {
        // Keys are sorted, so they are all next to each other.
        self.doc
            .map_range(ROOT, prefix.to_string()..)
            .map(|item| item.key.to_string())
            .take_while(|key| key.starts_with(prefix))
            .collect()
    }

    fn check_occurrence(&self, id: &str, date: Date) -> Result<()> {
        let (start, rule) = self.series(id)?;
        if recur::occurrences(&start, &rule, date, date)?.is_empty() {
            return Err(anyhow!("the series does not occur on {date}"));
        }
        Ok(())
    }

    /// Cancel, move or rename one occurrence; `None` restores it.
    pub fn set_exception(
        &mut self,
        id: &str,
        date: Date,
        exception: Option<&Exception>,
    ) -> Result<()> {
        self.check_occurrence(id, date)?;
        let key = format!("{EXCEPTION_PREFIX}{id}:{date}");
        match exception {
            Some(e) => {
                for when in [&e.start, &e.end].into_iter().flatten() {
                    when.validate()?;
                }
                self.doc.put(ROOT, key, serde_json::to_string(e)?)?;
            }
            None => self.doc.delete(ROOT, key)?,
        }
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    pub fn set_occurrence_done(&mut self, id: &str, date: Date, done: bool) -> Result<()> {
        self.task_obj(id)?;
        self.check_occurrence(id, date)?;
        // Unticking writes `false`, so that it wins over an older tick.
        self.doc
            .put(ROOT, format!("{DONE_PREFIX}{id}:{date}"), done)?;
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    /// Tasks and events as they should be listed on `today`.
    pub fn agenda(&self, today: Date) -> Agenda {
        recur::agenda(&self.tasks(), &self.events(), self, today)
    }

    fn due(&self, obj: &ObjId) -> Option<When> {
        match self.string(obj, "due_at") {
            Some(json) => serde_json::from_str(&json).ok(),
            // Written before version 3, as a plain date.
            None => When::parse(&self.string(obj, "due")?, None).ok(),
        }
    }

    /// All tasks, oldest first.
    pub fn tasks(&self) -> Vec<Task> {
        let mut tasks: Vec<Task> = self
            .doc
            .keys(ROOT)
            .filter_map(|key| {
                let id = key.strip_prefix(TASK_PREFIX)?;
                let obj = self.task_obj(id).ok()?;
                Some(Task {
                    id: id.to_string(),
                    title: self.string(&obj, "title").unwrap_or_default(),
                    done: matches!(self.scalar(&obj, "done"), Some(ScalarValue::Boolean(true))),
                    due: self.due(&obj),
                    rrule: self.string(&obj, "rrule"),
                    created_at: self.timestamp(&obj, "created_at"),
                    updated_at: self.timestamp(&obj, "updated_at"),
                })
            })
            .collect();
        tasks.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        tasks
    }

    fn scalar(&self, obj: &ObjId, key: &str) -> Option<ScalarValue> {
        match self.doc.get(obj, key).ok()?? {
            (Value::Scalar(s), _) => Some(s.into_owned()),
            _ => None,
        }
    }

    fn string(&self, obj: &ObjId, key: &str) -> Option<String> {
        match self.scalar(obj, key)? {
            ScalarValue::Str(s) => Some(s.to_string()),
            _ => None,
        }
    }

    fn timestamp(&self, obj: &ObjId, key: &str) -> u64 {
        match self.scalar(obj, key) {
            Some(ScalarValue::Int(i)) => i.max(0) as u64,
            _ => 0,
        }
    }

    /// Next message of Automerge's sync protocol for one peer, if any.
    pub fn generate_sync_message(&mut self, state: &mut sync::State) -> Option<Vec<u8>> {
        self.doc
            .sync()
            .generate_sync_message(state)
            .map(|m| m.encode())
    }

    /// Apply a peer's sync message. Returns true if the document changed.
    pub fn receive_sync_message(&mut self, state: &mut sync::State, bytes: &[u8]) -> Result<bool> {
        let message = sync::Message::decode(bytes)?;
        let before = self.heads();
        self.doc.sync().receive_sync_message(state, message)?;
        Ok(self.heads() != before)
    }
}

impl Records for TaskDoc {
    fn exceptions(&self, id: &str) -> Vec<(Date, Exception)> {
        let prefix = format!("{EXCEPTION_PREFIX}{id}:");
        self.keys_with(&prefix)
            .into_iter()
            .filter_map(|key| {
                let date = key.strip_prefix(&prefix)?.parse().ok()?;
                let json = self.string(&ROOT, &key)?;
                Some((date, serde_json::from_str(&json).ok()?))
            })
            .collect()
    }

    fn done_on(&self, id: &str, date: Date) -> bool {
        self.scalar(&ROOT, &format!("{DONE_PREFIX}{id}:{date}"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(title: &str) -> NewTask<'_> {
        NewTask {
            title,
            ..NewTask::default()
        }
    }

    fn day(date: &str) -> Option<When> {
        Some(When::parse(date, Some("Europe/Berlin")).unwrap())
    }

    fn by_title<'a>(tasks: &'a [Task], title: &str) -> &'a Task {
        tasks
            .iter()
            .find(|t| t.title == title)
            .unwrap_or_else(|| panic!("no task {title:?} in {tasks:?}"))
    }

    /// Run the sync protocol until neither side has anything left to say.
    fn sync(a: &mut TaskDoc, b: &mut TaskDoc) {
        let (mut sa, mut sb) = (sync::State::new(), sync::State::new());
        for _ in 0..20 {
            let to_b = a.generate_sync_message(&mut sa);
            if let Some(m) = &to_b {
                b.receive_sync_message(&mut sb, m).unwrap();
            }
            let to_a = b.generate_sync_message(&mut sb);
            if let Some(m) = &to_a {
                a.receive_sync_message(&mut sa, m).unwrap();
            }
            if to_a.is_none() && to_b.is_none() {
                return;
            }
        }
        panic!("sync did not converge");
    }

    #[test]
    fn independent_documents_keep_all_tasks() {
        let mut a = TaskDoc::new();
        let mut b = TaskDoc::new();
        a.add(task("from a")).unwrap();
        b.add(NewTask {
            due: day("2027-01-31"),
            ..task("from b")
        })
        .unwrap();

        sync(&mut a, &mut b);

        assert_eq!(a.tasks(), b.tasks());
        assert_eq!(a.tasks().len(), 2);
        assert_eq!(by_title(&a.tasks(), "from b").due, day("2027-01-31"));
    }

    #[test]
    fn concurrent_offline_edits_merge() {
        let mut a = TaskDoc::new();
        let milk = a.add(task("milk")).unwrap();
        let essay = a.add(task("essay")).unwrap();
        let old = a.add(task("old")).unwrap();
        let mut b = a.fork();

        // Offline edits on both sides, including two fields of the same task.
        a.set_done(&milk.id, true).unwrap();
        a.add(task("new on a")).unwrap();
        a.delete(&old.id).unwrap();
        b.set_title(&milk.id, "oat milk").unwrap();
        b.set_done(&essay.id, true).unwrap();
        b.add(task("new on b")).unwrap();

        sync(&mut a, &mut b);

        let tasks = a.tasks();
        assert_eq!(tasks, b.tasks());
        assert_eq!(tasks.len(), 4);
        assert!(by_title(&tasks, "oat milk").done);
        assert!(by_title(&tasks, "essay").done);
        by_title(&tasks, "new on a");
        by_title(&tasks, "new on b");
    }

    #[test]
    fn same_field_conflict_converges() {
        let mut a = TaskDoc::new();
        let t = a.add(task("draft")).unwrap();
        let mut b = a.fork();
        a.set_title(&t.id, "title from a").unwrap();
        b.set_title(&t.id, "title from b").unwrap();

        sync(&mut a, &mut b);

        assert_eq!(a.tasks(), b.tasks());
        assert!(a.tasks()[0].title.starts_with("title from "));
    }

    #[test]
    fn delete_beats_concurrent_edit() {
        let mut a = TaskDoc::new();
        let t = a.add(task("x")).unwrap();
        let mut b = a.fork();
        a.delete(&t.id).unwrap();
        b.set_done(&t.id, true).unwrap();

        sync(&mut a, &mut b);

        assert!(a.tasks().is_empty());
        assert!(b.tasks().is_empty());
    }

    #[test]
    fn schema_version_is_recorded_and_the_newest_wins() {
        let mut a = TaskDoc::new();
        assert_eq!(a.schema_version(), 1);
        a.add(task("x")).unwrap();
        let mut b = TaskDoc::new();
        b.set_schema_version(SCHEMA_VERSION + 1);

        sync(&mut a, &mut b);

        for doc in [&a, &b] {
            assert_eq!(doc.schema_version(), SCHEMA_VERSION + 1);
            assert!(doc.check_writable().is_err());
        }
    }

    #[test]
    fn events_sync_and_reject_nonsense() {
        let mut a = TaskDoc::new();
        let mut b = TaskDoc::new();
        let start = When::parse("2027-03-01T09:00", Some("Europe/Berlin")).unwrap();
        let end = When::parse("2027-03-01T10:30", Some("Europe/Berlin")).unwrap();
        let lecture = NewEvent {
            title: "lecture",
            start: start.clone(),
            end: Some(end.clone()),
            rrule: Some("FREQ=WEEKLY;BYDAY=MO"),
        };
        a.add_event(lecture.clone()).unwrap();
        let backwards = NewEvent {
            start: end,
            end: Some(start.clone()),
            ..lecture.clone()
        };
        assert!(a.add_event(backwards).is_err());
        let bad_rule = NewEvent {
            rrule: Some("weekly"),
            ..lecture
        };
        assert!(a.add_event(bad_rule).is_err());

        sync(&mut a, &mut b);

        assert_eq!(b.events(), a.events());
        assert_eq!(b.events().len(), 1);
        assert_eq!(b.events()[0].start, start);
        assert!(b.tasks().is_empty());
        let id = b.events()[0].id.clone();
        b.delete_event(&id).unwrap();
        sync(&mut a, &mut b);
        assert!(a.events().is_empty());
    }

    #[test]
    fn old_plain_due_dates_are_still_read() {
        let mut a = TaskDoc::new();
        let t = a.add(task("old")).unwrap();
        let obj = a.task_obj(&t.id).unwrap();
        a.doc.put(&obj, "due", "2027-01-15").unwrap();
        a.doc.commit();
        let due = a.tasks()[0].due.clone().unwrap();
        assert!(due.all_day);
        assert_eq!(due.display(), "2027-01-15");
    }

    #[test]
    fn save_and_load_round_trip() {
        let mut a = TaskDoc::new();
        a.add(NewTask {
            due: day("2027-02-01"),
            rrule: Some("FREQ=WEEKLY"),
            ..task("persist me")
        })
        .unwrap();
        let loaded = TaskDoc::load(&a.save()).unwrap();
        assert_eq!(a.tasks(), loaded.tasks());
    }
}
