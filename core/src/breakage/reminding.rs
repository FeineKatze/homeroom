//! When reminders ring. `ui/src/breakage.test.ts` has the same table.

use jiff::tz::TimeZone;

use super::*;
use crate::{
    Device,
    reminders::{Alarm, AlarmSink, Planner, remind_at, upcoming_items},
    time,
};

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap()
}

/// When it rings on a device in `there`, as a clock on its wall shows it.
fn rings(start: &str, remind: Option<&str>, there: &str) -> String {
    let at = remind_at(&when(start), remind, &zone(there)).unwrap();
    let local = Timestamp::from_millisecond(at)
        .unwrap()
        .to_zoned_datetime(zone(there))
        .datetime();
    local.strftime("%Y-%m-%dT%H:%M").to_string()
}

#[test]
fn d19_when_reminders_ring() {
    for (start, remind, expected) in [
        ("2027-02-10T10:00", None, "2027-02-10T09:45"),
        ("2027-02-10", None, "2027-02-10T08:00"),
        ("2027-02-10T10:00", Some("0"), "2027-02-10T10:00"),
        ("2027-02-10T10:00", Some("1440"), "2027-02-09T10:00"),
        ("2027-02-10", Some("960"), "2027-02-09T08:00"),
        ("2027-02-10", Some("d0@18:00"), "2027-02-10T18:00"),
        ("2027-02-10T10:00", Some("d3@07:30"), "2027-02-07T07:30"),
        ("2027-03-29", Some("d1@18:00"), "2027-03-28T18:00"),
        ("2027-02-10T10:00", Some("60+start"), "2027-02-10T09:00"),
    ] {
        assert_eq!(rings(start, remind, BERLIN), expected, "{start} {remind:?}");
    }
}

#[test]
#[ignore = "known failure D13: counted as 8 hours after midnight"]
fn d13_whole_days_ring_at_8_also_when_the_clock_changes() {
    for day in ["2027-03-28", "2027-10-31"] {
        assert_eq!(rings(day, None, BERLIN), format!("{day}T08:00"));
    }
}

/// "1 day before" for a whole day is 08:00 the day before (stored as 960 minutes).
#[test]
fn d14_a_day_before_a_whole_day_is_8_also_when_the_clock_changes() {
    assert_eq!(rings("2027-03-29", Some("960"), BERLIN), "2027-03-28T08:00");
    assert_eq!(rings("2027-11-01", Some("960"), BERLIN), "2027-10-31T08:00");
}

#[test]
#[ignore = "known failure D14: a day is counted as 1440 minutes"]
fn d14_a_day_before_is_the_same_time_of_day_also_when_the_clock_changes() {
    assert_eq!(
        rings("2027-03-28T10:00", Some("1440"), BERLIN),
        "2027-03-27T10:00"
    );
}

/// A date stays the same date when travelling; so should 08:00 stay 08:00.
#[test]
#[ignore = "known failure D13: midnight of the entry's own zone"]
fn d13_whole_days_ring_at_8_on_a_device_that_travels() {
    for there in ["America/New_York", "Asia/Tokyo"] {
        assert_eq!(
            rings("2027-02-10", None, there),
            "2027-02-10T08:00",
            "{there}"
        );
    }
}

#[derive(Default)]
struct Clock {
    set: Vec<Alarm>,
    shown: Vec<String>,
}

impl AlarmSink for Clock {
    fn set(&mut self, alarms: &[Alarm]) -> anyhow::Result<()> {
        for alarm in alarms {
            self.set.retain(|a| a.id != alarm.id);
            self.set.push(alarm.clone());
        }
        Ok(())
    }
    fn cancel(&mut self, ids: &[i32]) -> anyhow::Result<()> {
        self.set.retain(|a| !ids.contains(&a.id));
        Ok(())
    }
    fn show(&mut self, alarm: &Alarm) -> anyhow::Result<()> {
        self.shown.push(alarm.title.clone());
        Ok(())
    }
}

fn plan(planner: &mut Planner, doc: &TaskDoc, now: &str, there: &str, clock: &mut Clock) {
    let mut items = tasks(doc, "2027-02-01", "2027-03-31");
    items.extend(events(doc, "2027-02-01", "2027-03-31"));
    let now = When::parse(now, Some(there)).unwrap().utc_ms;
    planner
        .sync(&items, now, &zone(there), &|_| String::new(), clock)
        .unwrap();
}

#[test]
#[ignore = "known failure D15: the day ends in the entry's own zone"]
fn d15_an_evening_reminder_rings_on_a_device_far_to_the_west() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Pack", when("2027-02-10"), None);
    doc.set_reminder(&id, "d0@20:00").unwrap();
    let mut clock = Clock::default();
    let mut planner = Planner::new(Default::default());
    plan(
        &mut planner,
        &doc,
        "2027-02-10T09:00",
        "America/Los_Angeles",
        &mut clock,
    );
    let alarm = &clock.set[0];
    assert!(
        alarm.at < alarm.until,
        "it is over before it rings: {alarm:?}"
    );
}

#[test]
fn d15_whole_day_reminders_move_along_when_travelling() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Pack", when("2027-02-20"), None);
    doc.set_reminder(&id, "d1@18:00").unwrap();
    let mut clock = Clock::default();
    let mut planner = Planner::new(Default::default());
    plan(&mut planner, &doc, "2027-02-10T09:00", BERLIN, &mut clock);
    plan(
        &mut planner,
        &doc,
        "2027-02-10T09:00",
        "America/New_York",
        &mut clock,
    );
    let expected = When::parse("2027-02-19T18:00", Some("America/New_York")).unwrap();
    assert_eq!((clock.set.len(), clock.set[0].at), (1, expected.utc_ms));
}

#[test]
fn d16_what_is_done_deleted_or_cancelled_does_not_ring() {
    let mut doc = TaskDoc::new();
    let one = task(&mut doc, "Done", "2027-02-20T10:00", None);
    let two = event(&mut doc, "Deleted", when("2027-02-20T11:00"), None);
    let three = event(
        &mut doc,
        "Cancelled",
        when("2027-02-20T12:00"),
        Some("FREQ=DAILY;COUNT=1"),
    );
    let four = task(
        &mut doc,
        "Ticked",
        "2027-02-20T13:00",
        Some("FREQ=DAILY;COUNT=1"),
    );
    for id in [&one, &two, &three, &four] {
        doc.set_reminder(id, "30+start").unwrap();
    }
    let mut clock = Clock::default();
    let mut planner = Planner::new(Default::default());
    plan(&mut planner, &doc, "2027-02-10T09:00", BERLIN, &mut clock);
    assert_eq!(clock.set.len(), 8);
    doc.set_done(&one, true).unwrap();
    doc.trash(&two).unwrap();
    doc.set_cancelled(&three, date("2027-02-20"), true).unwrap();
    doc.set_occurrence_done(&four, date("2027-02-20"), true)
        .unwrap();
    plan(&mut planner, &doc, "2027-02-10T09:01", BERLIN, &mut clock);
    assert_eq!(clock.set, []);
    // Bringing them back sets them again.
    doc.set_done(&one, false).unwrap();
    doc.untrash(&two).unwrap();
    plan(&mut planner, &doc, "2027-02-10T09:02", BERLIN, &mut clock);
    assert_eq!(clock.set.len(), 4);
}

#[test]
fn d16_moving_an_entry_moves_its_alarm() {
    let mut doc = TaskDoc::new();
    let id = event(&mut doc, "Play", when("2027-02-20T10:00"), None);
    let mut clock = Clock::default();
    let mut planner = Planner::new(Default::default());
    plan(&mut planner, &doc, "2027-02-10T09:00", BERLIN, &mut clock);
    let change = crate::Change {
        start: Some("2027-02-21T10:00"),
        ..Default::default()
    };
    doc.update_event(&id, &change).unwrap();
    plan(&mut planner, &doc, "2027-02-10T09:01", BERLIN, &mut clock);
    assert_eq!(clock.set.len(), 1);
    assert_eq!(clock.set[0].at, when("2027-02-21T09:45").utc_ms);
}

/// Random edits, and the clock going on: what is set is always exactly what is
/// still to come, and nothing is said twice.
#[test]
fn d16_the_alarms_always_match_the_entries() {
    for seed in 0..40 {
        let mut rng = Rng::new(seed + 300);
        let mut doc = TaskDoc::new();
        let mut clock = Clock::default();
        let mut planner = Planner::new(Default::default());
        let mut now = when("2027-02-10T00:00").utc_ms;
        let mut ids = Vec::new();
        for step in 0..40 {
            now += rng.below(6 * 3_600_000) as i64;
            let start = format!("2027-02-{:02}T{:02}:00", 10 + rng.below(18), rng.below(24));
            match rng.below(5) {
                0 | 1 => {
                    let id = task(&mut doc, &format!("t{step}"), &start, None);
                    doc.set_reminder(&id, rng.pick(&["", "off", "0", "60+start", "d1@18:00"]))
                        .unwrap();
                    ids.push(id);
                }
                2 if !ids.is_empty() => {
                    let done = rng.chance(60);
                    doc.set_done(rng.pick(&ids), done).unwrap();
                }
                3 if !ids.is_empty() => {
                    let change = crate::Change {
                        start: Some(&start),
                        ..Default::default()
                    };
                    doc.update_task(rng.pick(&ids), &change).unwrap();
                }
                // A new start of the app.
                _ => planner = Planner::new(planner.state().clone()),
            }
            let items = tasks(&doc, "2027-02-01", "2027-03-31");
            planner
                .sync(&items, now, &zone(BERLIN), &|_| String::new(), &mut clock)
                .unwrap();
            clock.set.retain(|a| a.at > now);
            let mut expected: Vec<i64> = Vec::new();
            for item in items.iter().filter(|i| !i.done) {
                let start = item.when.as_ref().unwrap();
                let remind = item.remind.as_deref();
                let at = remind_at(start, remind, &zone(BERLIN));
                expected.extend(at);
                if remind == Some("60+start") {
                    expected.push(start.utc_ms);
                }
            }
            expected.retain(|at| *at > now);
            expected.sort();
            let mut set: Vec<i64> = clock.set.iter().map(|a| a.at).collect();
            set.sort();
            assert_eq!(set, expected, "seed {seed}, step {step}");
        }
    }
}

/// An alarm of an imported calendar may be a year ahead.
#[test]
#[ignore = "known failure D17: only entries of the next 60 days are looked at"]
fn d17_a_reminder_long_before_is_planned_in_time() {
    let dir = tempfile::TempDir::new().unwrap();
    let device = Device::open(dir.path(), "x").unwrap();
    let day = date(&time::today()).saturating_add(90.days());
    let event = device
        .add_event(NewEvent {
            title: "Register for the exam",
            start: When::parse(&format!("{day}T10:00"), None).unwrap(),
            end: None,
            rrule: None,
            color: None,
            description: None,
            preset: None,
        })
        .unwrap();
    // It should ring in five days.
    device
        .set_reminder(&event.id, &(85 * 24 * 60).to_string())
        .unwrap();
    assert_eq!(upcoming_items(&device).unwrap().len(), 1);
}
