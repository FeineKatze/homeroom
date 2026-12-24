//! What a folder carried by a sync tool can do to the files, and whether the
//! devices still end up the same.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use cloud_lab::{Folder, KEY_LEN, new_name};
use schoolsync_core::{NewTask, doc::TaskDoc};

const KEY: [u8; KEY_LEN] = [1; KEY_LEN];
const NEW_KEY: [u8; KEY_LEN] = [2; KEY_LEN];

/// An empty folder of its own.
fn folder() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cloud-lab-{}", new_name().unwrap()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct Device {
    doc: TaskDoc,
    folder: Folder,
    dir: PathBuf,
    name: String,
}

impl Device {
    fn new(dir: &Path, name: &str) -> Self {
        Self {
            doc: TaskDoc::new(),
            folder: Folder::new(dir, name, &KEY).unwrap(),
            dir: dir.to_path_buf(),
            name: name.into(),
        }
    }

    fn rekey(&mut self, key: &[u8; KEY_LEN]) {
        self.folder = Folder::new(&self.dir, &self.name, key).unwrap();
    }

    fn add(&mut self, title: &str) -> String {
        let new = NewTask {
            title,
            ..Default::default()
        };
        self.doc.add(new).unwrap().id
    }

    fn sync(&mut self) -> cloud_lab::Report {
        self.folder.sync(&mut self.doc).unwrap()
    }

    fn titles(&self) -> BTreeSet<String> {
        self.doc.tasks().into_iter().map(|t| t.title).collect()
    }
}

fn set(titles: &[&str]) -> BTreeSet<String> {
    titles.iter().map(|t| t.to_string()).collect()
}

#[test]
fn devices_that_are_never_on_together_end_up_the_same() {
    let dir = folder();
    let (mut pc, mut phone) = (Device::new(&dir, "pc"), Device::new(&dir, "phone"));
    pc.add("from the pc");
    phone.add("from the phone");
    pc.sync();
    phone.sync();
    pc.sync();
    assert_eq!(pc.titles(), set(&["from the pc", "from the phone"]));
    assert_eq!(pc.titles(), phone.titles());
    // With nothing new, nothing is written: a sync tool is left in peace.
    phone.sync();
    assert!(!phone.sync().wrote);
    assert!(!pc.sync().wrote);
}

#[test]
fn what_was_deleted_stays_deleted_though_an_old_file_still_has_it() {
    let dir = folder();
    let (mut pc, mut phone) = (Device::new(&dir, "pc"), Device::new(&dir, "phone"));
    let id = pc.add("gone soon");
    pc.sync();
    phone.sync();
    pc.doc.delete(&id).unwrap();
    pc.sync(); // The phone's file still holds the task.
    assert!(pc.titles().is_empty());
    phone.sync();
    assert!(phone.titles().is_empty());
}

#[test]
fn half_a_file_is_passed_over_until_it_is_whole() {
    let dir = folder();
    let (mut pc, mut phone) = (Device::new(&dir, "pc"), Device::new(&dir, "phone"));
    pc.add("whole");
    pc.sync();
    let full = fs::read(dir.join("pc")).unwrap();
    for length in [0, 4, 12, full.len() / 2, full.len() - 1] {
        fs::write(dir.join("pc"), &full[..length]).unwrap();
        assert_eq!(phone.sync().skipped.len(), 1, "cut at {length}");
        assert!(phone.titles().is_empty());
    }
    fs::write(dir.join("pc"), full).unwrap();
    phone.sync();
    assert_eq!(phone.titles(), set(&["whole"]));
}

#[test]
fn old_versions_copies_and_lost_files_do_no_harm() {
    let dir = folder();
    let (mut pc, mut phone) = (Device::new(&dir, "pc"), Device::new(&dir, "phone"));
    pc.add("first");
    pc.sync();
    let old = fs::read(dir.join("pc")).unwrap();
    pc.add("second");
    pc.sync();
    phone.sync();
    // The sync tool brings back an old version, and keeps a conflict copy.
    fs::write(dir.join("pc"), &old).unwrap();
    fs::write(dir.join("pc (conflicted copy)"), &old).unwrap();
    fs::write(dir.join(".stfolder-marker"), "tool's own").unwrap();
    let report = phone.sync();
    assert!(report.skipped.is_empty());
    assert_eq!(phone.titles(), set(&["first", "second"]));
    // A device puts its file right again, also after it was deleted.
    assert!(pc.sync().wrote);
    fs::remove_file(dir.join("pc")).unwrap();
    assert!(pc.sync().wrote);
}

#[test]
fn a_revoked_device_is_only_shut_out_by_a_new_key() {
    let dir = folder();
    let (mut pc, mut lost) = (Device::new(&dir, "pc"), Device::new(&dir, "lost"));
    pc.add("shared before");
    pc.sync();
    lost.sync();
    // Revoking alone does nothing here: it can still write, and is merged.
    lost.add("written after revoking");
    lost.sync();
    pc.sync();
    assert!(pc.titles().contains("written after revoking"));

    pc.rekey(&NEW_KEY);
    pc.add("secret");
    pc.sync();
    lost.add("injected");
    lost.sync();
    let report = pc.sync();
    assert_eq!(
        report.skipped,
        [("lost".to_string(), "incomplete, or another key")]
    );
    assert!(!pc.titles().contains("injected"));
    assert!(!lost.titles().contains("secret"));
}

#[test]
fn a_device_without_the_new_key_yet_waits_and_loses_nothing() {
    let dir = folder();
    let (mut pc, mut phone) = (Device::new(&dir, "pc"), Device::new(&dir, "phone"));
    pc.rekey(&NEW_KEY);
    pc.add("on the pc");
    pc.sync();
    phone.add("on the phone");
    phone.sync();
    pc.sync();
    assert_eq!(pc.titles(), set(&["on the pc"]));
    phone.rekey(&NEW_KEY); // Handed over the next time they meet directly.
    phone.sync();
    pc.sync();
    assert_eq!(pc.titles(), phone.titles());
    assert_eq!(pc.titles().len(), 2);
}

#[test]
fn random_work_on_three_devices_converges() {
    let dir = folder();
    let mut devices = ["a", "b", "c"].map(|n| Device::new(&dir, n));
    let mut ids: Vec<(usize, String)> = Vec::new();
    // A small fixed generator: the same choices every run.
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % bound as u64) as usize
    };
    for step in 0..600 {
        let who = next(3);
        match next(6) {
            0 | 1 => ids.push((who, devices[who].add(&format!("task {step}")))),
            2 => {
                // Delete one it knows of.
                let known: Vec<String> =
                    devices[who].doc.tasks().into_iter().map(|t| t.id).collect();
                if !known.is_empty() {
                    let id = known[next(known.len())].clone();
                    devices[who].doc.delete(&id).unwrap();
                }
            }
            3 => {
                // Another file arrives only in part.
                let other = dir.join(["a", "b", "c"][next(3)]);
                if let Ok(bytes) = fs::read(&other)
                    && !bytes.is_empty()
                {
                    fs::write(&other, &bytes[..next(bytes.len())]).unwrap();
                }
            }
            _ => {
                devices[who].sync();
            }
        }
    }
    for _ in 0..2 {
        devices.iter_mut().for_each(|d| {
            d.sync();
        });
    }
    assert!(!devices[0].titles().is_empty());
    assert_eq!(devices[0].titles(), devices[1].titles());
    assert_eq!(devices[0].titles(), devices[2].titles());
    assert_eq!(devices[0].doc.heads(), devices[2].doc.heads());
}

/// How big the files get: run with `--nocapture` to see the numbers.
#[test]
fn sizes() {
    let dir = folder();
    let mut pc = Device::new(&dir, "pc");
    for count in 1..=1000 {
        pc.add(&format!(
            "Homework number {count}: read the chapter and answer the questions"
        ));
        if [100, 500, 1000].contains(&count) {
            let start = std::time::Instant::now();
            pc.sync();
            let size = fs::metadata(dir.join("pc")).unwrap().len();
            println!("{count} tasks: {size} bytes, sync {:?}", start.elapsed());
        }
    }
}
