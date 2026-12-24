//! Changes made on several devices at once: nothing may be lost, and all
//! devices must end up with the same.

use std::collections::{BTreeMap, BTreeSet};

use jiff::ToSpan;

use super::*;
use crate::{Change, code_of, error::ErrorCode};

const WEEKLY: Option<&str> = Some("FREQ=WEEKLY");

fn split_at(doc: &mut TaskDoc, id: &str, from: &str, rule: &str) -> String {
    doc.set_repeat(id, Some(date(from)), rule).unwrap()
}

/// Done dates of all tasks in March and April 2027.
fn done(doc: &TaskDoc) -> Vec<String> {
    tasks(doc, "2027-03-01", "2027-04-30")
        .into_iter()
        .filter(|i| i.done)
        .map(|i| i.date.unwrap_or_default())
        .collect()
}

#[test]
fn a7_a_tick_survives_a_split_made_on_another_device() {
    let mut a = TaskDoc::new();
    let id = task(&mut a, "Vocabulary", "2027-03-01", WEEKLY);
    let mut b = a.fork();
    split_at(&mut a, &id, "2027-03-15", "FREQ=WEEKLY;INTERVAL=2");
    b.set_occurrence_done(&id, date("2027-03-15"), true)
        .unwrap();
    merge(&mut a, &mut b);
    assert_eq!(done(&a), ["2027-03-15"]);
}

#[test]
fn a7_a_cancelled_date_survives_a_split_made_on_another_device() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    split_at(&mut a, &id, "2027-03-08", "FREQ=WEEKLY;COUNT=3");
    b.set_cancelled(&id, date("2027-03-15"), true).unwrap();
    merge(&mut a, &mut b);
    assert_eq!(
        starts(&events(&a, "2027-03-01", "2027-03-31")),
        ["2027-03-01T15:00", "2027-03-08T15:00", "2027-03-22T15:00"]
    );
}

#[test]
fn a7_a_moved_date_survives_a_split_made_on_another_device() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    split_at(&mut a, &id, "2027-03-08", "FREQ=WEEKLY;COUNT=2");
    let change = Change {
        start: Some("2027-03-16T17:00"),
        ..Default::default()
    };
    b.edit_occurrence(&id, date("2027-03-15"), &change).unwrap();
    merge(&mut a, &mut b);
    assert_eq!(
        starts(&events(&a, "2027-03-01", "2027-03-31")),
        ["2027-03-01T15:00", "2027-03-08T15:00", "2027-03-16T17:00"]
    );
}

#[test]
#[ignore = "known limit A7: the new part has a title of its own"]
fn a7_a_new_title_of_the_series_reaches_the_part_split_off_elsewhere() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    split_at(&mut a, &id, "2027-03-15", "FREQ=WEEKLY;COUNT=1");
    let change = Change {
        title: Some("Chess club"),
        ..Default::default()
    };
    b.update_event(&id, &change).unwrap();
    merge(&mut a, &mut b);
    let titles: Vec<String> = events(&a, "2027-03-01", "2027-03-31")
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert_eq!(titles, ["Chess club"; 3]);
}

#[test]
fn a8_the_same_split_on_two_devices_makes_one_series() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    for doc in [&mut a, &mut b] {
        split_at(doc, &id, "2027-03-15", "FREQ=WEEKLY;INTERVAL=2");
    }
    merge(&mut a, &mut b);
    let found = starts(&events(&a, "2027-03-01", "2027-03-31"));
    assert_eq!(
        found,
        [
            "2027-03-01T15:00",
            "2027-03-08T15:00",
            "2027-03-15T15:00",
            "2027-03-29T15:00"
        ]
    );
}

/// Both split at the same date, then each goes on changing its own copy.
#[test]
fn a8_edits_after_the_same_split_on_two_devices_are_both_kept() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    let new = split_at(&mut a, &id, "2027-03-15", "FREQ=WEEKLY;INTERVAL=2");
    split_at(&mut b, &id, "2027-03-15", "FREQ=WEEKLY;INTERVAL=2");
    let title = Change {
        title: Some("Chess final"),
        ..Default::default()
    };
    let text = Change {
        description: Some("Bring the board"),
        ..Default::default()
    };
    a.update_event(&new, &title).unwrap();
    b.update_event(&new, &text).unwrap();
    merge(&mut a, &mut b);
    let item = a.item_by_id(&new).unwrap();
    assert_eq!(
        (item.title.as_str(), item.description.as_deref()),
        ("Chess final", Some("Bring the board"))
    );
}

#[test]
fn a8_splits_at_different_dates_do_not_double_any_date() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    split_at(&mut a, &id, "2027-03-15", "FREQ=WEEKLY;UNTIL=20270430");
    split_at(&mut b, &id, "2027-03-22", "FREQ=WEEKLY;UNTIL=20270430");
    merge(&mut a, &mut b);
    let found = starts(&events(&a, "2027-03-01", "2027-04-30"));
    let mut once = found.clone();
    once.dedup();
    assert_eq!(found, once);
}

#[test]
fn a9_splitting_twice_at_the_same_date_keeps_the_part_split_off_first() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let first = split_at(&mut doc, &id, "2027-03-15", "FREQ=DAILY;COUNT=3");
    let change = Change {
        title: Some("Training camp"),
        ..Default::default()
    };
    doc.update_event(&first, &change).unwrap();
    // The rest of the old series is made endless again, and split there again.
    doc.set_repeat(&id, None, "FREQ=WEEKLY").unwrap();
    split_at(&mut doc, &id, "2027-03-15", "FREQ=WEEKLY;COUNT=2");
    let titles: Vec<String> = doc.events().into_iter().map(|e| e.title).collect();
    assert!(titles.contains(&"Training camp".into()), "{titles:?}");
}

#[test]
#[ignore = "known failure A10: the title is written before the ends are checked"]
fn a10_a_refused_edit_changes_nothing() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Play", when("2027-03-01T15:00"), None);
    let bad = Change {
        title: Some("Changed"),
        end: Some("2027-03-02"),
        ..Default::default()
    };
    let error = doc.update_event(&id, &bad).unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::InvalidInput);
    assert_eq!(doc.item_by_id(&id).unwrap().title, "Play");
}

#[test]
#[ignore = "known failure A10: the title is written before the ends are checked"]
fn a10_a_refused_edit_of_one_date_changes_nothing() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let bad = Change {
        title: Some("Changed"),
        end: Some("2027-03-09"),
        ..Default::default()
    };
    doc.edit_occurrence(&id, date("2027-03-08"), &bad)
        .unwrap_err();
    assert_eq!(events(&doc, "2027-03-08", "2027-03-08")[0].title, "Chess");
}

#[test]
fn a11_every_field_of_a_task_can_be_changed_on_another_device() {
    let mut a = TaskDoc::new();
    let id = task(&mut a, "Essay", "2027-03-10", None);
    let mut others: Vec<TaskDoc> = (0..5).map(|_| a.fork()).collect();
    let change = |c: Change<'static>| c;
    others[0]
        .update_task(
            &id,
            &change(Change {
                title: Some("Long essay"),
                ..Default::default()
            }),
        )
        .unwrap();
    others[1]
        .update_task(
            &id,
            &change(Change {
                start: Some("2027-03-12"),
                ..Default::default()
            }),
        )
        .unwrap();
    others[2]
        .update_task(
            &id,
            &change(Change {
                description: Some("3 pages"),
                ..Default::default()
            }),
        )
        .unwrap();
    others[3]
        .update_task(
            &id,
            &change(Change {
                color: Some("#ff0000"),
                ..Default::default()
            }),
        )
        .unwrap();
    others[4].set_done(&id, true).unwrap();
    a.set_reminder(&id, "60").unwrap();
    for other in &mut others {
        a.merge(other).unwrap();
    }
    let task = &a.tasks()[0];
    assert_eq!(
        (
            task.title.as_str(),
            task.due.as_ref().unwrap().display().as_str(),
            task.description.as_deref(),
            task.color.as_str(),
            task.done,
            task.remind.as_deref()
        ),
        (
            "Long essay",
            "2027-03-12",
            Some("3 pages"),
            "#ff0000",
            true,
            Some("60")
        )
    );
}

/// Deleting for good wins over an edit, wholly: nothing half is left behind.
#[test]
fn a13_deleting_for_good_against_edits_leaves_nothing_broken() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    a.trash(&id).unwrap();
    a.purge(&id).unwrap();
    let change = Change {
        title: Some("New"),
        ..Default::default()
    };
    b.update_event(&id, &change).unwrap();
    b.edit_occurrence(&id, date("2027-03-08"), &change).unwrap();
    merge(&mut a, &mut b);
    for doc in [&a, &b] {
        assert!(doc.events().is_empty());
        assert!(events(doc, "2027-03-01", "2027-04-01").is_empty());
        assert!(doc.trashed().is_empty());
    }
}

#[test]
#[ignore = "known failure A16: the time of the deletion is believed"]
fn a16_a_device_with_a_clock_in_the_past_does_not_empty_the_trash() {
    // What a device whose clock says 1 January 2024 writes.
    let mut a = TaskDoc::new();
    let id = task(&mut a, "Essay", "", None);
    a.trash(&id).unwrap();
    a.set_field_for_test(&id, "deleted_at", 1_704_067_200_000);
    let mut b = a.fork();
    // Nobody has had it in the trash for 30 days, but it looks like it.
    b.empty_expired(crate::now_ms()).unwrap();
    assert_eq!(b.trashed().len(), 1);
}

#[test]
#[ignore = "known failure A17: deleting for good wins over everything"]
fn a17_restoring_wins_over_the_trash_expiring_elsewhere() {
    let mut a = TaskDoc::new();
    let id = task(&mut a, "Essay", "", None);
    a.trash(&id).unwrap();
    let mut b = a.fork();
    a.untrash(&id).unwrap();
    b.empty_expired(crate::now_ms() + 40 * 86_400_000).unwrap();
    merge(&mut a, &mut b);
    assert_eq!(a.tasks().len(), 1);
}

#[test]
fn a20_text_typed_into_a_note_on_two_devices_is_all_kept() {
    let mut rng = Rng::new(20);
    for _ in 0..40 {
        let mut a = TaskDoc::new();
        let id = a.add_note(Some("Biology"), None, None).unwrap();
        let mut b = a.fork();
        let mut words = Vec::new();
        for round in 0..6 {
            for (name, doc) in [("a", &mut a), ("b", &mut b)] {
                let note = doc.note(&id).unwrap();
                let word = format!("[{name}{round}ü🎒]");
                // At a word's edge, so that both words stay whole.
                let edges: Vec<usize> = std::iter::once(0)
                    .chain(note.text.match_indices(']').map(|(i, _)| i + 1))
                    .collect();
                let mut text = note.text.clone();
                text.insert_str(*rng.pick(&edges), &word);
                doc.save_note(&id, &text, &note.version).unwrap();
                words.push(word);
            }
            if rng.chance(50) {
                sync_by_messages(&mut a, &mut b);
            }
        }
        sync_by_messages(&mut a, &mut b);
        let text = a.note(&id).unwrap().text;
        assert_eq!(text, b.note(&id).unwrap().text);
        for word in words {
            assert!(text.contains(&word), "{word} is gone from {text}");
        }
    }
}

/// The version names a state of all the data, so that of one note is accepted
/// for another. A mix-up in the UI then replaces the whole text (A26).
#[test]
fn a26_a_version_read_from_another_note_is_refused() {
    let mut doc = TaskDoc::new();
    let one = doc.add_note(Some("One"), None, None).unwrap();
    let two = doc.add_note(Some("Two"), None, None).unwrap();
    for (id, text) in [(&two, "text of two"), (&one, "text of one")] {
        let version = doc.note(id).unwrap().version;
        doc.save_note(id, text, &version).unwrap();
    }
    let version = doc.note(&one).unwrap().version;
    let _ = doc.save_note(&two, "text of one, changed", &version);
    assert_eq!(doc.note(&two).unwrap().text, "text of two");
}

#[test]
#[ignore = "known failure A21: only a date can be ticked in a series"]
fn a21_a_tick_survives_making_the_task_repeat_elsewhere() {
    let mut a = TaskDoc::new();
    let id = task(&mut a, "Vocabulary", "2027-03-01", None);
    let mut b = a.fork();
    a.set_done(&id, true).unwrap();
    b.set_repeat(&id, None, "FREQ=WEEKLY").unwrap();
    merge(&mut a, &mut b);
    assert_eq!(done(&a), ["2027-03-01"]);
}

/// Three devices, each in charge of its own field of every task, so that the
/// right outcome is known: the last value each of them wrote.
#[test]
fn a11_random_edits_of_different_fields_are_all_kept() {
    for seed in 0..60 {
        let mut rng = Rng::new(seed);
        let mut devices = vec![TaskDoc::new()];
        let ids: Vec<String> = (0..4)
            .map(|n| task(&mut devices[0], &format!("T{n}"), "2027-03-10", None))
            .collect();
        let first = &mut devices[0];
        let (b, c) = (first.fork(), first.fork());
        devices.extend([b, c]);
        let mut expected: BTreeMap<(usize, usize), String> = BTreeMap::new();
        for step in 0..60 {
            let who = rng.below(3);
            let which = rng.below(ids.len());
            let id = &ids[which];
            match rng.below(4) {
                0 => {
                    let other = (who + 1 + rng.below(2)) % 3;
                    let (low, high) = (who.min(other), who.max(other));
                    let (left, right) = devices.split_at_mut(high);
                    sync_by_messages(&mut left[low], &mut right[0]);
                }
                1 if rng.chance(30) => {
                    let bytes = devices[who].save();
                    devices[who] = TaskDoc::load(&bytes).unwrap();
                }
                _ => {
                    let value = match who {
                        0 => format!("title {step}"),
                        1 => format!("text {step}"),
                        _ => rng.date(30).to_string(),
                    };
                    let mut change = Change::default();
                    match who {
                        0 => change.title = Some(&value),
                        1 => change.description = Some(&value),
                        _ => change.start = Some(&value),
                    }
                    devices[who].update_task(id, &change).unwrap();
                    expected.insert((which, who), value);
                }
            }
        }
        converge(&mut devices, seed);
        for ((which, field), value) in expected {
            let task = devices[0].item_by_id(&ids[which]).unwrap();
            let found = match field {
                0 => task.title,
                1 => task.description.unwrap_or_default(),
                _ => task.when.unwrap().display(),
            };
            assert_eq!(found, value, "seed {seed}, field {field}");
        }
    }
}

/// Everybody syncs with everybody until nothing is new.
fn converge(devices: &mut [TaskDoc], seed: u64) {
    for _ in 0..3 {
        for low in 0..devices.len() {
            for high in low + 1..devices.len() {
                let (left, right) = devices.split_at_mut(high);
                sync_by_messages(&mut left[low], &mut right[0]);
            }
        }
    }
    let heads: Vec<_> = devices.iter_mut().map(TaskDoc::heads).collect();
    assert!(heads.windows(2).all(|w| w[0] == w[1]), "seed {seed}");
}

/// Everything a device shows, to compare two of them.
fn everything(doc: &mut TaskDoc) -> String {
    let notes: Vec<_> = doc
        .notes(false)
        .into_iter()
        .chain(doc.notes(true))
        .map(|n| doc.note(&n.id).unwrap())
        .collect();
    format!(
        "{:#?}",
        (
            doc.tasks(),
            doc.events(),
            doc.trashed(),
            doc.presets(),
            doc.imports(),
            notes,
            events(doc, "2027-02-01", "2027-08-01"),
            tasks(doc, "2027-02-01", "2027-08-01"),
            doc.agenda(date("2027-03-10")),
        )
    )
}

const RULES: &[&str] = &[
    "",
    "FREQ=DAILY",
    "FREQ=WEEKLY",
    "FREQ=WEEKLY;BYDAY=MO,TH",
    "FREQ=WEEKLY;INTERVAL=2;COUNT=9",
    "FREQ=MONTHLY",
    "FREQ=DAILY;UNTIL=20270420",
];

/// Anything a user can do, on any device, in any order. Whatever comes of it
/// must be the same everywhere, also after a restart, and never crash.
#[test]
fn a12_devices_agree_after_any_random_use() {
    let seeds = std::env::var("BREAK_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    for seed in 0..seeds {
        random_use(seed);
    }
}

fn random_use(seed: u64) {
    let mut rng = Rng::new(seed + 1000);
    let mut devices: Vec<TaskDoc> = (0..3).map(|_| TaskDoc::new()).collect();
    for step in 0..80 {
        let who = rng.below(3);
        if rng.chance(12) {
            let other = (who + 1 + rng.below(2)) % 3;
            let (low, high) = (who.min(other), who.max(other));
            let (left, right) = devices.split_at_mut(high);
            sync_by_messages(&mut left[low], &mut right[0]);
            continue;
        }
        let doc = &mut devices[who];
        let title = format!("s{step}");
        let day = rng.date(60);
        let timed = format!("{day}T{:02}:30", rng.below(24));
        let whole = day.to_string();
        let start = if rng.chance(50) { &timed } else { &whole };
        let rule = *rng.pick(RULES);
        let mut ids: Vec<String> = doc.tasks().into_iter().map(|t| t.id).collect();
        ids.extend(doc.events().into_iter().map(|e| e.id));
        ids.extend(doc.trashed().into_iter().map(|t| t.item.id));
        let any = if ids.is_empty() {
            String::new()
        } else {
            rng.pick(&ids).clone()
        };
        let shown = [
            tasks(doc, "2027-03-01", "2027-05-01"),
            events(doc, "2027-03-01", "2027-05-01"),
        ]
        .concat();
        let dated: Vec<&Item> = shown.iter().filter(|i| i.date.is_some()).collect();
        let change = Change {
            title: rng.chance(50).then_some(&*title),
            start: rng.chance(50).then_some(&**start),
            tz: rng.chance(20).then_some("America/New_York"),
            description: rng.chance(30).then_some("text"),
            color: rng.chance(20).then_some("#123456"),
            ..Default::default()
        };
        // Refusals are fine here: what matters is that all devices agree.
        match rng.below(16) {
            0 | 1 => {
                task(doc, &title, start, Some(rule).filter(|r| !r.is_empty()));
            }
            2 | 3 => {
                event(
                    doc,
                    &title,
                    when(start),
                    Some(rule).filter(|r| !r.is_empty()),
                );
            }
            4 => drop(doc.update_task(&any, &change)),
            5 => drop(doc.update_event(&any, &change)),
            6 => drop(doc.set_repeat(&any, Some(day), rule)),
            7 => drop(doc.trash(&any)),
            8 => drop(doc.untrash(&any)),
            9 => drop(doc.purge(&any)),
            10 => drop(doc.set_done(&any, rng.chance(70))),
            11..=13 if !dated.is_empty() => {
                let item = rng.pick(&dated);
                let on = date(item.date.as_ref().unwrap());
                match rng.below(4) {
                    0 => drop(doc.set_cancelled(&item.id, on, rng.chance(80))),
                    1 => drop(doc.edit_occurrence(&item.id, on, &change)),
                    2 => drop(doc.set_occurrence_done(&item.id, on, rng.chance(80))),
                    _ => drop(doc.reset_occurrence(&item.id, on)),
                }
            }
            14 => {
                import(
                    doc,
                    "School",
                    &calendar(&vevent(&format!(
                        "UID:{}\r\nSUMMARY:{title}\r\nDTSTART;VALUE=DATE:20270310",
                        rng.below(5)
                    ))),
                );
            }
            _ => {
                let bytes = doc.save();
                let mut again = TaskDoc::load(&bytes).unwrap();
                assert_eq!(everything(doc), everything(&mut again), "seed {seed}");
                *doc = again;
            }
        }
    }
    converge(&mut devices, seed);
    let shown: Vec<String> = devices.iter_mut().map(everything).collect();
    assert!(shown[0] == shown[1], "seed {seed}: 0 and 1 differ");
    assert!(shown[1] == shown[2], "seed {seed}: 1 and 2 differ");
}

/// One weekly task, split, ticked and cancelled on three devices in any order:
/// every date stays listed once, and no tick or cancel is lost.
#[test]
fn a8_random_splits_lose_and_double_nothing() {
    for seed in 0..200 {
        let mut rng = Rng::new(seed + 7000);
        let mut first = TaskDoc::new();
        task(&mut first, "Vocabulary", "2027-03-01", WEEKLY);
        let (b, c) = (first.fork(), first.fork());
        let mut devices = vec![first, b, c];
        let (mut ticked, mut cancelled) = (BTreeSet::new(), BTreeSet::new());
        for _ in 0..40 {
            let who = rng.below(3);
            if rng.chance(20) {
                let other = (who + 1 + rng.below(2)) % 3;
                let (low, high) = (who.min(other), who.max(other));
                let (left, right) = devices.split_at_mut(high);
                sync_by_messages(&mut left[low], &mut right[0]);
                continue;
            }
            let doc = &mut devices[who];
            let shown = tasks(doc, "2027-03-01", "2027-04-30");
            if shown.is_empty() {
                continue;
            }
            let item = rng.pick(&shown).clone();
            let on = date(item.date.as_deref().unwrap());
            match rng.below(3) {
                0 => {
                    // Both give every Monday, and differ, so that it is a change.
                    let rule = match item.rrule.as_deref() {
                        Some("FREQ=WEEKLY") => "FREQ=WEEKLY;INTERVAL=1",
                        _ => "FREQ=WEEKLY",
                    };
                    doc.set_repeat(&item.id, Some(on), rule).unwrap();
                }
                1 => {
                    doc.set_occurrence_done(&item.id, on, true).unwrap();
                    ticked.insert(on.to_string());
                }
                _ => {
                    doc.set_cancelled(&item.id, on, true).unwrap();
                    cancelled.insert(on.to_string());
                }
            }
        }
        converge(&mut devices, seed);
        let shown = tasks(&devices[0], "2027-03-01", "2027-04-30");
        let found: Vec<String> = shown.iter().filter_map(|i| i.date.clone()).collect();
        let expected: Vec<String> = (0..9)
            .map(|week| {
                date("2027-03-01")
                    .saturating_add((week * 7).days())
                    .to_string()
            })
            .filter(|day| !cancelled.contains(day))
            .collect();
        assert_eq!(found, expected, "seed {seed}");
        for item in shown {
            let day = item.date.unwrap();
            assert_eq!(item.done, ticked.contains(&day), "seed {seed}, {day}");
        }
    }
}

/// A part that is deleted takes its dates along.
#[test]
fn a9_deleting_the_later_part_does_not_bring_its_dates_back() {
    let mut a = TaskDoc::new();
    let id = event(&mut a, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let mut b = a.fork();
    split_at(&mut a, &id, "2027-03-08", "FREQ=WEEKLY;COUNT=2");
    let later = split_at(&mut b, &id, "2027-03-22", "FREQ=WEEKLY;COUNT=2");
    merge(&mut a, &mut b);
    a.trash(&later).unwrap();
    assert_eq!(
        starts(&events(&a, "2027-03-01", "2027-04-30")),
        ["2027-03-01T15:00", "2027-03-08T15:00", "2027-03-15T15:00"]
    );
    a.purge(&later).unwrap();
    assert_eq!(starts(&events(&a, "2027-03-01", "2027-04-30")).len(), 3);
}

/// Deleted, split again at the same date, then restored: two series from that
/// date, each complete.
#[test]
fn a9_restoring_a_part_that_was_replaced_breaks_nothing() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Chess", when("2027-03-01T15:00"), WEEKLY);
    let first = split_at(&mut doc, &id, "2027-03-15", "FREQ=WEEKLY;COUNT=3");
    doc.trash(&first).unwrap();
    doc.set_repeat(&id, None, "FREQ=WEEKLY").unwrap();
    let second = split_at(&mut doc, &id, "2027-03-15", "FREQ=WEEKLY;COUNT=2");
    assert_ne!(first, second);
    doc.untrash(&first).unwrap();
    assert_eq!(
        starts(&events(&doc, "2027-03-01", "2027-03-31")),
        [
            "2027-03-01T15:00",
            "2027-03-08T15:00",
            "2027-03-15T15:00",
            "2027-03-15T15:00",
            "2027-03-22T15:00",
            "2027-03-22T15:00",
            "2027-03-29T15:00"
        ]
    );
}
