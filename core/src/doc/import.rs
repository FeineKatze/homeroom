//! Saving what [`crate::ics`] read from a calendar file.
//!
//! Each imported task or event keeps the file's `UID` for it, so that the same
//! file imported again adds nothing twice, and never overwrites what has been
//! changed here since (but for the color, where grouping under one is asked).
//!
//! What came from one calendar also names its import group, so that it can be
//! removed together. A group that came from a link remembers it, to be refreshed:
//! that adds what is new in the calendar, and changes nothing that is here.
//!
//! Some sites make new `UID`s for every download, so within a group an entry of
//! the same kind, title and start counts as here already too.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use automerge::{ROOT, ScalarValue, transaction::Transactable};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    DEFAULT_COLOR, EVENT_PREFIX, EXCEPTION_PREFIX, Span, TASK_PREFIX, TaskDoc, note::NOTE_PREFIX,
};
use crate::{Kind, ics::Entry, now_ms, recur, time::When};

/// The field with the file's `UID`.
pub(super) const UID_FIELD: &str = "uid";
/// The field with the id of the import group.
pub(super) const IMPORT_FIELD: &str = "import";
pub(super) const IMPORT_PREFIX: &str = "import:";
/// What a group from a link keeps for refreshing it.
const LINK_FIELD: &str = "link";
const LINK_COLOR_FIELD: &str = "link_color";
const LINK_REMINDERS_FIELD: &str = "link_reminders";

/// An id that is the same on every device for the same `parts`.
fn derived_id(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    data_encoding::HEXLOWER.encode(&hash.finalize()[..8])
}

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
    /// Put everything from this calendar under one color preset, named after
    /// it, so that its color can be changed at once. Also what was imported
    /// from it before.
    #[serde(default)]
    pub group: bool,
    /// What the calendar was downloaded from, to refresh it later. Anything but
    /// a link (the calendar's text) is ignored.
    #[serde(default)]
    pub link: Option<String>,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Imported {
    pub added: u32,
    /// Not added because they are here already, or in "Recently deleted".
    pub known: u32,
    /// Left out because they are over.
    pub past: u32,
    /// Of the known ones, those moved to the group's color.
    pub recolored: u32,
    /// The ids of what was added, for undoing it.
    pub ids: Vec<String>,
}

/// What was imported from one calendar.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ImportGroup {
    pub id: String,
    pub name: String,
    /// Tasks and events still here, without the recently deleted.
    pub count: u32,
    /// It came from a link, so it can be refreshed.
    pub linked: bool,
}

/// What an import of a file would do to its group.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupPlan {
    /// The color preset the group has already.
    pub color: Option<String>,
    /// Imported before and not under that preset.
    pub ungrouped: u32,
}

/// A task or event that was imported.
struct Record {
    prefix: &'static str,
    id: String,
    obj: automerge::ObjId,
}

impl TaskDoc {
    fn imported_records(&self) -> Vec<Record> {
        let mut records = Vec::new();
        for prefix in [TASK_PREFIX, EVENT_PREFIX] {
            for key in self.keys_with(prefix) {
                let id = &key[prefix.len()..];
                let Ok(obj) = self.record(prefix, id) else {
                    continue;
                };
                if self.scalar(&obj, UID_FIELD).is_some() {
                    records.push(Record {
                        prefix,
                        id: id.to_string(),
                        obj,
                    });
                }
            }
        }
        records
    }

    /// The `UID`s of everything imported that still exists, deleted or not.
    pub fn imported_uids(&self) -> BTreeSet<String> {
        self.imported_records()
            .iter()
            .filter_map(|r| self.string(&r.obj, UID_FIELD))
            .collect()
    }

    /// Kind, title and start of what a group holds, deleted or not.
    fn group_contents(&self, group: &str) -> Vec<(&'static str, String, When)> {
        self.imported_records()
            .into_iter()
            .filter(|r| self.string(&r.obj, IMPORT_FIELD).as_deref() == Some(group))
            .filter_map(|r| {
                let title = self.string(&r.obj, "title")?;
                let start = if r.prefix == TASK_PREFIX {
                    serde_json::from_str(&self.string(&r.obj, "due_at")?).ok()?
                } else {
                    serde_json::from_str::<Span>(&self.string(&r.obj, "time")?)
                        .ok()?
                        .start
                };
                Some((r.prefix, title, start))
            })
            .collect()
    }

    /// The `UID`s of those `entries` that are here already.
    fn known_in(&self, group: Option<&str>, entries: &[Entry]) -> BTreeSet<String> {
        let uids = self.imported_uids();
        let held = group.map(|g| self.group_contents(g)).unwrap_or_default();
        entries
            .iter()
            .filter(|e| {
                uids.contains(&e.uid)
                    || held.iter().any(|(prefix, title, start)| {
                        let kind = match e.kind {
                            Kind::Task => TASK_PREFIX,
                            Kind::Event => EVENT_PREFIX,
                        };
                        *prefix == kind && *title == e.title && Some(start) == e.start.as_ref()
                    })
            })
            .map(|e| e.uid.clone())
            .collect()
    }

    /// The `UID`s of what a file called `name` holds that is here already.
    pub fn known_entries(&self, name: &str, entries: &[Entry]) -> BTreeSet<String> {
        let uids = entries.iter().map(|e| e.uid.as_str()).collect();
        self.known_in(self.group_of(name, &uids).as_deref(), entries)
    }

    /// The link a group was imported from.
    pub fn import_link(&self, group: &str) -> Result<String> {
        let obj = self.record(IMPORT_PREFIX, group)?;
        match self.string(&obj, LINK_FIELD) {
            Some(link) => Ok(link),
            None => anyhow::bail!("this calendar was not imported from a link"),
        }
    }

    /// Add what the calendar of a group has gained. What is here stays as it is.
    pub fn refresh_import(&mut self, group: &str, entries: &[Entry]) -> Result<Imported> {
        let obj = self.record(IMPORT_PREFIX, group)?;
        let preset = self
            .string(&obj, "preset")
            .filter(|id| self.presets().iter().any(|p| p.id == *id));
        let color = match &preset {
            Some(id) => self.new_color(None, None, Some(id))?.flatten(),
            None => self.string(&obj, LINK_COLOR_FIELD),
        };
        let reminders = self
            .scalar(&obj, LINK_REMINDERS_FIELD)
            .and_then(|v| v.as_bool())
            == Some(true);

        let name = self.string(&obj, "name").unwrap_or_default();
        let mut known = self.known_in(Some(group), entries);
        let mut result = Imported::default();
        for entry in entries {
            if known.contains(&entry.uid) {
                result.known += 1;
            } else if entry.past {
                result.past += 1;
            } else {
                known.insert(entry.uid.clone());
                let id = self.put_entry(&name, entry, color.as_deref(), reminders)?;
                let obj = match entry.kind {
                    Kind::Task => self.record(TASK_PREFIX, &id)?,
                    Kind::Event => self.record(EVENT_PREFIX, &id)?,
                };
                self.doc.put(&obj, IMPORT_FIELD, group)?;
                result.ids.push(id);
                result.added += 1;
            }
        }
        if result.added > 0 {
            self.commit()?;
        }
        Ok(result)
    }

    /// The group a calendar of this name and these `UID`s belongs to: that of
    /// what it shares with an earlier import, or else of its name.
    fn group_of(&self, name: &str, uids: &BTreeSet<&str>) -> Option<String> {
        let shared = self.imported_records().into_iter().find_map(|r| {
            let uid = self.string(&r.obj, UID_FIELD)?;
            let group = self.string(&r.obj, IMPORT_FIELD)?;
            uids.contains(uid.as_str()).then_some(group)
        });
        shared
            .filter(|id| self.record(IMPORT_PREFIX, id).is_ok())
            .or_else(|| {
                self.keys_with(IMPORT_PREFIX).iter().find_map(|key| {
                    let id = key.strip_prefix(IMPORT_PREFIX)?;
                    let obj = self.record(IMPORT_PREFIX, id).ok()?;
                    (self.string(&obj, "name").as_deref() == Some(name)).then(|| id.to_string())
                })
            })
    }

    /// The preset of a group: the one made for it, or else one that has the
    /// calendar's name. Never another one, which belongs to something else.
    fn group_preset(&self, group: Option<&str>, name: &str) -> Option<String> {
        let presets = self.presets();
        let made = group.and_then(|id| {
            let obj = self.record(IMPORT_PREFIX, id).ok()?;
            let made = self.scalar(&obj, "made_preset").and_then(|v| v.as_bool()) == Some(true);
            made.then(|| self.string(&obj, "preset"))?
        });
        made.filter(|id| presets.iter().any(|p| p.id == *id))
            .or_else(|| {
                let named = |p: &&crate::ColorPreset| {
                    p.name
                        .as_ref()
                        .is_some_and(|n| n.to_lowercase() == name.to_lowercase())
                };
                presets.iter().find(named).map(|p| p.id.clone())
            })
    }

    /// Imported before, not deleted, and not following `preset`.
    fn outside(&self, record: &Record, preset: Option<&str>) -> bool {
        if self.is_trashed(&record.obj) {
            return false;
        }
        let stored = self.string(&record.obj, "color").unwrap_or_default();
        preset.is_none_or(|id| !stored.ends_with(&format!("@{id}")))
    }

    pub fn group_plan(&self, name: &str, entries: &[Entry]) -> GroupPlan {
        let uids: BTreeSet<&str> = entries.iter().map(|e| e.uid.as_str()).collect();
        let group = self.group_of(name, &uids);
        let preset = self.group_preset(group.as_deref(), name);
        let ungrouped = self
            .imported_records()
            .iter()
            .filter(|r| {
                let uid = self.string(&r.obj, UID_FIELD).unwrap_or_default();
                uids.contains(uid.as_str()) && self.outside(r, preset.as_deref())
            })
            .count();
        let color = preset.and_then(|id| {
            let found = self.presets().into_iter().find(|p| p.id == id)?;
            Some(found.color)
        });
        GroupPlan {
            color,
            ungrouped: ungrouped as u32,
        }
    }

    /// Add the entries of a file called `name`.
    pub fn import(
        &mut self,
        name: &str,
        entries: &[Entry],
        options: &ImportOptions,
    ) -> Result<Imported> {
        // Before anything is written: the one thing that can be refused.
        let painted = self
            .new_color(None, options.color.as_deref(), options.preset.as_deref())?
            .flatten();

        let records = self.imported_records();
        let mut known = self.known_entries(name, entries);
        let link = options
            .link
            .as_deref()
            .and_then(|l| crate::ics::link(l).ok().flatten());
        let mut result = Imported::default();
        let mut new = Vec::new();
        for entry in entries {
            if known.contains(&entry.uid) {
                result.known += 1;
            } else if entry.past && !options.include_past {
                result.past += 1;
            } else {
                known.insert(entry.uid.clone());
                new.push(entry);
            }
        }

        let uids: BTreeSet<&str> = entries.iter().map(|e| e.uid.as_str()).collect();
        let group = self.group_of(name, &uids);
        let current = self.group_preset(group.as_deref(), name);
        let before: Vec<&Record> = records
            .iter()
            .filter(|r| {
                let uid = self.string(&r.obj, UID_FIELD).unwrap_or_default();
                uids.contains(uid.as_str())
            })
            .collect();
        let move_over: Vec<&Record> = before
            .iter()
            .copied()
            .filter(|r| options.group && self.outside(r, current.as_deref()))
            .collect();
        if new.is_empty() && move_over.is_empty() {
            // Nothing to add, but the link may be new.
            if let (Some(group), Some(link)) = (&group, &link) {
                let obj = self.record(IMPORT_PREFIX, group)?;
                if self.string(&obj, LINK_FIELD).as_ref() != Some(link) {
                    self.put_link(&obj, link, painted.as_deref(), options.standard_reminders)?;
                    self.commit()?;
                }
            }
            return Ok(result);
        }

        // The color of the group, or the one chosen.
        let mut made_preset = false;
        let (preset, color) = if options.group {
            // A preset picked for a group only lends it its color.
            let picked = match options.preset.as_deref().filter(|p| !p.is_empty()) {
                Some(id) => self
                    .presets()
                    .into_iter()
                    .find(|p| p.id == id)
                    .map(|p| p.color),
                None => options.color.clone().filter(|c| !c.is_empty()),
            };
            let id = match current {
                Some(id) => {
                    if let Some(color) = &picked {
                        self.update_preset(&id, None, Some(color))?;
                    }
                    id
                }
                None => {
                    made_preset = true;
                    let color = picked.as_deref().unwrap_or(DEFAULT_COLOR);
                    self.add_preset_as(Some(&derived_id(&["preset", name])), Some(name), color)?
                        .id
                }
            };
            let color = self.new_color(None, None, Some(&id))?.flatten();
            (Some(id), color)
        } else {
            (None, painted)
        };

        let group = match group {
            Some(id) => id,
            None => {
                let wanted = derived_id(&["group", name]);
                let (id, obj, _) = self.create_as(IMPORT_PREFIX, Some(&wanted))?;
                self.doc.put(&obj, "name", name)?;
                id
            }
        };
        if let Some(link) = &link {
            let obj = self.record(IMPORT_PREFIX, &group)?;
            self.put_link(&obj, link, color.as_deref(), options.standard_reminders)?;
        }
        if let Some(preset) = preset {
            let obj = self.record(IMPORT_PREFIX, &group)?;
            if self.string(&obj, "preset").as_ref() != Some(&preset) {
                self.doc.put(&obj, "preset", preset.as_str())?;
                self.doc.put(&obj, "made_preset", made_preset)?;
            }
        }

        for record in &before {
            if self.scalar(&record.obj, IMPORT_FIELD).is_none() {
                self.doc.put(&record.obj, IMPORT_FIELD, group.as_str())?;
            }
        }
        if let Some(color) = &color {
            for record in &move_over {
                self.doc.put(&record.obj, "color", color.as_str())?;
                self.doc.put(&record.obj, "updated_at", now_ms() as i64)?;
                result.recolored += 1;
            }
        }
        for entry in new {
            let id = self.put_entry(name, entry, color.as_deref(), options.standard_reminders)?;
            let obj = match entry.kind {
                Kind::Task => self.record(TASK_PREFIX, &id)?,
                Kind::Event => self.record(EVENT_PREFIX, &id)?,
            };
            self.doc.put(&obj, IMPORT_FIELD, group.as_str())?;
            result.ids.push(id);
            result.added += 1;
        }
        self.commit()?;
        Ok(result)
    }

    fn put_link(
        &mut self,
        group: &automerge::ObjId,
        link: &str,
        color: Option<&str>,
        standard_reminders: bool,
    ) -> Result<()> {
        self.doc.put(group, LINK_FIELD, link)?;
        if let Some(color) = color {
            self.doc.put(group, LINK_COLOR_FIELD, color)?;
        }
        self.doc
            .put(group, LINK_REMINDERS_FIELD, standard_reminders)?;
        Ok(())
    }

    /// The calendars something here was imported from, by name.
    pub fn imports(&self) -> Vec<ImportGroup> {
        let records = self.imported_records();
        let mut counts: BTreeMap<String, (u32, bool)> = BTreeMap::new();
        for record in &records {
            if let Some(group) = self.string(&record.obj, IMPORT_FIELD) {
                let entry = counts.entry(group).or_default();
                entry.0 += u32::from(!self.is_trashed(&record.obj));
            }
        }
        let mut groups: Vec<ImportGroup> = counts
            .into_iter()
            .filter_map(|(id, (count, _))| {
                let obj = self.record(IMPORT_PREFIX, &id).ok()?;
                let name = self.string(&obj, "name").unwrap_or_default();
                let linked = self.string(&obj, LINK_FIELD).is_some();
                Some(ImportGroup {
                    id,
                    name,
                    count,
                    linked,
                })
            })
            .collect();
        groups.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        groups
    }

    /// Remove everything from one calendar, for good.
    pub fn delete_import(&mut self, group: &str) -> Result<()> {
        self.record(IMPORT_PREFIX, group)?;
        let ids: Vec<String> = self
            .imported_records()
            .into_iter()
            .filter(|r| self.string(&r.obj, IMPORT_FIELD).as_deref() == Some(group))
            .map(|r| r.id)
            .collect();
        self.remove_imported(&ids)
    }

    /// Remove imported tasks and events for good, not to "Recently deleted":
    /// their file can then be imported again. Ids of anything else are left
    /// alone. A group with nothing left goes too, with the preset it made.
    pub fn remove_imported(&mut self, ids: &[String]) -> Result<()> {
        let mut groups = BTreeSet::new();
        for record in self.imported_records() {
            if !ids.contains(&record.id) {
                continue;
            }
            groups.extend(self.string(&record.obj, IMPORT_FIELD));
            self.remove(record.prefix, &record.id)?;
        }
        for group in groups {
            let left = self
                .imported_records()
                .iter()
                .any(|r| self.string(&r.obj, IMPORT_FIELD).as_ref() == Some(&group));
            let Ok(obj) = self.record(IMPORT_PREFIX, &group) else {
                continue;
            };
            if left {
                continue;
            }
            let made = self.scalar(&obj, "made_preset").and_then(|v| v.as_bool()) == Some(true);
            if let Some(preset) = self.string(&obj, "preset")
                && made
                && self.record(super::preset::PRESET_PREFIX, &preset).is_ok()
                && !self.follows_anything(&preset)
            {
                self.delete_preset(&preset)?;
            }
            self.doc.delete(ROOT, format!("{IMPORT_PREFIX}{group}"))?;
        }
        self.commit()
    }

    /// Whether any task, event, note or single date follows a preset.
    fn follows_anything(&self, preset: &str) -> bool {
        let link = format!("@{preset}");
        let records = [TASK_PREFIX, EVENT_PREFIX, NOTE_PREFIX]
            .iter()
            .any(|prefix| {
                self.keys_with(prefix).iter().any(|key| {
                    self.record(prefix, &key[prefix.len()..])
                        .ok()
                        .and_then(|obj| self.string(&obj, "color"))
                        .is_some_and(|c| c.ends_with(&link))
                })
            });
        records
            || self.keys_with(EXCEPTION_PREFIX).iter().any(|key| {
                key.ends_with(":color")
                    && self
                        .scalar(&ROOT, key)
                        .as_ref()
                        .and_then(ScalarValue::as_str)
                        .is_some_and(|c| c.ends_with(&link))
            })
    }

    /// Write one entry of the calendar `calendar`, without committing.
    fn put_entry(
        &mut self,
        calendar: &str,
        entry: &Entry,
        color: Option<&str>,
        standard_reminders: bool,
    ) -> Result<String> {
        let prefix = match entry.kind {
            Kind::Task => TASK_PREFIX,
            Kind::Event => EVENT_PREFIX,
        };
        // Made from what the entry is, so that two devices which import a
        // calendar before they sync write the same records, not two of each.
        // Not from the `UID`: some sites make new ones for every download.
        let start = serde_json::to_string(&entry.start)?;
        let wanted = derived_id(&[calendar, prefix, &entry.title, &start]);
        let (id, obj, _) = self.create_as(prefix, Some(&wanted))?;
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
            return Ok(id);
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
        Ok(id)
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
        let first = doc.import("School", &entries(), &options).unwrap();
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
        let again = doc.import("School", &entries(), &options).unwrap();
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
        assert_eq!(doc.import("School", &entries(), &options).unwrap().added, 3);
        assert!(doc.events().iter().all(|e| e.remind.is_none()));
    }

    #[test]
    fn a_calendar_is_grouped_under_one_preset() {
        let mut doc = TaskDoc::new();
        // Imported without grouping first.
        let plain = ImportOptions::default();
        doc.import("School", &entries(), &plain).unwrap();
        assert!(doc.presets().is_empty());
        assert_eq!(doc.group_plan("School", &entries()).ungrouped, 2);

        let grouped = ImportOptions {
            color: Some("#00ff00".into()),
            group: true,
            ..Default::default()
        };
        let done = doc.import("School", &entries(), &grouped).unwrap();
        assert_eq!((done.added, done.recolored), (0, 2));
        let [preset] = &doc.presets()[..] else {
            panic!("{:?}", doc.presets())
        };
        assert_eq!(preset.name.as_deref(), Some("School"));
        let id = preset.id.clone();
        doc.update_preset(&id, None, Some("#0000ff")).unwrap();
        assert_eq!(doc.events()[0].color, "#0000ff");
        assert_eq!(doc.tasks()[0].color, "#0000ff");
        assert_eq!(doc.group_plan("School", &entries()).ungrouped, 0);
        assert_eq!(doc.imports()[0].count, 2);
    }

    #[test]
    fn a_picked_preset_only_lends_the_group_its_color() {
        let mut doc = TaskDoc::new();
        let subject = doc.add_preset(Some("Maths"), "#123456").unwrap();
        let options = ImportOptions {
            preset: Some(subject.id.clone()),
            group: true,
            ..Default::default()
        };
        doc.import("School", &entries(), &options).unwrap();
        let event = &doc.events()[0];
        assert_eq!(event.color, "#123456");
        assert_ne!(event.preset.as_ref(), Some(&subject.id));
        assert_eq!(doc.presets().len(), 2);

        // Without the group it is followed, and grouping later leaves it alone.
        let mut doc = TaskDoc::new();
        let subject = doc.add_preset(Some("Maths"), "#123456").unwrap();
        let mut options = ImportOptions {
            preset: Some(subject.id.clone()),
            ..Default::default()
        };
        doc.import("School", &entries(), &options).unwrap();
        assert_eq!(doc.events()[0].preset.as_ref(), Some(&subject.id));
        (options.preset, options.group) = (None, true);
        options.color = Some("#00ff00".into());
        assert_eq!(
            doc.import("School", &entries(), &options)
                .unwrap()
                .recolored,
            2
        );
        assert_eq!(doc.presets()[0].color, "#123456");
        assert_eq!(doc.events()[0].color, "#00ff00");
    }

    #[test]
    fn an_import_can_be_removed_and_made_again() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            group: true,
            ..Default::default()
        };
        let mine = doc
            .add(crate::NewTask {
                title: "Mine",
                ..Default::default()
            })
            .unwrap();
        doc.import("School", &entries(), &options).unwrap();
        let [group] = &doc.imports()[..] else {
            panic!("{:?}", doc.imports())
        };
        doc.delete_import(&group.id.clone()).unwrap();
        assert!(doc.events().is_empty() && doc.imports().is_empty() && doc.presets().is_empty());
        assert_eq!(doc.tasks().len(), 1);

        let again = doc.import("School", &entries(), &options).unwrap();
        assert_eq!(again.added, 2);
        // Undone: only what that run added, and nothing that was not imported.
        let mut ids = again.ids.clone();
        ids.push(mine.id);
        doc.remove_imported(&ids).unwrap();
        assert!(doc.events().is_empty());
        assert_eq!(doc.tasks().len(), 1);
    }

    #[test]
    fn an_unknown_preset_adds_nothing() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            preset: Some("nope".into()),
            ..Default::default()
        };
        assert!(doc.import("School", &entries(), &options).is_err());
        assert!(doc.events().is_empty() && doc.tasks().is_empty());
    }

    /// The same calendar as a site sends it that makes new `UID`s every time,
    /// with one date more.
    fn downloaded_again() -> Vec<Entry> {
        let mut again = entries();
        for entry in &mut again {
            entry.uid.push_str("-again");
        }
        let mut more = again[0].clone();
        more.uid = "more".into();
        more.title = "Sports day".into();
        more.past = false;
        again.push(more);
        again
    }

    #[test]
    fn a_link_is_refreshed_with_what_is_new_only() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            color: Some("#ff0000".into()),
            link: Some("webcal://example.org/school.ics".into()),
            ..Default::default()
        };
        doc.import("School", &entries(), &options).unwrap();
        let [group] = &doc.imports()[..] else {
            panic!("{:?}", doc.imports())
        };
        assert!(group.linked);
        let id = group.id.clone();
        assert_eq!(
            doc.import_link(&id).unwrap(),
            "https://example.org/school.ics"
        );

        let done = doc.refresh_import(&id, &downloaded_again()).unwrap();
        assert_eq!((done.added, done.known, done.past), (1, 2, 1));
        assert!(doc.events().iter().all(|e| e.color == "#ff0000"));
        let again = doc.refresh_import(&id, &downloaded_again()).unwrap();
        assert_eq!(again.added, 0);
        // Importing it by hand knows them too.
        let done = doc.import("School", &downloaded_again(), &options).unwrap();
        assert_eq!(done.added, 0);
    }

    #[test]
    fn a_pasted_calendar_cannot_be_refreshed() {
        let mut doc = TaskDoc::new();
        let options = ImportOptions {
            link: Some(FILE.into()),
            ..Default::default()
        };
        doc.import("School", &entries(), &options).unwrap();
        let group = &doc.imports()[0];
        assert!(!group.linked);
        assert!(doc.import_link(&group.id.clone()).is_err());
    }
}
