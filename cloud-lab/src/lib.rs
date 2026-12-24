//! Sync through a folder that something else carries between devices.
//!
//! Each device writes one file of its own, its whole document, encrypted with a
//! key all devices share, and merges everyone else's. Two devices never write
//! the same file, so the folder's sync tool has no conflicts to settle, and
//! Automerge makes the order of merging irrelevant.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Result, anyhow};
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use schoolsync_core::doc::{SCHEMA_VERSION, TaskDoc};

const MAGIC: &[u8] = b"HRCLOUD1";
pub const KEY_LEN: usize = 32;

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("random: {e}"))?;
    Ok(bytes)
}

/// A name for a device's file that says nothing about the device.
pub fn new_name() -> Result<String> {
    Ok(random::<8>()?.iter().map(|b| format!("{b:02x}")).collect())
}

/// One device's way into the folder.
pub struct Folder {
    dir: PathBuf,
    name: String,
    key: LessSafeKey,
}

/// What one sync did.
#[derive(Debug, Default)]
pub struct Report {
    /// Files of others that brought something new.
    pub merged: usize,
    /// Files that could not be used, and why.
    pub skipped: Vec<(String, &'static str)>,
    /// The own file was written.
    pub wrote: bool,
}

impl Folder {
    pub fn new(dir: &Path, name: &str, key: &[u8; KEY_LEN]) -> Result<Self> {
        let key = UnboundKey::new(&CHACHA20_POLY1305, key).map_err(|_| anyhow!("bad key"))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            name: name.to_string(),
            key: LessSafeKey::new(key),
        })
    }

    pub fn own_file(&self) -> PathBuf {
        self.dir.join(&self.name)
    }

    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce = random::<NONCE_LEN>()?;
        let mut body = plain.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(MAGIC),
                &mut body,
            )
            .map_err(|_| anyhow!("encryption failed"))?;
        Ok([MAGIC, &nonce, &body].concat())
    }

    /// The document in a file, or why it cannot be used.
    fn read(&self, file: &Path) -> Result<TaskDoc, &'static str> {
        let sealed = fs::read(file).map_err(|_| "cannot be read")?;
        let rest = sealed.strip_prefix(MAGIC).ok_or("not one of ours")?;
        let (nonce, body) = rest.split_at_checked(NONCE_LEN).ok_or("incomplete")?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| "incomplete")?;
        let mut body = body.to_vec();
        let plain = self
            .key
            .open_in_place(nonce, Aad::from(MAGIC), &mut body)
            .map_err(|_| "incomplete, or another key")?;
        let doc = TaskDoc::load(plain).map_err(|_| "damaged")?;
        if doc.schema_version() > SCHEMA_VERSION {
            return Err("from a newer version");
        }
        Ok(doc)
    }

    /// Take in what the others wrote, then write what they lack.
    pub fn sync(&self, doc: &mut TaskDoc) -> Result<Report> {
        let mut report = Report::default();
        let own = self.own_file();
        for entry in fs::read_dir(&self.dir)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // Hidden files are unfinished ones, ours or the sync tool's.
            if path == own || name.starts_with('.') || !path.is_file() {
                continue;
            }
            match self.read(&path) {
                Ok(mut other) => report.merged += usize::from(doc.merge(&mut other)?),
                Err(why) => report.skipped.push((name, why)),
            }
        }
        let current = self.read(&own).map(|mut mine| mine.heads());
        if current != Ok(doc.heads()) {
            // Whole or not at all: others never see half a file of ours.
            let part = self.dir.join(format!(".{}.part", self.name));
            fs::write(&part, self.seal(&doc.save())?)?;
            fs::rename(&part, &own)?;
            report.wrote = true;
        }
        Ok(report)
    }
}
