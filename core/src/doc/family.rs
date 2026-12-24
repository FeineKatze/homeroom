//! The parts of a split series. "From this date on" leaves `<id>` with the
//! earlier dates and starts `<id>.<date>` with the later ones. Devices split
//! and write without knowing of each other, so what belongs to which part is
//! worked out when reading.

use std::collections::BTreeMap;

use anyhow::Result;
use automerge::{ObjId, ObjType, ROOT, ReadDoc, Value, transaction::Transactable};
use jiff::{ToSpan, civil::Date};

use super::repeat::{YEARS_AHEAD, ending_on};
use super::{EVENT_PREFIX, TASK_PREFIX, TaskDoc};
use crate::{recur, time::When};

/// On a part: what it held when it was split off.
const SPLIT_FIELD: &str = "split";
/// What may be edited on a part afterwards.
const FIELDS: [&str; 9] = [
    "title",
    "color",
    "description",
    "remind",
    "rrule",
    "time",
    "due_at",
    "done",
    "deleted_at",
];

/// The id of the whole series.
fn base_of(id: &str) -> &str {
    id.split_once('.').map_or(id, |(base, _)| base)
}

/// The date a part was split off at; `None`, which sorts first, for the series
/// as it was before any split. Two parts of one date (the second made while the
/// first was deleted, which was then restored) are separate series.
fn place(id: &str) -> Option<Date> {
    let (_, last) = id.rsplit_once('.')?;
    last.split('-').next()?.parse().ok()
}

impl TaskDoc {
    /// The ids of the parts split off the series of `id` that are not deleted.
    fn split_off(&self, prefix: &str, id: &str) -> Vec<String> {
        let family = format!("{prefix}{}.", base_of(id));
        self.keys_with(&family)
            .into_iter()
            .filter_map(|key| {
                let id = &key[prefix.len()..];
                let obj = self.record(prefix, id).ok()?;
                (!self.is_trashed(&obj)).then(|| id.to_string())
            })
            .collect()
    }

    /// The date the next later part begins at: this one ends before it.
    fn next_part(&self, prefix: &str, id: &str) -> Option<Date> {
        self.split_off(prefix, id)
            .iter()
            .filter_map(|other| place(other))
            .filter(|date| Some(*date) > place(id))
            .min()
    }

    /// The rule a part repeats by: as stored, but never into the next part.
    pub(super) fn rule_of(
        &self,
        prefix: &str,
        id: &str,
        obj: &ObjId,
        start: Option<&When>,
    ) -> Option<String> {
        let rule = self.string(obj, "rrule")?;
        let (Some(next), Some(start)) = (self.next_part(prefix, id), start) else {
            return Some(rule);
        };
        let end = next.saturating_add(YEARS_AHEAD.years());
        match recur::occurrences(start, &rule, next, end) {
            Ok(later) if later.is_empty() => Some(rule),
            _ => Some(ending_on(&rule, next.saturating_sub(1.days()))),
        }
    }

    /// Before a part is deleted: write into the earlier ones where they end, so
    /// that its dates do not come back as theirs.
    pub(super) fn close_earlier(&mut self, prefix: &str, id: &str) -> Result<()> {
        let Some(date) = place(id) else {
            return Ok(());
        };
        let base = base_of(id).to_string();
        let mut earlier = self.split_off(prefix, id);
        earlier.push(base);
        for other in earlier {
            if place(&other) >= Some(date) {
                continue;
            }
            let Ok(obj) = self.record(prefix, &other) else {
                continue;
            };
            let (Some(rule), Ok((start, _))) = (self.string(&obj, "rrule"), self.series(&other))
            else {
                continue;
            };
            let end = date.saturating_add(YEARS_AHEAD.years());
            if recur::occurrences(&start, &rule, date, end).is_ok_and(|d| !d.is_empty()) {
                let capped = ending_on(&rule, date.saturating_sub(1.days()));
                self.doc.put(&obj, "rrule", capped)?;
            }
        }
        Ok(())
    }

    /// The earlier parts whose records may speak of `date` of the part `id`,
    /// the one to be believed last. Such a record was written by a device that
    /// did not know of the split.
    pub(super) fn earlier_parts(&self, id: &str, date: Date) -> Vec<String> {
        let Some(since) = place(id) else {
            return Vec::new();
        };
        if date < since {
            return Vec::new();
        }
        let mut found = vec![base_of(id).to_string()];
        for prefix in [TASK_PREFIX, EVENT_PREFIX] {
            found.extend(self.split_off(prefix, id));
        }
        found.retain(|other| place(other) < Some(since));
        found.sort_by_key(|other| (place(other), other.clone()));
        found
    }

    /// An id for the part starting at `date`, never one that is in use.
    pub(super) fn part_id(&self, prefix: &str, id: &str, date: Date) -> Result<String> {
        let wanted = format!("{}.{}", base_of(id), date.to_string().replace('-', ""));
        let mut candidate = wanted.clone();
        let mut number = 1;
        while self
            .doc
            .get(ROOT, format!("{prefix}{candidate}"))?
            .is_some()
        {
            number += 1;
            candidate = format!("{wanted}-{number}");
        }
        Ok(candidate)
    }

    fn snapshot(&self, obj: &ObjId) -> BTreeMap<String, String> {
        FIELDS
            .iter()
            .filter_map(|key| Some((key.to_string(), format!("{:?}", self.scalar(obj, key)?))))
            .collect()
    }

    /// Note what a new part holds, to tell later what was edited on it.
    pub(super) fn remember_split(&mut self, obj: &ObjId) -> Result<()> {
        let json = serde_json::to_string(&self.snapshot(obj))?;
        self.doc.put(obj, SPLIT_FIELD, json)?;
        Ok(())
    }

    fn original(&self, obj: &ObjId) -> Option<BTreeMap<String, String>> {
        serde_json::from_str(&self.string(obj, SPLIT_FIELD)?).ok()
    }

    /// Two devices that split a series at the same date each made the new
    /// part, and only one of the two records is shown. Carry what was edited on
    /// a hidden one over to it, where that one was not edited itself.
    pub(super) fn mend_parts(&mut self) -> Result<()> {
        if self.check_writable().is_err() {
            return Ok(());
        }
        let mut wrote = false;
        for prefix in [TASK_PREFIX, EVENT_PREFIX] {
            for key in self.keys_with(prefix) {
                if !key.contains('.') {
                    continue;
                }
                let all: Vec<ObjId> = self
                    .doc
                    .get_all(ROOT, key.as_str())?
                    .into_iter()
                    .filter(|(value, _)| matches!(value, Value::Object(ObjType::Map)))
                    .map(|(_, obj)| obj)
                    .collect();
                if all.len() < 2 {
                    continue;
                }
                let shown = self.record(prefix, &key[prefix.len()..])?;
                for hidden in all.into_iter().filter(|obj| *obj != shown) {
                    wrote |= self.carry_over(&hidden, &shown)?;
                }
            }
        }
        if wrote {
            self.commit()?;
        }
        Ok(())
    }

    fn carry_over(&mut self, hidden: &ObjId, shown: &ObjId) -> Result<bool> {
        let (Some(from), Some(to)) = (self.original(hidden), self.original(shown)) else {
            return Ok(false);
        };
        let now = self.snapshot(hidden);
        let kept = self.snapshot(shown);
        let mut edited = false;
        for key in FIELDS {
            if now.get(key) == from.get(key) {
                continue;
            }
            edited = true;
            if kept.get(key) != to.get(key) {
                continue;
            }
            match self.scalar(hidden, key) {
                Some(value) => self.doc.put(shown, key, value)?,
                None if self.scalar(shown, key).is_some() => self.doc.delete(shown, key)?,
                None => {}
            }
        }
        // Dealt with: the same edit is not carried over a second time.
        if edited {
            self.remember_split(hidden)?;
        }
        Ok(edited)
    }
}
