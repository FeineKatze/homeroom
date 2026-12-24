//! The shared Automerge document.
//!
//! Each task is a map stored at the document root under `task:<id>`. There is
//! deliberately no shared "tasks" container: two devices that create such a
//! container independently (before they ever synced) would end up with two
//! conflicting objects, and one side's tasks would be hidden.

use std::collections::BTreeMap;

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
    edit::{self, Change},
    error::{ErrorCode, fail},
    now_ms,
    query::{self, DateRange, ItemPage, PageRequest, TaskStatus},
    recur::{self, Agenda, Exception, Item, Records},
    revoke::Revocation,
    time::{When, check_rrule},
};

const TASK_PREFIX: &str = "task:";
const EVENT_PREFIX: &str = "event:";
// Per-date records of a series, each a single value. An exception is one value
// per field, `except:<id>:<date>:<field>`, so that devices changing different
// things about one date both keep their change. Before version 5 it was one
// JSON value at `except:<id>:<date>`, which is still read underneath.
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
/// * 5: exceptions stored field by field, so that edits to one date merge.
/// * 6: colors and descriptions.
/// * 7: color presets, and color and description per date of a series.
/// * 8: notes.
/// * 9: reminder times, and series split by a change of their rule.
/// * 10: reminders of tasks, and reminders at a time of day.
/// * 11: "Recently deleted" for tasks and events.
/// * 12: the `UID` of what was imported from a calendar file.
/// * 13: import groups.
/// * 14: a part of a split series ends where the next begins, and reads what
///   earlier parts hold for its dates.
pub const SCHEMA_VERSION: u32 = 14;

/// What a task or event without a color of its own reads as: a neutral gray.
pub const DEFAULT_COLOR: &str = "#808080";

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
    /// `#rrggbb`.
    pub color: String,
    pub description: Option<String>,
    /// The preset the color comes from.
    pub preset: Option<String>,
    /// See [`TaskDoc::set_reminder`].
    #[serde(default)]
    pub remind: Option<String>,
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
    /// `#rrggbb`.
    pub color: String,
    pub description: Option<String>,
    /// The preset the color comes from.
    pub preset: Option<String>,
    /// See [`TaskDoc::set_reminder`].
    #[serde(default)]
    pub remind: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct NewTask<'a> {
    pub title: &'a str,
    pub due: Option<When>,
    pub rrule: Option<&'a str>,
    /// `#rrggbb`; `None` or empty for the default.
    pub color: Option<&'a str>,
    pub description: Option<&'a str>,
    /// Id of a preset to take the color from; then `color` stays unset.
    pub preset: Option<&'a str>,
}

#[derive(Clone, Debug)]
pub struct NewEvent<'a> {
    pub title: &'a str,
    pub start: When,
    pub end: Option<When>,
    pub rrule: Option<&'a str>,
    /// `#rrggbb`; `None` or empty for the default.
    pub color: Option<&'a str>,
    pub description: Option<&'a str>,
    /// Id of a preset to take the color from; then `color` stays unset.
    pub preset: Option<&'a str>,
}

/// A description as typed. The inner `None` means there is none.
fn new_description(description: Option<&str>) -> Option<Option<&str>> {
    description.map(|d| Some(d.trim()).filter(|d| !d.is_empty()))
}

fn new_title(title: Option<&str>) -> Result<Option<&str>> {
    match title.map(str::trim) {
        Some("") => Err(fail(ErrorCode::EmptyTitle, "the title cannot be empty")),
        title => Ok(title),
    }
}

/// When an event happens. Stored as one value, so that concurrent edits cannot
/// pair one device's start with another's end.
#[derive(Serialize, Deserialize)]
struct Span {
    start: When,
    end: Option<When>,
}

/// A task or event as stored: for a series, the series rather than one date.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoredItem {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// The due time of a task, or the start of an event.
    pub when: Option<When>,
    pub end: Option<When>,
    pub rrule: Option<String>,
    /// Only tasks that do not repeat are done as a whole.
    pub done: bool,
    /// `#rrggbb`.
    pub color: String,
    pub description: Option<String>,
    /// The preset the color comes from.
    pub preset: Option<String>,
    /// When to remind of it; `None` for the standard time.
    pub remind: Option<String>,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Task,
    Event,
}

mod erase;
mod family;
mod import;
mod note;
mod preset;
mod repeat;
mod trash;
pub use import::{GroupPlan, ImportGroup, ImportOptions, Imported};
pub use note::{Note, NoteInfo, SavedNote};
pub use preset::ColorPreset;
pub use trash::Trashed;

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
        let changed = self.heads() != before;
        if changed {
            self.mend_parts()?;
        }
        Ok(changed)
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
            return Err(fail(
                ErrorCode::NewerData,
                format!(
                    "the data is in format {found}, this app understands {SCHEMA_VERSION}: \
                 update the app to make changes"
                ),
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

    /// Write a number into a task or event as another device might have.
    #[cfg(test)]
    pub(crate) fn set_field_for_test(&mut self, id: &str, field: &str, value: i64) {
        let obj = self
            .record(TASK_PREFIX, id)
            .or_else(|_| self.record(EVENT_PREFIX, id))
            .unwrap();
        self.doc.put(&obj, field, value).unwrap();
        self.doc.commit();
    }

    /// Write any text at the root as a faulty device might.
    #[cfg(test)]
    pub(crate) fn set_root_for_test(&mut self, key: &str, value: &str) {
        self.doc.put(ROOT, key, value).unwrap();
        self.doc.commit();
    }

    /// Like [`TaskDoc::set_field_for_test`], with a text.
    #[cfg(test)]
    pub(crate) fn set_text_for_test(&mut self, id: &str, field: &str, value: &str) {
        let obj = self
            .record(TASK_PREFIX, id)
            .or_else(|_| self.record(EVENT_PREFIX, id))
            .unwrap();
        self.doc.put(&obj, field, value).unwrap();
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
    fn create(&mut self, prefix: &str) -> Result<(String, ObjId, u64)> {
        self.create_as(prefix, None)
    }

    /// A new record under the id `wanted`, unless that is taken already.
    fn create_as(&mut self, prefix: &str, wanted: Option<&str>) -> Result<(String, ObjId, u64)> {
        let free = match wanted {
            Some(id) => self.doc.get(ROOT, format!("{prefix}{id}"))?.is_none(),
            None => false,
        };
        let id = match wanted {
            Some(id) if free => id.to_string(),
            _ => {
                let mut random = [0u8; 8];
                getrandom::fill(&mut random).map_err(|e| anyhow!("random: {e}"))?;
                HEXLOWER.encode(&random)
            }
        };
        let now = now_ms();
        let obj = self
            .doc
            .put_object(ROOT, format!("{prefix}{id}"), ObjType::Map)?;
        self.doc.put(&obj, "created_at", now as i64)?;
        self.doc.put(&obj, "updated_at", now as i64)?;
        Ok((id, obj, now))
    }

    pub fn add(&mut self, new: NewTask<'_>) -> Result<Task> {
        // Validate first: a failure must not leave half a task behind.
        let title = new_title(Some(new.title))?.unwrap_or_default();
        if let Some(due) = &new.due {
            due.validate()?;
        }
        if let Some(rule) = new.rrule {
            check_rrule(rule)?;
            if new.due.is_none() {
                return Err(fail(
                    ErrorCode::DateRequired,
                    "a repeating task needs a date",
                ));
            }
        }
        let color = self.new_color(None, new.color, new.preset)?.flatten();
        let description = new_description(new.description).flatten();
        let (id, obj, now) = self.create(TASK_PREFIX)?;
        self.doc.put(&obj, "title", title)?;
        self.put_details(&obj, Some(color.as_deref()), Some(description))?;
        self.doc.put(&obj, "done", false)?;
        if let Some(due) = &new.due {
            self.doc.put(&obj, "due_at", serde_json::to_string(due)?)?;
        }
        if let Some(rule) = new.rrule {
            self.doc.put(&obj, "rrule", rule)?;
        }
        self.stamp_schema()?;
        self.doc.commit();

        let (color, preset) = self.resolve_color(color.as_deref());
        Ok(Task {
            id,
            title: title.into(),
            done: false,
            due: new.due,
            rrule: new.rrule.map(Into::into),
            color,
            preset,
            description: description.map(Into::into),
            remind: None,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn add_event(&mut self, new: NewEvent<'_>) -> Result<CalendarEvent> {
        let title = new_title(Some(new.title))?.unwrap_or_default();
        new.start.validate()?;
        if let Some(end) = &new.end {
            end.validate()?;
            if end.utc_ms < new.start.utc_ms {
                return Err(fail(
                    ErrorCode::EndBeforeStart,
                    "an event cannot end before it starts",
                ));
            }
            edit::check_ends(&new.start, Some(end))?;
        }
        if let Some(rule) = new.rrule {
            check_rrule(rule)?;
        }
        let color = self.new_color(None, new.color, new.preset)?.flatten();
        let description = new_description(new.description).flatten();
        let (id, obj, now) = self.create(EVENT_PREFIX)?;
        self.doc.put(&obj, "title", title)?;
        self.put_details(&obj, Some(color.as_deref()), Some(description))?;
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

        let (color, preset) = self.resolve_color(color.as_deref());
        Ok(CalendarEvent {
            id,
            title: title.into(),
            start: span.start,
            end: span.end,
            rrule: new.rrule.map(Into::into),
            color,
            preset,
            description: description.map(Into::into),
            remind: None,
            created_at: now,
            updated_at: now,
        })
    }

    fn record(&self, prefix: &str, id: &str) -> Result<ObjId> {
        match self.doc.get(ROOT, format!("{prefix}{id}"))? {
            Some((Value::Object(ObjType::Map), obj)) => Ok(obj),
            _ => Err(fail(ErrorCode::NotFound, format!("nothing with id {id}"))),
        }
    }

    fn task_obj(&self, id: &str) -> Result<ObjId> {
        self.record(TASK_PREFIX, id)
    }

    fn remove(&mut self, prefix: &str, id: &str) -> Result<()> {
        self.record(prefix, id)?;
        self.close_earlier(prefix, id)?;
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
            return Err(fail(
                ErrorCode::RepeatingTask,
                "a repeating task is ticked off one date at a time",
            ));
        }
        let obj = self.task_obj(id)?;
        self.doc.put(&obj, "done", done)?;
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
        self.events_where(false)
    }

    /// The events in "Recently deleted", or all the others.
    fn events_where(&self, deleted: bool) -> Vec<CalendarEvent> {
        let mut events: Vec<CalendarEvent> = self
            .doc
            .keys(ROOT)
            .filter_map(|key| {
                let id = key.strip_prefix(EVENT_PREFIX)?;
                let obj = self.record(EVENT_PREFIX, id).ok()?;
                if self.is_trashed(&obj) != deleted {
                    return None;
                }
                let span: Span = serde_json::from_str(&self.string(&obj, "time")?).ok()?;
                let (color, preset) = self.paint(&obj);
                let rrule = self.rule_of(EVENT_PREFIX, id, &obj, Some(&span.start));
                Some(CalendarEvent {
                    id: id.to_string(),
                    title: self.string(&obj, "title").unwrap_or_default(),
                    start: span.start,
                    end: span.end,
                    rrule,
                    color,
                    preset,
                    description: self.string(&obj, "description"),
                    remind: self.string(&obj, "remind"),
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
            let due = self.due(&obj)?;
            let rule = self.rule_of(TASK_PREFIX, id, &obj, Some(&due))?;
            Some((due, rule))
        });
        let event = || {
            let obj = self.record(EVENT_PREFIX, id).ok()?;
            let span: Span = serde_json::from_str(&self.string(&obj, "time")?).ok()?;
            let rule = self.rule_of(EVENT_PREFIX, id, &obj, Some(&span.start))?;
            Some((span.start, rule))
        };
        task.or_else(event).ok_or_else(|| {
            fail(
                ErrorCode::NotRepeating,
                format!("nothing repeating with id {id}"),
            )
        })
    }

    /// Finish a change: note the format and commit.
    fn commit(&mut self) -> Result<()> {
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    fn touch(&mut self, obj: &ObjId) -> Result<()> {
        self.doc.put(obj, "updated_at", now_ms() as i64)?;
        self.commit()
    }

    /// Write a record's color and description. The outer `None` leaves a
    /// field alone, the inner one removes it. Only what differs is written.
    fn put_details(
        &mut self,
        obj: &ObjId,
        color: Option<Option<&str>>,
        description: Option<Option<&str>>,
    ) -> Result<()> {
        for (key, value) in [("color", color), ("description", description)] {
            let Some(value) = value else { continue };
            if self.string(obj, key).as_deref() == value {
                continue;
            }
            match value {
                Some(value) => self.doc.put(obj, key, value)?,
                None => self.doc.delete(obj, key)?,
            }
        }
        Ok(())
    }

    fn paint(&self, obj: &ObjId) -> (String, Option<String>) {
        self.resolve_color(self.string(obj, "color").as_deref())
    }

    pub fn item_by_id(&self, id: &str) -> Result<StoredItem> {
        if let Some(task) = self.tasks().into_iter().find(|t| t.id == id) {
            return Ok(StoredItem {
                id: task.id,
                kind: Kind::Task,
                title: task.title,
                when: task.due,
                end: None,
                rrule: task.rrule,
                done: task.done,
                color: task.color,
                preset: task.preset,
                description: task.description,
                remind: task.remind,
            });
        }
        let event = self.events().into_iter().find(|e| e.id == id);
        let event =
            event.ok_or_else(|| fail(ErrorCode::NotFound, format!("nothing with id {id}")))?;
        Ok(StoredItem {
            id: event.id,
            kind: Kind::Event,
            title: event.title,
            when: Some(event.start),
            end: event.end,
            rrule: event.rrule,
            done: false,
            color: event.color,
            preset: event.preset,
            description: event.description,
            remind: event.remind,
        })
    }

    /// Change the title, due time or zone of a task. For a series this moves
    /// every date; changes to single dates stay with the date they belong to.
    pub fn update_task(&mut self, id: &str, change: &Change<'_>) -> Result<()> {
        let obj = self.task_obj(id)?;
        if change.end.is_some() {
            return Err(fail(ErrorCode::InvalidInput, "a task has no end"));
        }
        let title = new_title(change.title)?;
        let stored = self.string(&obj, "color");
        let color = self.new_color(stored.as_deref(), change.color, change.preset)?;
        let old = self.due(&obj);
        let (due, _) = edit::apply(change, old.as_ref(), None)?;
        if due.is_none() && self.string(&obj, "rrule").is_some() {
            return Err(fail(
                ErrorCode::DateRequired,
                "a repeating task needs a date",
            ));
        }
        // Only what differs is written, so that nothing else is overwritten.
        if let Some(title) = title.filter(|t| self.string(&obj, "title").as_deref() != Some(*t)) {
            self.doc.put(&obj, "title", title)?;
        }
        if due != old {
            match &due {
                Some(due) => {
                    self.doc.put(&obj, "due_at", serde_json::to_string(due)?)?;
                }
                None => {
                    // Also the plain date written before version 3.
                    for key in ["due_at", "due"] {
                        if self.scalar(&obj, key).is_some() {
                            self.doc.delete(&obj, key)?;
                        }
                    }
                }
            }
        }
        let description = new_description(change.description);
        self.put_details(&obj, color.as_ref().map(Option::as_deref), description)?;
        self.touch(&obj)
    }

    /// Like [`TaskDoc::update_task`], for an event.
    pub fn update_event(&mut self, id: &str, change: &Change<'_>) -> Result<()> {
        let obj = self.record(EVENT_PREFIX, id)?;
        let title = new_title(change.title)?;
        let stored = self.string(&obj, "color");
        let color = self.new_color(stored.as_deref(), change.color, change.preset)?;
        let old: Span = serde_json::from_str(
            &self
                .string(&obj, "time")
                .ok_or_else(|| fail(ErrorCode::DataDamaged, format!("event {id} has no time")))?,
        )?;
        let (start, end) = edit::apply(change, Some(&old.start), old.end.as_ref())?;
        let start = start.ok_or_else(|| fail(ErrorCode::DateRequired, "an event needs a start"))?;
        if let Some(title) = title.filter(|t| self.string(&obj, "title").as_deref() != Some(*t)) {
            self.doc.put(&obj, "title", title)?;
        }
        if start != old.start || end != old.end {
            edit::check_ends(&start, end.as_ref())?;
            let span = serde_json::to_string(&Span { start, end })?;
            self.doc.put(&obj, "time", span)?;
        }
        let description = new_description(change.description);
        self.put_details(&obj, color.as_ref().map(Option::as_deref), description)?;
        self.touch(&obj)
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

    /// The occurrence on `date` as the rule gives it, before any exception.
    fn check_occurrence(&self, id: &str, date: Date) -> Result<When> {
        let (start, rule) = self.series(id)?;
        recur::occurrences(&start, &rule, date, date)?
            .pop()
            .map(|(_, when)| when)
            .ok_or_else(|| {
                fail(
                    ErrorCode::NotAnOccurrence,
                    format!("the series does not occur on {date}"),
                )
            })
    }

    fn exception(&self, id: &str, date: Date) -> Option<Exception> {
        self.exceptions(id)
            .into_iter()
            .find_map(|(d, e)| (d == date).then_some(e))
    }

    fn put_exception(
        &mut self,
        id: &str,
        date: Date,
        field: &str,
        value: ScalarValue,
    ) -> Result<()> {
        self.doc.put(
            ROOT,
            format!("{EXCEPTION_PREFIX}{id}:{date}:{field}"),
            value,
        )?;
        for other in self.earlier_parts(id, date) {
            let key = format!("{EXCEPTION_PREFIX}{other}:{date}:{field}");
            if self.scalar(&ROOT, &key).is_some() {
                self.doc.delete(ROOT, key)?;
            }
        }
        Ok(())
    }

    /// Leave one date out, or bring it back with the changes it had.
    pub fn set_cancelled(&mut self, id: &str, date: Date, cancelled: bool) -> Result<()> {
        self.check_occurrence(id, date)?;
        self.put_exception(id, date, "cancelled", cancelled.into())?;
        self.commit()
    }

    /// Move or rename one date. An empty title follows the series again.
    pub fn edit_occurrence(&mut self, id: &str, date: Date, change: &Change<'_>) -> Result<()> {
        let base = self.check_occurrence(id, date)?;
        let record = self.item_by_id(id)?;
        if record.kind == Kind::Task && change.end.is_some() {
            return Err(fail(ErrorCode::InvalidInput, "a task has no end"));
        }
        let current = self.exception(id, date).unwrap_or_default();
        let start = current.start.clone().unwrap_or_else(|| base.clone());
        let end = current.end.clone().or_else(|| {
            let (series_start, series_end) = (record.when.as_ref()?, record.end.as_ref()?);
            (!current.no_end)
                .then(|| recur::end_of(series_start, series_end, &start))
                .flatten()
        });
        let (new_start, new_end) = edit::apply(change, Some(&start), end.as_ref())?;
        let new_start =
            new_start.ok_or_else(|| fail(ErrorCode::DateRequired, "an occurrence needs a date"))?;
        // What the date shows now is its own color or the series'.
        let shown = current.color.clone().or_else(|| {
            let preset = record.preset.as_ref()?;
            Some(format!("{}@{preset}", record.color))
        });
        let color = self.new_color(shown.as_deref(), change.color, change.preset)?;
        if let Some(title) = change.title {
            let title = title.trim();
            let value = match title {
                "" => ScalarValue::Null,
                title => title.into(),
            };
            if current.title.as_deref().unwrap_or("") != title {
                self.put_exception(id, date, "title", value)?;
            }
        }
        if new_start != start || new_end != end {
            edit::check_ends(&new_start, new_end.as_ref())?;
            let span = serde_json::to_string(&Span {
                start: new_start,
                end: new_end,
            })?;
            self.put_exception(id, date, "time", span.into())?;
        }
        // Removed means: as the series has it.
        let fields = [
            ("color", color, current.color),
            (
                "description",
                new_description(change.description).map(|d| d.map(Into::into)),
                current.description,
            ),
        ];
        for (field, new, old) in fields {
            if let Some(new) = new.filter(|new| *new != old) {
                let value = new.map_or(ScalarValue::Null, |v| v.as_str().into());
                self.put_exception(id, date, field, value)?;
            }
        }
        self.commit()
    }

    /// Drop every change to one date, cancelling included.
    pub fn reset_occurrence(&mut self, id: &str, date: Date) -> Result<()> {
        self.check_occurrence(id, date)?;
        let legacy = format!("{EXCEPTION_PREFIX}{id}:{date}");
        if self.scalar(&ROOT, &legacy).is_some() {
            self.doc.delete(ROOT, legacy)?;
        }
        // Written rather than deleted: a deletion loses against a concurrent
        // change without a trace.
        self.put_exception(id, date, "cancelled", false.into())?;
        self.put_exception(id, date, "time", ScalarValue::Null)?;
        self.put_exception(id, date, "title", ScalarValue::Null)?;
        self.put_exception(id, date, "color", ScalarValue::Null)?;
        self.put_exception(id, date, "description", ScalarValue::Null)?;
        self.commit()
    }

    /// The dates left out of a series, so that they can be brought back.
    pub fn cancelled_occurrences(&self, id: &str) -> Result<Vec<Item>> {
        let record = self.item_by_id(id)?;
        let mut items = Vec::new();
        for (date, exception) in self.exceptions(id) {
            if !exception.cancelled {
                continue;
            }
            // Skips dates the series no longer has.
            let Ok(base) = self.check_occurrence(id, date) else {
                continue;
            };
            let when = exception.start.clone().unwrap_or(base);
            items.push(Item {
                id: id.into(),
                date: Some(date.to_string()),
                title: exception
                    .title
                    .clone()
                    .unwrap_or_else(|| record.title.clone()),
                end: exception.end.clone().or_else(|| {
                    let (start, end) = (record.when.as_ref()?, record.end.as_ref()?);
                    recur::end_of(start, end, &when)
                }),
                when: Some(when),
                rrule: record.rrule.clone(),
                done: self.done_on(id, date),
                color: match &exception.color {
                    Some(own) => self.resolve_color(Some(own)).0,
                    None => record.color.clone(),
                },
                preset: match &exception.color {
                    Some(own) => self.resolve_color(Some(own)).1,
                    None => record.preset.clone(),
                },
                description: exception
                    .description
                    .clone()
                    .or_else(|| record.description.clone()),
                changed: exception.changes(),
                remind: record.remind.clone(),
            });
        }
        Ok(items)
    }

    pub fn set_occurrence_done(&mut self, id: &str, date: Date, done: bool) -> Result<()> {
        self.task_obj(id)?;
        self.check_occurrence(id, date)?;
        // Unticking writes `false`, so that it wins over an older tick.
        self.doc
            .put(ROOT, format!("{DONE_PREFIX}{id}:{date}"), done)?;
        for other in self.earlier_parts(id, date) {
            let key = format!("{DONE_PREFIX}{other}:{date}");
            if self.scalar(&ROOT, &key).is_some() {
                self.doc.delete(ROOT, key)?;
            }
        }
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
    }

    /// Tasks and events as they should be listed on `today`.
    pub fn agenda(&self, today: Date) -> Agenda {
        recur::agenda(&self.tasks(), &self.events(), self, today)
    }

    pub fn list_tasks(
        &self,
        today: Date,
        range: Option<DateRange>,
        status: TaskStatus,
        page: PageRequest,
    ) -> Result<ItemPage> {
        query::tasks(&self.tasks(), self, today, range, status, page)
    }

    pub fn list_events(&self, range: DateRange, page: PageRequest) -> Result<ItemPage> {
        query::events(&self.events(), self, range, page)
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
        self.tasks_where(false)
    }

    /// The tasks in "Recently deleted", or all the others.
    fn tasks_where(&self, deleted: bool) -> Vec<Task> {
        let mut tasks: Vec<Task> = self
            .doc
            .keys(ROOT)
            .filter_map(|key| {
                let id = key.strip_prefix(TASK_PREFIX)?;
                let obj = self.task_obj(id).ok()?;
                if self.is_trashed(&obj) != deleted {
                    return None;
                }
                let (color, preset) = self.paint(&obj);
                Some(Task {
                    id: id.to_string(),
                    title: self.string(&obj, "title").unwrap_or_default(),
                    done: matches!(self.scalar(&obj, "done"), Some(ScalarValue::Boolean(true))),
                    due: self.due(&obj),
                    rrule: self.rule_of(TASK_PREFIX, id, &obj, self.due(&obj).as_ref()),
                    color,
                    preset,
                    description: self.string(&obj, "description"),
                    remind: self.string(&obj, "remind"),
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
        let changed = self.heads() != before;
        if changed {
            self.mend_parts()?;
        }
        Ok(changed)
    }
}

impl Records for TaskDoc {
    fn exceptions(&self, id: &str) -> Vec<(Date, Exception)> {
        let mut found: BTreeMap<Date, Exception> = BTreeMap::new();
        // Its own records, then those of earlier parts, which override them.
        let mut parts = vec![id.to_string()];
        parts.extend(self.earlier_parts(id, Date::MAX));
        // A date's old single value sorts before its fields, which override it.
        let keys = parts.iter().flat_map(|part| {
            let prefix = format!("{EXCEPTION_PREFIX}{part}:");
            let keys = self.keys_with(&prefix);
            keys.into_iter()
                .map(move |key| (part.as_str(), prefix.len(), key))
        });
        for (part, skip, key) in keys {
            let Some(rest) = key.get(skip..) else {
                continue;
            };
            let (date, field) = rest.split_once(':').unwrap_or((rest, ""));
            let Ok(date) = date.parse::<Date>() else {
                continue;
            };
            // An earlier part's record counts only for the dates of this one.
            if part != id && !self.earlier_parts(id, date).iter().any(|p| p == part) {
                continue;
            }
            let Some(value) = self.scalar(&ROOT, &key) else {
                continue;
            };
            let text = value.as_str();
            let exception = found.entry(date).or_default();
            match field {
                "" => {
                    if let Some(e) = text.and_then(|t| serde_json::from_str(t).ok()) {
                        *exception = e;
                    }
                }
                "cancelled" => exception.cancelled = value.as_bool().unwrap_or(false),
                "title" => exception.title = text.map(Into::into),
                "color" => exception.color = text.map(Into::into),
                "description" => exception.description = text.map(Into::into),
                "time" => {
                    let span: Option<Span> = text.and_then(|t| serde_json::from_str(t).ok());
                    exception.no_end = span.as_ref().is_some_and(|s| s.end.is_none());
                    (exception.start, exception.end) = match span {
                        Some(span) => (Some(span.start), span.end),
                        None => (None, None),
                    };
                }
                _ => {}
            }
        }
        found.into_iter().collect()
    }

    fn resolve_color(&self, stored: &str) -> (String, Option<String>) {
        TaskDoc::resolve_color(self, Some(stored))
    }

    fn done_on(&self, id: &str, date: Date) -> bool {
        let read = |part: &str| {
            self.scalar(&ROOT, &format!("{DONE_PREFIX}{part}:{date}"))
                .and_then(|v| v.as_bool())
        };
        let mut older = self.earlier_parts(id, date).into_iter().rev();
        older
            .find_map(|part| read(&part))
            .or_else(|| read(id))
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

    fn title(title: &str) -> Change<'_> {
        Change {
            title: Some(title),
            ..Change::default()
        }
    }

    fn start(start: &str) -> Change<'_> {
        Change {
            start: Some(start),
            ..Change::default()
        }
    }

    /// A weekly event, Mondays 09:00 to 10:30, and a fork of the document.
    fn two_with_a_series() -> (TaskDoc, TaskDoc, String) {
        let at = |s| When::parse(s, Some("Europe/Berlin")).unwrap();
        let mut a = TaskDoc::new();
        let id = a
            .add_event(NewEvent {
                color: None,
                preset: None,
                description: None,
                title: "lecture",
                start: at("2027-01-04T09:00"),
                end: Some(at("2027-01-04T10:30")),
                rrule: Some("FREQ=WEEKLY"),
            })
            .unwrap()
            .id;
        let b = a.fork();
        (a, b, id)
    }

    const DATE: Date = jiff::civil::date(2027, 1, 11);

    /// The occurrence of `DATE`, if it is not cancelled. Both must agree.
    fn occurrence(a: &TaskDoc, b: &TaskDoc) -> Option<Item> {
        let on = |doc: &TaskDoc| {
            doc.agenda(jiff::civil::date(2027, 1, 4))
                .events
                .into_iter()
                .find(|i| i.date.as_deref() == Some("2027-01-11"))
        };
        assert_eq!(on(a), on(b));
        on(a)
    }

    fn local(when: &Option<When>) -> String {
        when.as_ref().unwrap().local()
    }

    #[test]
    fn colors_and_descriptions() {
        let (mut a, mut b, id) = two_with_a_series();
        assert_eq!(a.item_by_id(&id).unwrap().color, DEFAULT_COLOR);
        let color = Change {
            color: Some("#FF8800"),
            ..Change::default()
        };
        let note = Change {
            description: Some("  Bring the book\n"),
            ..Change::default()
        };
        a.update_event(&id, &color).unwrap();
        b.update_event(&id, &note).unwrap();
        sync(&mut a, &mut b);
        // Both survive, and every date of the series has them.
        let item = occurrence(&a, &b).unwrap();
        assert_eq!(item.color, "#ff8800");
        assert_eq!(item.description.as_deref(), Some("Bring the book"));

        let clear = Change {
            color: Some(""),
            description: Some(""),
            ..Change::default()
        };
        a.update_event(&id, &clear).unwrap();
        let stored = a.item_by_id(&id).unwrap();
        assert_eq!(
            (stored.color.as_str(), stored.description),
            (DEFAULT_COLOR, None)
        );

        for bad in ["red", "#12345", "#12345g"] {
            let bad = NewTask {
                title: "x",
                color: Some(bad),
                ..NewTask::default()
            };
            let error = a.add(bad).unwrap_err();
            assert_eq!(crate::code_of(&error), ErrorCode::InvalidColor);
        }
        assert!(a.tasks().is_empty());
    }

    #[test]
    fn concurrent_move_and_rename_of_one_date_both_survive() {
        let (mut a, mut b, id) = two_with_a_series();
        a.edit_occurrence(&id, DATE, &start("2027-01-12T14:00"))
            .unwrap();
        b.edit_occurrence(&id, DATE, &title("guest lecture"))
            .unwrap();

        sync(&mut a, &mut b);

        let item = occurrence(&a, &b).unwrap();
        assert_eq!(item.title, "guest lecture");
        assert_eq!(local(&item.when), "2027-01-12T14:00");
        // The length came along.
        assert_eq!(local(&item.end), "2027-01-12T15:30");
        assert!(item.changed);
    }

    #[test]
    fn concurrent_moves_of_one_date_converge_on_one_of_them() {
        let (mut a, mut b, id) = two_with_a_series();
        a.edit_occurrence(&id, DATE, &start("2027-01-12T14:00"))
            .unwrap();
        b.edit_occurrence(&id, DATE, &start("2027-01-13T16:00"))
            .unwrap();

        sync(&mut a, &mut b);

        let item = occurrence(&a, &b).unwrap();
        // Start and end come from the same device.
        let pair = (local(&item.when), local(&item.end));
        assert!(
            pair == ("2027-01-12T14:00".into(), "2027-01-12T15:30".into())
                || pair == ("2027-01-13T16:00".into(), "2027-01-13T17:30".into()),
            "{pair:?}"
        );
    }

    #[test]
    fn cancelling_beats_a_concurrent_edit_which_restoring_brings_back() {
        let (mut a, mut b, id) = two_with_a_series();
        a.set_cancelled(&id, DATE, true).unwrap();
        b.edit_occurrence(&id, DATE, &title("room changed"))
            .unwrap();

        sync(&mut a, &mut b);
        assert_eq!(occurrence(&a, &b), None);
        assert_eq!(
            a.cancelled_occurrences(&id).unwrap()[0].title,
            "room changed"
        );

        b.set_cancelled(&id, DATE, false).unwrap();
        sync(&mut a, &mut b);
        assert_eq!(occurrence(&a, &b).unwrap().title, "room changed");
        assert!(a.cancelled_occurrences(&id).unwrap().is_empty());

        a.reset_occurrence(&id, DATE).unwrap();
        sync(&mut a, &mut b);
        let item = occurrence(&a, &b).unwrap();
        assert_eq!((item.title.as_str(), item.changed), ("lecture", false));
    }

    #[test]
    fn concurrent_series_and_occurrence_edits_merge() {
        let (mut a, mut b, id) = two_with_a_series();
        a.update_event(&id, &start("2027-01-04T11:00")).unwrap();
        a.update_event(&id, &title("seminar")).unwrap();
        b.edit_occurrence(&id, DATE, &title("exam")).unwrap();

        sync(&mut a, &mut b);

        let item = occurrence(&a, &b).unwrap();
        assert_eq!(item.title, "exam");
        assert_eq!(local(&item.when), "2027-01-11T11:00");
        assert_eq!(local(&item.end), "2027-01-11T12:30");
        assert_eq!(a.item_by_id(&id).unwrap().title, "seminar");
    }

    #[test]
    fn editing_times_and_zones() {
        let (mut a, _, id) = two_with_a_series();
        let zone = |tz| Change {
            tz: Some(tz),
            ..Change::default()
        };
        // The wall-clock time stays, in the other zone.
        a.update_event(&id, &zone("Europe/London")).unwrap();
        let record = a.item_by_id(&id).unwrap();
        assert_eq!(record.when.as_ref().unwrap().tz, "Europe/London");
        assert_eq!(local(&record.when), "2027-01-04T09:00");
        assert_eq!(local(&record.end), "2027-01-04T10:30");
        // To all day: the old length means nothing.
        a.update_event(&id, &start("2027-01-04")).unwrap();
        let record = a.item_by_id(&id).unwrap();
        assert!(record.when.unwrap().all_day && record.end.is_none());

        let bad = |doc: &mut TaskDoc, change: Change| doc.update_event(&id, &change).is_err();
        assert!(bad(&mut a, start("")));
        assert!(bad(&mut a, title("  ")));
        assert!(bad(&mut a, zone("Mars/Olympus")));
        assert!(bad(
            &mut a,
            Change {
                end: Some("2027-01-01"),
                ..Change::default()
            }
        ));

        let t = a.add(task("essay")).unwrap();
        a.update_task(&t.id, &start("2027-02-01T12:00")).unwrap();
        assert_eq!(
            local(&a.item_by_id(&t.id).unwrap().when),
            "2027-02-01T12:00"
        );
        a.update_task(&t.id, &start("")).unwrap();
        assert_eq!(a.item_by_id(&t.id).unwrap().when, None);
    }

    #[test]
    fn one_date_can_lose_its_end() {
        let (mut a, b, id) = two_with_a_series();
        let no_end = Change {
            end: Some(""),
            ..Change::default()
        };
        a.edit_occurrence(&id, DATE, &no_end).unwrap();
        let shown = |doc: &TaskDoc| doc.agenda(DATE).events.remove(0);
        assert_eq!(shown(&a).end, None);
        assert!(shown(&b).end.is_some());
    }

    #[test]
    fn exceptions_written_before_version_5_are_still_read() {
        let (mut a, _, id) = two_with_a_series();
        let old = r#"{"cancelled":false,"title":"old form"}"#;
        a.doc
            .put(ROOT, format!("except:{id}:2027-01-11"), old)
            .unwrap();
        a.doc.commit();
        assert_eq!(occurrence(&a, &a).unwrap().title, "old form");
        // A newer field is laid over it.
        a.edit_occurrence(&id, DATE, &start("2027-01-12T09:00"))
            .unwrap();
        assert_eq!(occurrence(&a, &a).unwrap().title, "old form");
        a.reset_occurrence(&id, DATE).unwrap();
        assert_eq!(occurrence(&a, &a).unwrap().title, "lecture");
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
        b.update_task(&milk.id, &title("oat milk")).unwrap();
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
        a.update_task(&t.id, &title("title from a")).unwrap();
        b.update_task(&t.id, &title("title from b")).unwrap();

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
            color: None,
            preset: None,
            description: None,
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
