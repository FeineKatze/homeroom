//! Color presets, and how a task, an event or one date of a series gets its
//! color.
//!
//! The color is one stored string, so that concurrent edits cannot pair one
//! device's color with another's preset: `#rrggbb` for a color of its own, or
//! `#rrggbb@<preset id>` to follow a preset. The color in front of the `@` is
//! what remains should the preset be gone.

use anyhow::Result;
use automerge::{ROOT, ScalarValue, transaction::Transactable};
use serde::Serialize;

use super::{
    DEFAULT_COLOR, EVENT_PREFIX, EXCEPTION_PREFIX, TASK_PREFIX, TaskDoc, note::NOTE_PREFIX,
};
use crate::error::{ErrorCode, fail};

pub(super) const PRESET_PREFIX: &str = "preset:";

/// A color to pick again, for example one per school subject.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ColorPreset {
    pub id: String,
    pub name: Option<String>,
    /// `#rrggbb`.
    pub color: String,
    pub created_at: u64,
}

/// A color as typed, in its stored form.
fn hex_color(color: &str) -> Result<String> {
    let color = color.trim();
    let hex = color.strip_prefix('#').unwrap_or_default();
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(fail(ErrorCode::InvalidColor, "a color is written #rrggbb"));
    }
    Ok(color.to_ascii_lowercase())
}

impl TaskDoc {
    /// Oldest first.
    pub fn presets(&self) -> Vec<ColorPreset> {
        let mut presets: Vec<ColorPreset> = self
            .keys_with(PRESET_PREFIX)
            .iter()
            .filter_map(|key| self.preset(key.strip_prefix(PRESET_PREFIX)?))
            .collect();
        presets.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        presets
    }

    fn preset(&self, id: &str) -> Option<ColorPreset> {
        let obj = self.record(PRESET_PREFIX, id).ok()?;
        Some(ColorPreset {
            id: id.into(),
            name: self.string(&obj, "name"),
            color: hex_color(&self.string(&obj, "color")?).ok()?,
            created_at: self.timestamp(&obj, "created_at"),
        })
    }

    pub fn add_preset(&mut self, name: Option<&str>, color: &str) -> Result<ColorPreset> {
        self.add_preset_as(None, name, color)
    }

    pub(super) fn add_preset_as(
        &mut self,
        wanted: Option<&str>,
        name: Option<&str>,
        color: &str,
    ) -> Result<ColorPreset> {
        let color = hex_color(color)?;
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        let (id, obj, created_at) = self.create_as(PRESET_PREFIX, wanted)?;
        self.doc.put(&obj, "color", color.as_str())?;
        if let Some(name) = name {
            self.doc.put(&obj, "name", name)?;
        }
        self.commit()?;
        Ok(ColorPreset {
            id,
            name: name.map(Into::into),
            color,
            created_at,
        })
    }

    /// `None` leaves a field alone; an empty name removes it. Everything that
    /// follows the preset changes color with it.
    pub fn update_preset(
        &mut self,
        id: &str,
        name: Option<&str>,
        color: Option<&str>,
    ) -> Result<()> {
        let obj = self.record(PRESET_PREFIX, id)?;
        let color = color.map(hex_color).transpose()?;
        if let Some(color) = color.filter(|c| self.string(&obj, "color").as_ref() != Some(c)) {
            self.doc.put(&obj, "color", color)?;
        }
        if let Some(name) = name.map(str::trim)
            && self.string(&obj, "name").unwrap_or_default() != name
        {
            match name {
                "" => self.doc.delete(&obj, "name")?,
                name => self.doc.put(&obj, "name", name)?,
            }
        }
        self.touch(&obj)
    }

    /// What followed the preset keeps its color, as a color of its own.
    pub fn delete_preset(&mut self, id: &str) -> Result<()> {
        self.record(PRESET_PREFIX, id)?;
        let link = format!("@{id}");
        let color = self.preset(id).map(|p| p.color);
        let color = color.unwrap_or_else(|| DEFAULT_COLOR.into());
        for prefix in [TASK_PREFIX, EVENT_PREFIX, NOTE_PREFIX] {
            for key in self.keys_with(prefix) {
                let Some(id) = key.strip_prefix(prefix) else {
                    continue;
                };
                let Ok(obj) = self.record(prefix, id) else {
                    continue;
                };
                if self
                    .string(&obj, "color")
                    .is_some_and(|c| c.ends_with(&link))
                {
                    self.doc.put(&obj, "color", color.as_str())?;
                }
            }
        }
        for key in self.keys_with(EXCEPTION_PREFIX) {
            let stored = self.scalar(&ROOT, &key);
            if key.ends_with(":color")
                && stored
                    .as_ref()
                    .and_then(ScalarValue::as_str)
                    .is_some_and(|c| c.ends_with(&link))
            {
                self.doc.put(ROOT, key, color.as_str())?;
            }
        }
        self.doc.delete(ROOT, format!("{PRESET_PREFIX}{id}"))?;
        self.commit()
    }

    /// The color to show for a stored value, and the preset it follows.
    pub(crate) fn resolve_color(&self, stored: Option<&str>) -> (String, Option<String>) {
        let (own, preset) = match stored.map(|s| s.split_once('@').unwrap_or((s, ""))) {
            Some((own, preset)) => (hex_color(own).ok(), self.preset(preset)),
            None => (None, None),
        };
        match preset {
            Some(preset) => (preset.color, Some(preset.id)),
            // Anything unreadable shows as the default.
            None => (own.unwrap_or_else(|| DEFAULT_COLOR.into()), None),
        }
    }

    /// What to store for a color and a preset as given. The outer `None` leaves
    /// things as they are, the inner one removes what is stored.
    ///
    /// A preset id follows that preset. A color, or `""` for none, stops
    /// following. An empty preset id alone keeps the color now shown.
    pub(crate) fn new_color(
        &self,
        stored: Option<&str>,
        color: Option<&str>,
        preset: Option<&str>,
    ) -> Result<Option<Option<String>>> {
        let color = color.map(str::trim);
        if let Some(id) = preset.filter(|p| !p.is_empty()) {
            if color.is_some_and(|c| !c.is_empty()) {
                return Err(fail(
                    ErrorCode::InvalidInput,
                    "give a color or a preset, not both",
                ));
            }
            let found = self
                .preset(id)
                .ok_or_else(|| fail(ErrorCode::NotFound, format!("no preset with id {id}")))?;
            return Ok(Some(Some(format!("{}@{id}", found.color))));
        }
        Ok(match color {
            Some("") => Some(None),
            Some(color) => Some(Some(hex_color(color)?)),
            None => match (preset, self.resolve_color(stored)) {
                (Some(_), (shown, Some(_))) => Some(Some(shown)),
                _ => None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        code_of,
        doc::{NewEvent, NewTask},
        edit::Change,
        time::When,
    };

    fn sync(a: &mut TaskDoc, b: &mut TaskDoc) {
        a.merge(b).unwrap();
        b.merge(a).unwrap();
    }

    fn follow(preset: &str) -> Change<'_> {
        Change {
            preset: Some(preset),
            ..Change::default()
        }
    }

    #[test]
    fn items_follow_their_preset_until_it_is_deleted() {
        let mut a = TaskDoc::new();
        let maths = a.add_preset(Some(" Maths "), "#0000FF").unwrap();
        assert_eq!(maths.name.as_deref(), Some("Maths"));
        let task = a
            .add(NewTask {
                title: "sheet",
                preset: Some(&maths.id),
                ..NewTask::default()
            })
            .unwrap();
        assert_eq!(task.color, "#0000ff");
        let mut b = a.fork();

        // Recolored on one device, picked for another task on the other.
        a.update_preset(&maths.id, Some(""), Some("#00ff00"))
            .unwrap();
        let other = b
            .add(NewTask {
                title: "test",
                preset: Some(&maths.id),
                ..NewTask::default()
            })
            .unwrap();
        sync(&mut a, &mut b);
        for id in [&task.id, &other.id] {
            let item = a.item_by_id(id).unwrap();
            assert_eq!(item.color, "#00ff00");
            assert_eq!(item.preset.as_ref(), Some(&maths.id));
        }
        assert_eq!(b.presets()[0].name, None);

        a.delete_preset(&maths.id).unwrap();
        let item = a.item_by_id(&task.id).unwrap();
        assert_eq!((item.color.as_str(), item.preset), ("#00ff00", None));
        assert!(a.presets().is_empty());
    }

    #[test]
    fn one_date_can_have_its_own_color_and_description() {
        let mut doc = TaskDoc::new();
        let red = doc.add_preset(None, "#ff0000").unwrap();
        let at = |t| When::parse(t, Some("Europe/Berlin")).unwrap();
        let id = doc
            .add_event(NewEvent {
                title: "Lecture",
                start: at("2027-01-04T09:00"),
                end: None,
                rrule: Some("FREQ=WEEKLY"),
                color: Some("#111111"),
                preset: None,
                description: Some("Room 1"),
            })
            .unwrap()
            .id;
        let date = "2027-01-11".parse().unwrap();
        let week = |doc: &TaskDoc| {
            let items = doc.agenda("2027-01-04".parse().unwrap()).events;
            let show = |i: &crate::Item| {
                let note = i.description.clone().unwrap_or_default();
                format!("{} {note} {}", i.color, i.changed)
            };
            (show(&items[0]), show(&items[1]))
        };
        let change = Change {
            preset: Some(&red.id),
            description: Some("Bring the report"),
            ..Change::default()
        };
        doc.edit_occurrence(&id, date, &change).unwrap();
        assert_eq!(week(&doc).0, "#111111 Room 1 false");
        assert_eq!(week(&doc).1, "#ff0000 Bring the report true");

        // Empty follows the series again.
        let back = Change {
            color: Some(""),
            description: Some(""),
            ..Change::default()
        };
        doc.edit_occurrence(&id, date, &back).unwrap();
        assert_eq!(week(&doc).1, "#111111 Room 1 false");

        doc.edit_occurrence(&id, date, &follow(&red.id)).unwrap();
        doc.delete_preset(&red.id).unwrap();
        assert_eq!(week(&doc).1, "#ff0000 Room 1 true");
        doc.reset_occurrence(&id, date).unwrap();
        assert_eq!(week(&doc).1, "#111111 Room 1 false");
    }

    #[test]
    fn color_and_preset_are_checked() {
        let mut doc = TaskDoc::new();
        let preset = doc.add_preset(None, "#123456").unwrap();
        let code = |r: Result<()>| code_of(&r.unwrap_err());
        assert_eq!(
            code(doc.add_preset(None, "blue").map(drop)),
            ErrorCode::InvalidColor
        );
        let task = |color, preset| NewTask {
            title: "x",
            color,
            preset,
            ..NewTask::default()
        };
        let both = task(Some("#000000"), Some(preset.id.as_str()));
        assert_eq!(code(doc.add(both).map(drop)), ErrorCode::InvalidInput);
        let missing = task(None, Some("nothing"));
        assert_eq!(code(doc.add(missing).map(drop)), ErrorCode::NotFound);
        assert!(doc.tasks().is_empty());

        // Unlinking alone keeps what was shown.
        let id = doc.add(task(None, Some(&preset.id))).unwrap().id;
        doc.update_task(&id, &follow("")).unwrap();
        let item = doc.item_by_id(&id).unwrap();
        assert_eq!((item.color.as_str(), item.preset), ("#123456", None));
    }
}
