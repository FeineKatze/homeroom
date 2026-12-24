//! Notes: plain text that merges character by character.
//!
//! A save names the version of the document the text was written against, and
//! is applied to that version. Whatever arrived since is then merged with it,
//! instead of being overwritten by text that never saw it.
//!
//! Deleting only marks a note, so that it can be restored, also if another
//! device was still writing in it.

use anyhow::{Result, anyhow};
use automerge::{ChangeHash, ObjId, ObjType, ROOT, ReadDoc, Value, transaction::Transactable};
use serde::Serialize;

use super::TaskDoc;
use crate::{
    error::{ErrorCode, fail},
    now_ms,
};

pub(super) const NOTE_PREFIX: &str = "note:";
/// How much of the first line stands in for a missing name.
const PREVIEW_CHARS: usize = 80;

/// A note without its text, for lists.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NoteInfo {
    pub id: String,
    pub name: Option<String>,
    /// The first line that has something in it, shortened.
    pub preview: String,
    /// `#rrggbb`.
    pub color: String,
    /// The preset the color comes from.
    pub preset: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    /// Set while the note is in "Recently deleted".
    pub deleted_at: Option<u64>,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    #[serde(flatten)]
    pub info: NoteInfo,
    pub text: String,
    /// What `text` is as of. Give it back when saving.
    pub version: String,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SavedNote {
    /// The version whose text is exactly what was just saved. Save from this
    /// one if the editor has moved on in the meantime.
    pub base: String,
    /// The note now, with anything merged in from elsewhere.
    pub note: Note,
}

fn preview(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    line.unwrap_or_default()
        .chars()
        .take(PREVIEW_CHARS)
        .collect()
}

impl TaskDoc {
    /// Notes, oldest first; or the deleted ones, last deleted first.
    pub fn notes(&self, deleted: bool) -> Vec<NoteInfo> {
        let mut notes: Vec<NoteInfo> = self
            .keys_with(NOTE_PREFIX)
            .iter()
            .filter_map(|key| {
                self.note_info(key.strip_prefix(NOTE_PREFIX)?)
                    .ok()
                    .map(|n| n.0)
            })
            .filter(|n| n.deleted_at.is_some() == deleted)
            .collect();
        notes.sort_by(|a, b| {
            let newest = b.deleted_at.cmp(&a.deleted_at);
            newest.then_with(|| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)))
        });
        notes
    }

    fn note_info(&self, id: &str) -> Result<(NoteInfo, String)> {
        let obj = self.record(NOTE_PREFIX, id)?;
        let text = self.doc.text(self.body(&obj)?)?;
        let (color, preset) = self.paint(&obj);
        let info = NoteInfo {
            id: id.into(),
            name: self.string(&obj, "name"),
            preview: preview(&text),
            color,
            preset,
            created_at: self.timestamp(&obj, "created_at"),
            updated_at: self.timestamp(&obj, "updated_at"),
            deleted_at: Some(self.timestamp(&obj, "deleted_at")).filter(|t| *t > 0),
        };
        Ok((info, text))
    }

    fn body(&self, obj: &ObjId) -> Result<ObjId> {
        match self.doc.get(obj, "text")? {
            Some((Value::Object(ObjType::Text), text)) => Ok(text),
            _ => Err(fail(ErrorCode::DataDamaged, "a note has no text")),
        }
    }

    pub fn note(&mut self, id: &str) -> Result<Note> {
        let (info, text) = self.note_info(id)?;
        let version = self.version(id);
        Ok(Note {
            info,
            text,
            version,
        })
    }

    /// Names the note and a state of the data, so that what was written for
    /// one note cannot be saved over another.
    fn version(&mut self, id: &str) -> String {
        let heads: Vec<String> = self.doc.get_heads().iter().map(|h| h.to_string()).collect();
        format!("{id}:{}", heads.join(","))
    }

    /// The changes a version names, if this document has them all.
    fn parse_version(&mut self, id: &str, version: &str) -> Result<Vec<ChangeHash>> {
        let unknown = || fail(ErrorCode::InvalidInput, "unknown version of the note");
        version
            .strip_prefix(id)
            .and_then(|rest| rest.strip_prefix(':'))
            .ok_or_else(unknown)?
            .split(',')
            .map(|hex| {
                let hash: ChangeHash = hex.parse().map_err(|_| unknown())?;
                self.doc.get_change_by_hash(&hash).ok_or_else(unknown)?;
                Ok(hash)
            })
            .collect()
    }

    /// Add an empty note and return its id.
    pub fn add_note(
        &mut self,
        name: Option<&str>,
        color: Option<&str>,
        preset: Option<&str>,
    ) -> Result<String> {
        let color = self.new_color(None, color, preset)?.flatten();
        let (id, obj, _) = self.create(NOTE_PREFIX)?;
        self.doc.put_object(&obj, "text", ObjType::Text)?;
        if let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) {
            self.doc.put(&obj, "name", name)?;
        }
        self.put_details(&obj, Some(color.as_deref()), None)?;
        self.commit()?;
        Ok(id)
    }

    /// Change the name or color. `None` leaves one alone, empty removes it.
    pub fn update_note(
        &mut self,
        id: &str,
        name: Option<&str>,
        color: Option<&str>,
        preset: Option<&str>,
    ) -> Result<()> {
        let obj = self.record(NOTE_PREFIX, id)?;
        let stored = self.string(&obj, "color");
        let color = self.new_color(stored.as_deref(), color, preset)?;
        if let Some(name) = name.map(str::trim)
            && self.string(&obj, "name").unwrap_or_default() != name
        {
            match name {
                "" => self.doc.delete(&obj, "name")?,
                name => self.doc.put(&obj, "name", name)?,
            }
        }
        self.put_details(&obj, color.as_ref().map(Option::as_deref), None)?;
        self.touch(&obj)
    }

    /// Replace the text as it was at `version` with `text`.
    pub fn save_note(&mut self, id: &str, text: &str, version: &str) -> Result<SavedNote> {
        // Fails early for an unknown note or version.
        self.record(NOTE_PREFIX, id)?;
        let at = self.parse_version(id, version)?;
        self.doc.isolate(&at);
        let written = self.write_text(id, text);
        let base = self.version(id);
        self.doc.integrate();
        if written? {
            let obj = self.record(NOTE_PREFIX, id)?;
            self.touch(&obj)?;
        }
        Ok(SavedNote {
            base,
            note: self.note(id)?,
        })
    }

    /// Returns whether anything differed.
    fn write_text(&mut self, id: &str, text: &str) -> Result<bool> {
        // The note may be newer than the version the text was written against.
        let body = self
            .record(NOTE_PREFIX, id)
            .and_then(|obj| self.body(&obj))
            .map_err(|_| anyhow!(fail(ErrorCode::InvalidInput, "unknown version of the note")))?;
        if self.doc.text(&body)? == text {
            return Ok(false);
        }
        self.doc.update_text(&body, text)?;
        Ok(true)
    }

    /// Move a note to "Recently deleted".
    pub fn delete_note(&mut self, id: &str) -> Result<()> {
        let obj = self.record(NOTE_PREFIX, id)?;
        self.doc.put(&obj, "deleted_at", now_ms() as i64)?;
        self.commit()
    }

    pub fn restore_note(&mut self, id: &str) -> Result<()> {
        let obj = self.record(NOTE_PREFIX, id)?;
        if self.scalar(&obj, "deleted_at").is_some() {
            self.doc.delete(&obj, "deleted_at")?;
        }
        self.commit()
    }

    /// Delete for good. Only what has been deleted already.
    pub fn purge_note(&mut self, id: &str) -> Result<()> {
        let obj = self.record(NOTE_PREFIX, id)?;
        if self.scalar(&obj, "deleted_at").is_none() {
            return Err(fail(ErrorCode::InvalidInput, "delete the note first"));
        }
        self.doc.delete(ROOT, format!("{NOTE_PREFIX}{id}"))?;
        self.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_of;

    fn sync(a: &mut TaskDoc, b: &mut TaskDoc) {
        a.merge(b).unwrap();
        b.merge(a).unwrap();
    }

    /// Two devices that both have a note reading `text`.
    fn two_with(text: &str) -> (TaskDoc, TaskDoc, String) {
        let mut a = TaskDoc::new();
        let id = a.add_note(None, None, None).unwrap();
        let version = a.note(&id).unwrap().version;
        a.save_note(&id, text, &version).unwrap();
        let b = a.fork();
        (a, b, id)
    }

    /// Edit as an editor would: read, then save against what was read.
    fn write(doc: &mut TaskDoc, id: &str, change: impl Fn(&str) -> String) {
        let note = doc.note(id).unwrap();
        doc.save_note(id, &change(&note.text), &note.version)
            .unwrap();
    }

    #[test]
    fn both_devices_edits_to_one_note_survive() {
        let (mut a, mut b, id) = two_with("Shopping\nmilk\n");
        write(&mut a, &id, |t| t.replace("Shopping", "Shopping list"));
        write(&mut b, &id, |t| format!("{t}bread\n"));
        sync(&mut a, &mut b);
        for doc in [&mut a, &mut b] {
            assert_eq!(doc.note(&id).unwrap().text, "Shopping list\nmilk\nbread\n");
        }
        assert_eq!(a.notes(false)[0].preview, "Shopping list");
    }

    #[test]
    fn saving_from_an_old_version_keeps_what_arrived_since() {
        let (mut a, mut b, id) = two_with("one\n");
        // The editor on A reads, then B's text arrives while the user types.
        let open = a.note(&id).unwrap();
        write(&mut b, &id, |t| format!("zero\n{t}"));
        sync(&mut a, &mut b);
        let saved = a.save_note(&id, "one\ntwo\n", &open.version).unwrap();
        assert_eq!(saved.note.text, "zero\none\ntwo\n");

        // Still typing: the editor never showed "zero", so saves from `base`.
        let again = a.save_note(&id, "one\ntwo\nthree\n", &saved.base).unwrap();
        assert_eq!(again.note.text, "zero\none\ntwo\nthree\n");
        sync(&mut a, &mut b);
        assert_eq!(b.note(&id).unwrap().text, "zero\none\ntwo\nthree\n");
    }

    #[test]
    fn a_deleted_note_keeps_later_edits_and_can_be_restored() {
        let (mut a, mut b, id) = two_with("draft");
        a.delete_note(&id).unwrap();
        write(&mut b, &id, |t| format!("{t}, finished"));
        sync(&mut a, &mut b);
        assert!(a.notes(false).is_empty());
        assert_eq!(a.notes(true)[0].preview, "draft, finished");

        a.restore_note(&id).unwrap();
        assert_eq!(a.notes(false).len(), 1);
        assert_eq!(
            code_of(&a.purge_note(&id).unwrap_err()),
            ErrorCode::InvalidInput
        );
        a.delete_note(&id).unwrap();
        a.purge_note(&id).unwrap();
        assert!(a.notes(true).is_empty());
    }

    #[test]
    fn names_colors_and_bad_saves() {
        let mut doc = TaskDoc::new();
        let preset = doc.add_preset(None, "#112233").unwrap();
        let before = doc.version("");
        let id = doc
            .add_note(Some(" Plan "), None, Some(&preset.id))
            .unwrap();
        let note = doc.note(&id).unwrap();
        assert_eq!(note.info.name.as_deref(), Some("Plan"));
        assert_eq!(note.info.color, "#112233");

        doc.update_note(&id, Some(""), None, None).unwrap();
        doc.delete_preset(&preset.id).unwrap();
        let info = &doc.notes(false)[0];
        assert_eq!(
            (info.name.as_deref(), info.color.as_str()),
            (None, "#112233")
        );
        assert_eq!(info.preset, None);

        // Of this note, but from before there was one.
        let early = format!("{id}{before}");
        for version in ["", "nonsense", &"0".repeat(64), &early] {
            let error = doc.save_note(&id, "x", version).unwrap_err();
            assert_eq!(code_of(&error), ErrorCode::InvalidInput, "{version}");
        }
        // A refused save leaves the document as usable as before.
        write(&mut doc, &id, |_| "works".into());
        assert_eq!(doc.note(&id).unwrap().text, "works");
    }
}
