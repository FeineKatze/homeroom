//! Tests from `docs/testing/break-list.md`: how apps like this one break. The
//! number in front of each test's name is its line there.
//!
//! A test that shows a real failure stays, marked ignored with the reason, and
//! is described in `docs/testing/findings.md`. Run those with
//!
//! ```sh
//! cargo test -p schoolsync-core breakage -- --ignored
//! ```

use automerge::sync;
use jiff::{Timestamp, ToSpan, civil::Date};

use crate::{
    Item, NewEvent, NewTask, PageRequest, TaskStatus, When,
    doc::{ImportOptions, TaskDoc},
    ics,
    query::DateRange,
};

mod calendars;
mod hostile;
mod merging;
mod reminding;
mod rules;
mod storage;
mod timetable;

const BERLIN: &str = "Europe/Berlin";

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// In Berlin.
fn when(local: &str) -> When {
    When::parse(local, Some(BERLIN)).unwrap()
}

fn page() -> PageRequest {
    PageRequest {
        offset: 0,
        limit: 500,
    }
}

fn task(doc: &mut TaskDoc, title: &str, due: &str, rule: Option<&str>) -> String {
    let new = NewTask {
        title,
        due: (!due.is_empty()).then(|| when(due)),
        rrule: rule,
        ..Default::default()
    };
    doc.add(new).unwrap().id
}

fn event(doc: &mut TaskDoc, title: &str, start: When, rule: Option<&str>) -> String {
    let new = NewEvent {
        title,
        start,
        end: None,
        rrule: rule,
        color: None,
        description: None,
        preset: None,
    };
    doc.add_event(new).unwrap().id
}

fn events(doc: &TaskDoc, from: &str, to: &str) -> Vec<Item> {
    let range = DateRange {
        from: date(from),
        to: date(to),
    };
    doc.list_events(range, page()).unwrap().items
}

fn tasks(doc: &TaskDoc, from: &str, to: &str) -> Vec<Item> {
    let range = DateRange {
        from: date(from),
        to: date(to),
    };
    doc.list_tasks(date(from), Some(range), TaskStatus::All, page())
        .unwrap()
        .items
}

/// The wall-clock starts, in each item's own zone.
fn starts(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|i| i.when.as_ref().unwrap().local())
        .collect()
}

/// Two documents exchange everything, both ways.
fn merge(a: &mut TaskDoc, b: &mut TaskDoc) {
    a.merge(b).unwrap();
    b.merge(a).unwrap();
}

/// The same, by the messages that devices send.
fn sync_by_messages(a: &mut TaskDoc, b: &mut TaskDoc) {
    let (mut to_b, mut to_a) = (sync::State::new(), sync::State::new());
    for _ in 0..1000 {
        let from_a = a.generate_sync_message(&mut to_b);
        if let Some(m) = &from_a {
            b.receive_sync_message(&mut to_a, m).unwrap();
        }
        let from_b = b.generate_sync_message(&mut to_a);
        if let Some(m) = &from_b {
            a.receive_sync_message(&mut to_b, m).unwrap();
        }
        if from_a.is_none() && from_b.is_none() {
            return;
        }
    }
    panic!("the sync does not come to an end");
}

fn calendar(body: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{body}END:VCALENDAR\r\n")
}

fn vevent(lines: &str) -> String {
    format!("BEGIN:VEVENT\r\n{lines}\r\nEND:VEVENT\r\n")
}

fn now() -> Timestamp {
    "2027-03-01T12:00:00Z".parse().unwrap()
}

fn read_in(text: &str, zone: &str) -> ics::Preview {
    ics::read(text, zone, now()).unwrap()
}

fn read(text: &str) -> ics::Preview {
    read_in(text, BERLIN)
}

fn import(doc: &mut TaskDoc, name: &str, text: &str) -> crate::doc::Imported {
    let options = ImportOptions {
        include_past: true,
        group: true,
        ..Default::default()
    };
    doc.import(name, &read(text).entries, &options).unwrap()
}

/// Random numbers that are the same on every run.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    /// A date within `days` from 2027-03-01, on either side of a clock change.
    fn date(&mut self, days: usize) -> Date {
        date("2027-03-01").saturating_add((self.below(days) as i64).days())
    }
}
