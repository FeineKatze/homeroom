//! How the document holds up after years of use. Slow, so not run by default:
//!
//! ```sh
//! cargo test --release -p schoolsync-core large -- --ignored --nocapture
//! ```

use std::time::{Duration, Instant};

use automerge::sync;
use jiff::{ToSpan, civil::Date};

use crate::{
    Change, Device, NewEvent, NewTask, When, doc::TaskDoc, secrets::MemoryStore, store::DOC_FILE,
};

/// The largest message the protocol accepts (`wire.rs`).
const MAX_FRAME: usize = 16 * 1024 * 1024;

const SCHOOL_WEEKS: i32 = 40;
const TASKS_PER_WEEK: i32 = 15;
const EVENTS_PER_WEEK: i32 = 5;
const LESSONS: i32 = 30;
const HABITS: i32 = 3;

fn when(date: Date, time: &str) -> When {
    let local = if time.is_empty() {
        date.to_string()
    } else {
        format!("{date}T{time}")
    };
    When::parse(&local, Some("Europe/Berlin")).unwrap()
}

/// Timetable, homework, appointments and habits, entered and ticked off one
/// change at a time as a person would.
fn years_of_school(years: i32) -> TaskDoc {
    let mut doc = TaskDoc::new();
    for year in 0..years {
        let first = jiff::civil::date(2027 + year as i16, 1, 4);
        let day = |week: i32, weekday: i32| first.saturating_add((week * 7 + weekday).days());

        for lesson in 0..LESSONS {
            let start = day(0, lesson % 5);
            let time = format!("{:02}:00", 8 + lesson / 5);
            let series = doc
                .add_event(NewEvent {
                    color: None,
                    preset: None,
                    description: None,
                    title: &format!("Lesson {lesson} in room {}", 100 + lesson),
                    start: when(start, &time),
                    end: None,
                    rrule: Some(&format!("FREQ=WEEKLY;COUNT={SCHOOL_WEEKS}")),
                })
                .unwrap();
            // Cancelled or moved now and then.
            for week in (3..SCHOOL_WEEKS).step_by(5) {
                let date = day(week, lesson % 5);
                if week % 2 == 0 {
                    doc.set_cancelled(&series.id, date, true).unwrap();
                } else {
                    let renamed = Change {
                        title: Some("Moved to the other building"),
                        ..Change::default()
                    };
                    doc.edit_occurrence(&series.id, date, &renamed).unwrap();
                }
            }
        }

        for habit in 0..HABITS {
            let series = doc
                .add(NewTask {
                    color: None,
                    preset: None,
                    description: None,
                    title: &format!("Practise vocabulary, list {habit}"),
                    due: Some(when(first, "")),
                    rrule: Some("FREQ=DAILY;COUNT=280"),
                })
                .unwrap();
            for n in 0..SCHOOL_WEEKS * 7 {
                doc.set_occurrence_done(&series.id, day(0, n), true)
                    .unwrap();
            }
        }

        for week in 0..SCHOOL_WEEKS {
            for n in 0..TASKS_PER_WEEK {
                let task = doc
                    .add(NewTask {
                        color: None,
                        preset: None,
                        description: None,
                        title: &format!("Homework {year}-{week}-{n}: read pages and answer"),
                        due: Some(when(day(week, n % 5), "")),
                        rrule: None,
                    })
                    .unwrap();
                if n % 4 == 0 {
                    let corrected = Change {
                        title: Some("Homework, corrected title"),
                        ..Change::default()
                    };
                    doc.update_task(&task.id, &corrected).unwrap();
                }
                doc.set_done(&task.id, true).unwrap();
            }
            for n in 0..EVENTS_PER_WEEK {
                doc.add_event(NewEvent {
                    color: None,
                    preset: None,
                    description: None,
                    title: &format!("Appointment {year}-{week}-{n}"),
                    start: when(day(week, n), "15:00"),
                    end: Some(when(day(week, n), "16:00")),
                    rrule: None,
                })
                .unwrap();
            }
        }
    }
    doc
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let value = f();
    (value, start.elapsed())
}

/// Sync an empty device from `full`; returns the bytes sent and the largest
/// single message.
fn first_sync(full: &mut TaskDoc) -> (usize, usize) {
    let mut empty = TaskDoc::new();
    let (mut to_empty, mut to_full) = (sync::State::new(), sync::State::new());
    let (mut total, mut largest) = (0, 0);
    loop {
        let out = full.generate_sync_message(&mut to_empty);
        if let Some(message) = &out {
            total += message.len();
            largest = largest.max(message.len());
            empty.receive_sync_message(&mut to_full, message).unwrap();
        }
        let back = empty.generate_sync_message(&mut to_full);
        if let Some(message) = &back {
            full.receive_sync_message(&mut to_empty, message).unwrap();
        }
        if out.is_none() && back.is_none() {
            break;
        }
    }
    assert_eq!(empty.heads(), full.heads());
    (total, largest)
}

#[test]
#[ignore = "takes a while; run with --release"]
fn years_of_data_stay_usable() {
    println!(
        "years | tasks | events | file | save | load | list | one edit | first sync | largest message"
    );
    for years in [1, 3, 5] {
        let mut doc = years_of_school(years);
        let (tasks, events) = (doc.tasks().len(), doc.events().len());
        let (bytes, save) = timed(|| doc.save());
        let (loaded, load) = timed(|| TaskDoc::load(&bytes).unwrap());
        assert_eq!(loaded.tasks().len(), tasks);
        let today = jiff::civil::date(2027 + years as i16 - 1, 6, 1);
        let (_, list) = timed(|| doc.agenda(today));
        let (sent, largest) = first_sync(&mut doc);

        // A real edit: change, encrypt and write the whole document.
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join(DOC_FILE), &bytes).unwrap();
        let store = std::sync::Arc::new(MemoryStore::default());
        let device = Device::open_with(dir.path(), "x", Some(store)).unwrap();
        let (_, edit) = timed(|| {
            device
                .add_task(NewTask {
                    title: "one more",
                    ..NewTask::default()
                })
                .unwrap()
        });
        let file = std::fs::metadata(dir.path().join(DOC_FILE)).unwrap().len();

        println!(
            "{years} | {tasks} | {events} | {} KiB | {save:.0?} | {load:.0?} | {list:.0?} | \
             {edit:.0?} | {} KiB | {} KiB",
            file / 1024,
            sent / 1024,
            largest / 1024
        );
        assert!(
            largest < MAX_FRAME,
            "a first sync would not fit in one message"
        );
    }
}
