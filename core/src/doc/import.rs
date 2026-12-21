//! Saving what [`crate::ics`] read from a calendar file.
//!
//! Each imported task or event keeps the file's `UID` for it, so that the same
//! file imported again adds nothing twice, and never overwrites what has been
//! changed here since.

use std::collections::BTreeSet;

use anyhow::Result;
use automerge::{ScalarValue, transaction::Transactable};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use super::{EVENT_PREFIX, Span, TASK_PREFIX, TaskDoc};
use crate::{Kind, ics::Entry, recur};

/// The field with the file's `UID`.
pub(super) const UID_FIELD: &str = "uid";

/// How to add what a file holds.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ImportOptions {
    /// `#rrggbb` for everything added; `None` or empty for the default.
    pub color: Option<String>,
    /// Id of a preset to follow instead.
    pub preset: Option<String>,
    /// Also what is over already.
    pub include_past: bool,
    /// Remind of entries without an alarm at the standard time. Otherwise they
    /// do not remind.
    pub standard_reminders: bool,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Imported {
    pub added: u32,
    /// Left alone because they are here already, or in "Recently deleted".
    pub known: u32,
    /// Left out because they are over.
    pub past: u32,
}

impl TaskDoc {
    /// The `UID`s of everything imported that still exists, deleted or not.
    pub fn imported_uids(&self) -> BTreeSet<String> {
        [TASK_PREFIX, EVENT_PREFIX]
            .iter()
            .flat_map(|prefix| {
                self.keys_with(prefix).into_iter().filter_map(|key| {
                    let obj = self.record(prefix, &key[prefix.len()..]).ok()?;
                    self.string(&obj, UID_FIELD)
                })
            })
            .collect()
    }

    /// Add the entries of a file, as one change.
    pub fn import(&mut self, entries: &[Entry], options: &ImportOptions) -> Result<Imported> {
        // Before anything is written: the one thing that can be refused.
        let color = self
            .new_color(None, options.color.as_deref(), options.preset.as_deref())?
            .flatten();
        let mut known = self.imported_uids();
        let mut result = Imported::default();
        for entry in entries {
            if known.contains(&entry.uid) {
                result.known += 1;
            } else if entry.past && !options.include_past {
                result.past += 1;
            } else {
                self.put_entry(entry, color.as_deref(), options.standard_reminders)?;
                known.insert(entry.uid.clone());
                result.added += 1;
            }
        }
        if result.added > 0 {
            self.commit()?;
        }
        Ok(result)
    }

    /// Write one entry, without committing.
    fn put_entry(
        &mut self,
        entry: &Entry,
        color: Option<&str>,
        standard_reminders: bool,
    ) -> Result<()> {
        let prefix = match entry.kind {
            Kind::Task => TASK_PREFIX,
            Kind::Event => EVENT_PREFIX,
        };
        let (id, obj, _) = self.create(prefix)?;
        self.doc.put(&obj, "title", entry.title.as_str())?;
        self.put_details(&obj, Some(color), Some(entry.description.as_deref()))?;
        self.doc.put(&obj, UID_FIELD, entry.uid.as_str())?;
        let remind = match &entry.remind {
            Some(remind) => Some(remind.as_str()),
            None => (!standard_reminders).then_some("off"),
        };
        if let Some(remind) = remind {
            self.doc.put(&obj, "remind", remind)?;
        }
        match (entry.kind, &entry.start) {
            (Kind::Task, due) => {
                self.doc
                    .put(&obj, "done", entry.done && entry.rrule.is_none())?;
                if let Some(due) = due {
                    self.doc.put(&obj, "due_at", serde_json::to_string(due)?)?;
                }
            }
            (Kind::Event, Some(start)) => {
                let span = Span {
                    start: start.clone(),
                    end: entry.end.clone(),
                };
                self.doc.put(&obj, "time", serde_json::to_string(&span)?)?;
            }
            (Kind::Event, None) => {
                // `ics::read` gives no such entry.
                anyhow::bail!("an event without a start");
            }
        }
        let (Some(rule), Some(start)) = (&entry.rrule, &entry.start) else {
            return Ok(());
        };
        self.doc.put(&obj, "rrule", rule.as_str())?;

        // Only dates the series really has; a file may name others.
        let occurs = |date: &str| -> Option<Date> {
            let date: Date = date.parse().ok()?;
            let found = recur::occurrences(start, rule, date, date).ok()?;
            (!found.is_empty()).then_some(date)
        };
        for date in entry.cancelled.iter().filter_map(|d| occurs(d)) {
            self.put_exception(&id, date, "cancelled", true.into())?;
        }
        for change in &entry.changed {
            let Some(date) = occurs(&change.date) else {
                continue;
            };
            if let Some(title) = &change.title {
                self.put_exception(&id, date, "title", ScalarValue::from(title.as_str()))?;
            }
            if let Some(text) = &change.description {
                self.put_exception(&id, date, "description", ScalarValue::from(text.as_str()))?;
            }
            if let Some(start) = &change.start {
                let span = Span {
                    start: start.clone(),
                    end: change.end.clone(),
                };
                let span = serde_json::to_string(&span)?;
                self.put_exception(&id, date, "time", span.into())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "BEGIN:VCALENDAR\r\n\
        BEGIN:VEVENT\r\nUID:old\r\nSUMMARY:Last year\r\nDTSTART:20260315T090000\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nUID:series\r\nSUMMARY:Chess\r\nDTSTART:20270301T150000\r\n\
        DTEND:20270301T160000\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nEXDATE:20270308T150000\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nUID:series\r\nRECURRENCE-ID:20270315T150000\r\nSUMMARY:Final\r\n\
        DTSTART:20270316T170000\r\nDTEND:20270316T180000\r\nEND:VEVENT\r\n\
        BEGIN:VTODO\r\nUID:todo\r\nSUMMARY:Essay\r\nDUE;VALUE=DATE:20270310\r\n\
        BEGIN:VALARM\r\nTRIGGER:-P1D\r\nEND:VALARM\r\nEND:VTODO\r\n\
        END:VCALENDAR\r\n";

    fn entries() -> Vec<Entry> {
        let now = "2027-03-01T08:00:00Z".parse().unwrap();
        crate::ics::read(FILE, "Europe/Berlin", now)
            .unwrap()
            .entries
    }

    #[test]
    fn a_file_is_added_once() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            color: Some("#ff0000".into()),
            ..Default::default()
        };
        let first = doc.import(&entries(), &options).unwrap();
        assert_eq!((first.added, first.known, first.past), (2, 0, 1));

        let [event] = &doc.events()[..] else {
            panic!("{:?}", doc.events())
        };
        assert_eq!(
            (event.title.as_str(), event.color.as_str()),
            ("Chess", "#ff0000")
        );
        assert_eq!(event.remind.as_deref(), Some("off"));
        assert_eq!(doc.tasks()[0].remind.as_deref(), Some("1440"));

        let agenda = doc.agenda("2027-03-01".parse().unwrap());
        let shown: Vec<_> = agenda
            .events
            .iter()
            .map(|i| (i.title.as_str(), i.when.as_ref().unwrap().display()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Chess", "2027-03-01 15:00 Europe/Berlin".to_string()),
                ("Final", "2027-03-16 17:00 Europe/Berlin".to_string()),
                ("Chess", "2027-03-22 15:00 Europe/Berlin".to_string()),
            ]
        );

        // Changed or deleted here, it stays as it is.
        let id = event.id.clone();
        doc.trash(&id).unwrap();
        let again = doc.import(&entries(), &options).unwrap();
        assert_eq!((again.added, again.known, again.past), (0, 2, 1));
        assert!(doc.events().is_empty());
    }

    #[test]
    fn past_entries_and_standard_reminders_on_request() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            include_past: true,
            standard_reminders: true,
            ..Default::default()
        };
        assert_eq!(doc.import(&entries(), &options).unwrap().added, 3);
        assert!(doc.events().iter().all(|e| e.remind.is_none()));
    }

    #[test]
    fn an_unknown_preset_adds_nothing() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            preset: Some("nope".into()),
            ..Default::default()
        };
        assert!(doc.import(&entries(), &options).is_err());
        assert!(doc.events().is_empty() && doc.tasks().is_empty());
    }
}
