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

use crate::now_ms;

const TASK_PREFIX: &str = "task:";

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
        self.doc.commit();
        Ok(())
    }

    pub fn set_title(&mut self, id: &str, title: &str) -> Result<()> {
        let obj = self.task_obj(id)?;
        self.doc.put(&obj, "title", title)?;
        self.doc.put(&obj, "updated_at", now_ms() as i64)?;
        self.doc.commit();
        Ok(())
    }

    /// Deleting wins over a concurrent edit of the same task.
    pub fn delete(&mut self, id: &str) -> Result<()> {
        self.task_obj(id)?;
        self.doc.delete(ROOT, format!("{TASK_PREFIX}{id}"))?;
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
    fn save_and_load_round_trip() {
        let mut a = TaskDoc::new();
        a.add("persist me", Some("2027-02-01")).unwrap();
        let loaded = TaskDoc::load(&a.save()).unwrap();
        assert_eq!(a.tasks(), loaded.tasks());
    }
}
