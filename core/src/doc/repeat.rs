//! Changing how something repeats, and when to remind of it.
//!
//! A new rule applies from one date on: the old series ends the day before, and
//! a new one begins there and takes the later per-date records with it.

use anyhow::Result;
use automerge::{ObjType, ROOT, ScalarValue, transaction::Transactable};
use jiff::{ToSpan, civil::Date};

use super::import::{IMPORT_FIELD, UID_FIELD};
use super::{DONE_PREFIX, EVENT_PREFIX, EXCEPTION_PREFIX, Span, TASK_PREFIX, TaskDoc};
use crate::{
    error::{ErrorCode, fail},
    now_ms,
    recur::{self, Records},
    time::check_rrule,
};

/// How far ahead to look for the date a change starts at.
pub(super) const YEARS_AHEAD: i64 = 10;
/// Reminders further off than this are surely a mistake.
const MAX_MINUTES: i64 = 60 * 24 * 366;

/// Whether `text` is `d<days>@HH:MM`.
fn at_a_time(text: &str) -> bool {
    let parts = text.strip_prefix('d').and_then(|t| t.split_once('@'));
    parts.is_some_and(|(days, time)| {
        days.parse::<u16>().is_ok_and(|d| d <= 366)
            && time.len() == 5
            && time.parse::<jiff::civil::Time>().is_ok()
    })
}

/// `rule` ending on `last`, whatever ended it before.
pub(super) fn ending_on(rule: &str, last: Date) -> String {
    let mut parts: Vec<&str> = rule
        .split(';')
        .filter(|p| !p.starts_with("UNTIL=") && !p.starts_with("COUNT="))
        .collect();
    let until = format!(
        "UNTIL={:04}{:02}{:02}",
        last.year(),
        last.month(),
        last.day()
    );
    parts.push(&until);
    parts.join(";")
}

const NOTIFY_ON_START_KEY: &str = "notify_on_start";

impl TaskDoc {
    /// Make a task or event repeat by `rule` from the date `from` on; `None` is
    /// its first. An empty rule means once. Returns the id of the record that
    /// has `from` afterwards.
    pub fn set_repeat(&mut self, id: &str, from: Option<Date>, rule: &str) -> Result<String> {
        let rule = Some(rule.trim()).filter(|r| !r.is_empty());
        if let Some(rule) = rule {
            check_rrule(rule)?;
        }
        let (prefix, obj) = match self.record(TASK_PREFIX, id) {
            Ok(obj) => (TASK_PREFIX, obj),
            Err(_) => (EVENT_PREFIX, self.record(EVENT_PREFIX, id)?),
        };
        let old = self.string(&obj, "rrule");
        if old.as_deref() == rule {
            return Ok(id.into());
        }
        let task = prefix == TASK_PREFIX;

        let Some(old) = old else {
            let Some(rule) = rule else {
                return Ok(id.into());
            };
            if task {
                let due = self.due(&obj).ok_or_else(|| {
                    fail(ErrorCode::DateRequired, "a repeating task needs a date")
                })?;
                // Being done now belongs to the first date.
                if self.scalar(&obj, "done").and_then(|v| v.as_bool()) == Some(true)
                    && let Some(date) = recur::date_of(&due)
                {
                    self.doc
                        .put(ROOT, format!("{DONE_PREFIX}{id}:{date}"), true)?;
                    self.doc.put(&obj, "done", false)?;
                }
            }
            self.doc.put(&obj, "rrule", rule)?;
            self.touch(&obj)?;
            return Ok(id.into());
        };

        let (start, _) = self.series(id)?;
        let first = recur::date_of(&start)
            .ok_or_else(|| fail(ErrorCode::DataDamaged, "the series has no readable date"))?;
        let from = from.unwrap_or(first).max(first);
        let (pivot, when) =
            recur::occurrences(&start, &old, from, from.saturating_add(YEARS_AHEAD.years()))?
                .into_iter()
                .next()
                .ok_or_else(|| fail(ErrorCode::NotAnOccurrence, "the series has ended by then"))?;
        let earlier = pivot > first
            && !recur::occurrences(&start, &old, first, pivot.saturating_sub(1.days()))?.is_empty();
        let exception = self.exception(id, pivot).unwrap_or_default();
        let done = self.done_on(id, pivot);

        let (new_id, new_obj) = if earlier {
            // The same on every device, so that two doing this make one series.
            let new_id = self.part_id(prefix, id, pivot)?;
            let new_obj = self
                .doc
                .put_object(ROOT, format!("{prefix}{new_id}"), ObjType::Map)?;
            for key in [
                "title",
                "color",
                "description",
                "remind",
                UID_FIELD,
                IMPORT_FIELD,
            ] {
                if let Some(value) = self.string(&obj, key) {
                    self.doc.put(&new_obj, key, value)?;
                }
            }
            let created = self.timestamp(&obj, "created_at");
            self.doc.put(&new_obj, "created_at", created as i64)?;
            if task {
                self.doc
                    .put(&new_obj, "due_at", serde_json::to_string(&when)?)?;
                self.doc.put(&new_obj, "done", false)?;
            } else {
                let span: Span =
                    serde_json::from_str(&self.string(&obj, "time").unwrap_or_default())?;
                let end = span
                    .end
                    .and_then(|end| recur::end_of(&span.start, &end, &when));
                let span = Span {
                    start: when.clone(),
                    end,
                };
                self.doc
                    .put(&new_obj, "time", serde_json::to_string(&span)?)?;
            }
            self.doc.put(
                &obj,
                "rrule",
                ending_on(&old, pivot.saturating_sub(1.days())),
            )?;
            self.doc.put(&obj, "updated_at", now_ms() as i64)?;
            (new_id, new_obj)
        } else {
            (id.to_string(), obj.clone())
        };

        match rule {
            Some(rule) => {
                self.doc.put(&new_obj, "rrule", rule)?;
                if earlier {
                    self.move_dates(id, &new_id, pivot)?;
                }
            }
            None => {
                // What differed on the one date left becomes its own.
                if self.scalar(&new_obj, "rrule").is_some() {
                    self.doc.delete(&new_obj, "rrule")?;
                }
                if let Some(title) = &exception.title {
                    self.doc.put(&new_obj, "title", title.as_str())?;
                }
                self.put_details(
                    &new_obj,
                    exception.color.as_deref().map(Some),
                    exception.description.as_deref().map(Some),
                )?;
                if task {
                    let due = exception.start.as_ref().unwrap_or(&when);
                    self.doc
                        .put(&new_obj, "due_at", serde_json::to_string(due)?)?;
                    self.doc.put(&new_obj, "done", done)?;
                } else {
                    let span: Span =
                        serde_json::from_str(&self.string(&new_obj, "time").unwrap_or_default())?;
                    let moved = exception.start.clone().unwrap_or(when.clone());
                    let end = exception.end.clone().or_else(|| {
                        let end = span.end.as_ref().filter(|_| !exception.no_end)?;
                        recur::end_of(&span.start, end, &moved)
                    });
                    let span = Span { start: moved, end };
                    self.doc
                        .put(&new_obj, "time", serde_json::to_string(&span)?)?;
                }
                // Only dates from here on go; earlier ones are still a series.
                let mut parts = vec![id.to_string()];
                parts.extend(self.earlier_parts(id, pivot));
                let keys: Vec<_> = parts.iter().flat_map(|p| self.date_keys(p)).collect();
                for (key, date) in keys {
                    if date >= pivot {
                        self.doc.delete(ROOT, key)?;
                    }
                }
            }
        }
        if earlier {
            self.remember_split(&new_obj)?;
        }
        self.touch(&new_obj)?;
        Ok(new_id)
    }

    /// The per-date records of a series, with their dates.
    fn date_keys(&self, id: &str) -> Vec<(String, Date)> {
        [EXCEPTION_PREFIX, DONE_PREFIX]
            .iter()
            .flat_map(|kind| {
                let prefix = format!("{kind}{id}:");
                self.keys_with(&prefix).into_iter().filter_map(move |key| {
                    let date = key[prefix.len()..].split(':').next()?.parse().ok()?;
                    Some((key, date))
                })
            })
            .collect()
    }

    fn move_dates(&mut self, from: &str, to: &str, since: Date) -> Result<()> {
        let mut parts = vec![from.to_string()];
        parts.extend(self.earlier_parts(from, since));
        for part in parts {
            for (key, date) in self.date_keys(&part) {
                if date < since {
                    continue;
                }
                let Some(value) = self.scalar(&ROOT, &key) else {
                    continue;
                };
                let moved = key.replacen(&format!(":{part}:"), &format!(":{to}:"), 1);
                self.doc.put(ROOT, moved, value)?;
                self.doc.delete(ROOT, key)?;
            }
        }
        Ok(())
    }

    /// Whether new items are to notify when they start as well, unless unticked.
    pub fn notify_on_start(&self) -> bool {
        self.scalar(&ROOT, NOTIFY_ON_START_KEY)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn set_notify_on_start(&mut self, on: bool) -> Result<()> {
        self.doc.put(ROOT, NOTIFY_ON_START_KEY, on)?;
        self.commit()
    }

    /// When to remind of a task or event: empty for the standard time, `off`,
    /// minutes before it is due or starts (negative: after the start of an
    /// all-day one), or `d<days>@HH:MM` for a time of day so many days before.
    /// Any of these may end in `+start`, to also ring at the start.
    pub fn set_reminder(&mut self, id: &str, remind: &str) -> Result<()> {
        let obj = self
            .record(TASK_PREFIX, id)
            .or_else(|_| self.record(EVENT_PREFIX, id))?;
        let remind = remind.trim();
        let (base, _) = crate::reminders::split_remind(Some(remind));
        let base = base.unwrap_or_default();
        let minutes = base.parse::<i64>().is_ok_and(|m| m.abs() <= MAX_MINUTES);
        if !(base.is_empty() || base == "off" || minutes || at_a_time(base)) {
            return Err(fail(ErrorCode::InvalidInput, "not a reminder time"));
        }
        if self.string(&obj, "remind").unwrap_or_default() == remind {
            return Ok(());
        }
        match remind {
            "" => self.doc.delete(&obj, "remind")?,
            value => self.doc.put(&obj, "remind", ScalarValue::from(value))?,
        }
        self.touch(&obj)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::When;
    use crate::{
        Change, NewEvent, NewTask,
        query::{DateRange, PageRequest},
        recur::Item,
    };

    fn at(local: &str) -> When {
        When::parse(local, Some("Europe/Berlin")).unwrap()
    }

    fn day(date: &str) -> Date {
        date.parse().unwrap()
    }

    /// Mondays from 2026-12-07, at 17:00 for an hour.
    fn choir() -> (TaskDoc, String) {
        let mut doc = TaskDoc::new();
        let new = NewEvent {
            title: "choir",
            start: at("2026-12-07T17:00"),
            end: Some(at("2026-12-07T18:00")),
            rrule: Some("FREQ=WEEKLY"),
            color: None,
            description: None,
            preset: None,
        };
        let id = doc.add_event(new).unwrap().id;
        (doc, id)
    }

    fn listed(doc: &TaskDoc) -> Vec<(String, String)> {
        let range = DateRange {
            from: day("2026-12-01"),
            to: day("2027-02-28"),
        };
        let page = PageRequest {
            offset: 0,
            limit: 500,
        };
        let shown = |i: Item| {
            let local = i.when.unwrap().local();
            (local, i.title)
        };
        doc.list_events(range, page)
            .unwrap()
            .items
            .into_iter()
            .map(shown)
            .collect()
    }

    fn starts(doc: &TaskDoc) -> Vec<String> {
        listed(doc).into_iter().map(|(start, _)| start).collect()
    }

    #[test]
    fn a_new_rule_applies_from_the_edited_date_on() {
        let (mut doc, id) = choir();
        let renamed = Change {
            title: Some("concert"),
            ..Change::default()
        };
        doc.edit_occurrence(&id, day("2026-12-21"), &renamed)
            .unwrap();
        doc.set_reminder(&id, "60").unwrap();

        let new = doc
            .set_repeat(&id, Some(day("2026-12-21")), "FREQ=MONTHLY")
            .unwrap();
        assert_ne!(new, id);
        assert_eq!(
            starts(&doc),
            [
                "2026-12-07T17:00",
                "2026-12-14T17:00",
                "2026-12-21T17:00",
                "2027-01-21T17:00",
                "2027-02-21T17:00",
            ]
        );
        assert_eq!(listed(&doc)[2].1, "concert");
        let item = doc.item_by_id(&new).unwrap();
        assert_eq!(item.remind.as_deref(), Some("60"));
        assert_eq!(item.end.unwrap().local(), "2026-12-21T18:00");

        // From its first date, the new series changes as a whole.
        assert_eq!(
            doc.set_repeat(&new, Some(day("2026-12-21")), "").unwrap(),
            new
        );
        assert_eq!(starts(&doc).len(), 3);
        assert_eq!(doc.item_by_id(&new).unwrap().title, "concert");
        assert!(doc.item_by_id(&new).unwrap().rrule.is_none());
    }

    #[test]
    fn two_devices_splitting_at_one_date_make_one_series() {
        let (mut a, id) = choir();
        let mut b = a.fork();
        a.set_repeat(&id, Some(day("2026-12-21")), "FREQ=MONTHLY")
            .unwrap();
        b.set_repeat(&id, Some(day("2026-12-21")), "FREQ=MONTHLY")
            .unwrap();
        a.merge(&mut b).unwrap();
        assert_eq!(starts(&a).len(), 5);
    }

    #[test]
    fn a_one_off_can_start_repeating_and_stays_done() {
        let mut doc = TaskDoc::new();
        let new = NewTask {
            title: "read",
            due: Some(at("2026-12-07")),
            ..NewTask::default()
        };
        let id = doc.add(new).unwrap().id;
        doc.set_done(&id, true).unwrap();
        doc.set_repeat(&id, None, "FREQ=DAILY").unwrap();
        assert!(doc.done_on(&id, day("2026-12-07")));
        assert!(!doc.done_on(&id, day("2026-12-08")));
    }

    #[test]
    fn both_ends_of_an_event_have_a_time_or_neither() {
        let (mut doc, id) = choir();
        let bad = Change {
            end: Some("2026-12-08"),
            ..Change::default()
        };
        assert!(doc.update_event(&id, &bad).is_err());
        assert!(doc.edit_occurrence(&id, day("2026-12-14"), &bad).is_err());
        let new = NewEvent {
            title: "trip",
            start: at("2026-12-20"),
            end: Some(at("2026-12-20T15:00")),
            rrule: None,
            color: None,
            description: None,
            preset: None,
        };
        assert!(doc.add_event(new).is_err());
        for bad in ["soon", "d1@25:00", "d999@10:00", "d@10:00"] {
            assert!(doc.set_reminder(&id, bad).is_err(), "{bad}");
        }
        doc.set_reminder(&id, "d2@18:00").unwrap();
        for good in ["+start", "off+start", "30+start", "d2@18:00+start"] {
            doc.set_reminder(&id, good).unwrap();
        }
        for bad in ["+start+start", "x+start", "start"] {
            assert!(doc.set_reminder(&id, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn notifying_at_the_start_is_off_until_switched_on() {
        let mut doc = TaskDoc::new();
        assert!(!doc.notify_on_start());
        doc.set_notify_on_start(true).unwrap();
        assert!(doc.notify_on_start());
    }

    #[test]
    fn tasks_have_reminders_too() {
        let mut doc = TaskDoc::new();
        let new = NewTask {
            title: "essay",
            due: Some(at("2026-12-20")),
            ..NewTask::default()
        };
        let id = doc.add(new).unwrap().id;
        doc.set_reminder(&id, "d1@18:00").unwrap();
        assert_eq!(
            doc.item_by_id(&id).unwrap().remind.as_deref(),
            Some("d1@18:00")
        );
    }
}
