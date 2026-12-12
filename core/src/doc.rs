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
use serde::{Deserialize, Serialize};

use crate::{now_ms, revoke::Revocation};

const TASK_PREFIX: &str = "task:";
const REVOKE_PREFIX: &str = "revoke:";
const SCHEMA_KEY: &str = "schema_version";

/// The newest document layout this build understands. Raise it whenever an
/// older build would misread or damage what a newer one writes. A document
/// without the field is version 1.
///
/// * 2: signed revocations, which older builds would not enforce.
pub const SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub done: bool,
    /// Free-form date, normally `YYYY-MM-DD`.
    pub due: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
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

    pub fn add(&mut self, title: &str, due: Option<&str>) -> Result<Task> {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|e| anyhow!("random: {e}"))?;
        let id = HEXLOWER.encode(&random);
        let now = now_ms();

        let obj = self
            .doc
            .put_object(ROOT, format!("{TASK_PREFIX}{id}"), ObjType::Map)?;
        self.doc.put(&obj, "title", title)?;
        self.doc.put(&obj, "done", false)?;
        if let Some(due) = due {
            self.doc.put(&obj, "due", due)?;
        }
        self.doc.put(&obj, "created_at", now as i64)?;
        self.doc.put(&obj, "updated_at", now as i64)?;
        self.stamp_schema()?;
        self.doc.commit();

        Ok(Task {
            id,
            title: title.into(),
            done: false,
            due: due.map(Into::into),
            created_at: now,
            updated_at: now,
        })
    }

    fn task_obj(&self, id: &str) -> Result<ObjId> {
        match self.doc.get(ROOT, format!("{TASK_PREFIX}{id}"))? {
            Some((Value::Object(ObjType::Map), obj)) => Ok(obj),
            _ => Err(anyhow!("no task with id {id}")),
        }
    }

    pub fn set_done(&mut self, id: &str, done: bool) -> Result<()> {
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
        self.task_obj(id)?;
        self.doc.delete(ROOT, format!("{TASK_PREFIX}{id}"))?;
        self.stamp_schema()?;
        self.doc.commit();
        Ok(())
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
                    due: self.string(&obj, "due"),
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

#[cfg(test)]
mod tests {
    use super::*;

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
        a.add("from a", None).unwrap();
        b.add("from b", Some("2027-01-31")).unwrap();

        sync(&mut a, &mut b);

        assert_eq!(a.tasks(), b.tasks());
        assert_eq!(a.tasks().len(), 2);
        assert_eq!(
            by_title(&a.tasks(), "from b").due.as_deref(),
            Some("2027-01-31")
        );
    }

    #[test]
    fn concurrent_offline_edits_merge() {
        let mut a = TaskDoc::new();
        let milk = a.add("milk", None).unwrap();
        let essay = a.add("essay", None).unwrap();
        let old = a.add("old", None).unwrap();
        let mut b = a.fork();

        // Offline edits on both sides, including two fields of the same task.
        a.set_done(&milk.id, true).unwrap();
        a.add("new on a", None).unwrap();
        a.delete(&old.id).unwrap();
        b.set_title(&milk.id, "oat milk").unwrap();
        b.set_done(&essay.id, true).unwrap();
        b.add("new on b", None).unwrap();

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
        let t = a.add("draft", None).unwrap();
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
        let t = a.add("x", None).unwrap();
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
        a.add("x", None).unwrap();
        let mut b = TaskDoc::new();
        b.set_schema_version(SCHEMA_VERSION + 1);

        sync(&mut a, &mut b);

        for doc in [&a, &b] {
            assert_eq!(doc.schema_version(), SCHEMA_VERSION + 1);
            assert!(doc.check_writable().is_err());
        }
    }

    #[test]
    fn save_and_load_round_trip() {
        let mut a = TaskDoc::new();
        a.add("persist me", Some("2027-02-01")).unwrap();
        let loaded = TaskDoc::load(&a.save()).unwrap();
        assert_eq!(a.tasks(), loaded.tasks());
    }
}
