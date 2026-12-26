//! Files that are damaged, full disks, two processes, very large data.

use std::{fs, path::Path, sync::Arc};

use super::*;
use crate::{Device, ErrorCode, code_of, secrets::MemoryStore, store::DOC_FILE};

fn open(dir: &Path, secrets: &Arc<MemoryStore>) -> anyhow::Result<Device> {
    Device::open_with(dir, "x", Some(secrets.clone()))
}

fn add(device: &Device, title: &str) -> anyhow::Result<()> {
    let new = NewTask {
        title,
        ..Default::default()
    };
    device.add_task(new).map(drop)
}

/// A device with one task, closed again.
fn used() -> (tempfile::TempDir, Arc<MemoryStore>) {
    let dir = tempfile::TempDir::new().unwrap();
    let secrets = Arc::new(MemoryStore::default());
    add(&open(dir.path(), &secrets).unwrap(), "Essay").unwrap();
    (dir, secrets)
}

/// An empty file is what a crash of the system can leave behind.
#[test]
fn a14_an_empty_data_file_is_reported_and_not_taken_for_no_data() {
    let (dir, secrets) = used();
    fs::write(dir.path().join(DOC_FILE), b"").unwrap();
    match open(dir.path(), &secrets) {
        Ok(device) => panic!("opened with {} tasks and no warning", device.tasks().len()),
        Err(e) => assert_eq!(code_of(&e), ErrorCode::DataDamaged),
    }
}

#[test]
fn a14_a_cut_or_changed_data_file_is_reported_and_left_alone() {
    let (dir, secrets) = used();
    let path = dir.path().join(DOC_FILE);
    let whole = fs::read(&path).unwrap();
    let mut damaged: Vec<Vec<u8>> = (1..whole.len())
        .step_by(7)
        .map(|n| whole[..n].to_vec())
        .collect();
    for at in (0..whole.len()).step_by(11) {
        let mut bytes = whole.clone();
        bytes[at] ^= 0x20;
        damaged.push(bytes);
    }
    for bytes in damaged {
        fs::write(&path, &bytes).unwrap();
        assert!(open(dir.path(), &secrets).is_err(), "{} bytes", bytes.len());
        assert!(fs::read(&path).unwrap() == bytes, "the file was written to");
    }
    fs::write(&path, &whole).unwrap();
    assert_eq!(open(dir.path(), &secrets).unwrap().tasks().len(), 1);
}

#[cfg(unix)]
#[test]
#[ignore = "known failure A15: the change stays in memory"]
fn a15_a_change_that_cannot_be_saved_is_not_half_there() {
    use std::os::unix::fs::PermissionsExt;

    let (dir, secrets) = used();
    let device = open(dir.path(), &secrets).unwrap();
    let mode = |m| fs::set_permissions(dir.path(), fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    let refused = add(&device, "Poem");
    let shown = device.tasks().len();
    mode(0o700);
    if refused.is_ok() {
        // Permissions mean nothing to root.
        return;
    }
    // The user was told it failed, and tries again.
    add(&device, "Poem").unwrap();
    assert_eq!((shown, device.tasks().len()), (1, 2));
}

#[test]
fn a22_two_processes_on_one_folder_lose_nothing() {
    let (dir, secrets) = used();
    let a = Arc::new(open(dir.path(), &secrets).unwrap());
    let b = Arc::new(open(dir.path(), &secrets).unwrap());
    let threads: Vec<_> = [a.clone(), b.clone()]
        .into_iter()
        .enumerate()
        .map(|(who, device)| {
            std::thread::spawn(move || {
                for n in 0..25 {
                    add(&device, &format!("{who}-{n}")).unwrap();
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    assert_eq!(open(dir.path(), &secrets).unwrap().tasks().len(), 51);
}

/// Names and settings are worth less than the data they lock away.
#[test]
fn c1_a_damaged_settings_file_does_not_lock_the_user_out() {
    let (dir, secrets) = used();
    let mut failed = Vec::new();
    for damage in ["", "{", "{\"port\": \"x\"}", "null"] {
        fs::write(dir.path().join("settings.json"), damage).unwrap();
        match open(dir.path(), &secrets) {
            Ok(device) => {
                assert!(device.settings_were_reset(), "{damage:?}: not said");
                assert_eq!(device.tasks().len(), 1);
                let aside = dir.path().join("settings.json.damaged");
                assert_eq!(fs::read_to_string(aside).unwrap(), damage);
            }
            Err(e) => failed.push(format!("{damage:?}: {e:#}")),
        }
        // Once: the next start has good settings again.
        assert!(!open(dir.path(), &secrets).unwrap().settings_were_reset());
    }
    assert_eq!(failed, Vec::<String>::new());
}

/// The lists of trusted and revoked devices are about safety: starting without
/// them is not an option, but the reason must be named.
#[test]
fn c1_damaged_lists_of_devices_are_named_as_damaged() {
    let (dir, secrets) = used();
    fs::write(dir.path().join("revoked.json"), "[").unwrap();
    let error = open(dir.path(), &secrets).err().unwrap();
    assert_eq!(code_of(&error), ErrorCode::DataDamaged);
}

#[test]
fn old_leftovers_in_the_folder_do_no_harm() {
    let (dir, secrets) = used();
    fs::write(dir.path().join("tasks.automerge.tmp999"), b"half").unwrap();
    fs::write(dir.path().join("untis.cache"), b"half").unwrap();
    let device = open(dir.path(), &secrets).unwrap();
    assert_eq!(device.tasks().len(), 1);
    assert_eq!(device.untis_cached_week("2027-03-01", false).unwrap(), None);
}

/// Everything goes in one message at the first sync, and one may be 16 MiB.
#[test]
#[ignore = "known failure A18: everything goes in one message, 16 MiB at most"]
fn a18_the_first_sync_of_very_large_notes_fits_in_a_message() {
    let mut rng = Rng::new(18);
    let mut doc = TaskDoc::new();
    // As pasted pictures look: text that cannot be made much smaller.
    for _ in 0..24 {
        let id = doc.add_note(Some("Scan"), None, None).unwrap();
        let text: String = (0..1024 * 1024)
            .map(|_| (b'0' + rng.below(75) as u8) as char)
            .collect();
        let version = doc.note(&id).unwrap().version;
        doc.save_note(&id, &text, &version).unwrap();
    }
    let mut other = TaskDoc::new();
    let (mut mine, mut theirs) = (sync::State::new(), sync::State::new());
    let mut largest = 0;
    loop {
        let out = doc.generate_sync_message(&mut mine);
        if let Some(m) = &out {
            largest = largest.max(m.len());
            other.receive_sync_message(&mut theirs, m).unwrap();
        }
        let back = other.generate_sync_message(&mut theirs);
        if let Some(m) = &back {
            doc.receive_sync_message(&mut mine, m).unwrap();
        }
        if out.is_none() && back.is_none() {
            break;
        }
    }
    assert!(largest < 16 * 1024 * 1024, "{largest} bytes in one message");
}
