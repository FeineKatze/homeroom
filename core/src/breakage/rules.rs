//! Repeat rules and dates.

use std::{sync::mpsc, time::Duration};

use jiff::civil::Weekday;

use super::*;
use crate::{Change, recur, time::check_rrule};

fn days(start: &str, rule: &str, from: &str, to: &str) -> Vec<String> {
    recur::occurrences(&when(start), rule, date(from), date(to))
        .unwrap()
        .into_iter()
        .map(|(d, _)| d.to_string())
        .collect()
}

/// Fails instead of hanging for ever.
fn within<T: Send + 'static>(name: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, wait) = mpsc::channel();
    std::thread::spawn(move || done.send(f()));
    match wait.recv_timeout(Duration::from_secs(5)) {
        Ok(result) => result,
        Err(e) => panic!("{name}: {e}"),
    }
}

#[test]
#[ignore = "known failure D1: rules are checked against a start in 2027"]
fn d1_a_rule_may_end_before_2027() {
    check_rrule("FREQ=WEEKLY;UNTIL=20261231").unwrap();
    check_rrule("FREQ=WEEKLY;UNTIL=20260630T220000Z").unwrap();
}

#[test]
#[ignore = "known failure D1: rules are checked against a start in 2027"]
fn d1_a_series_of_this_year_can_be_added_and_split() {
    let mut doc = TaskDoc::new();
    let id = event(
        &mut doc,
        "Chess",
        when("2026-12-01T15:00"),
        Some("FREQ=WEEKLY"),
    );
    let rule = "FREQ=WEEKLY;INTERVAL=2;UNTIL=20261231";
    doc.set_repeat(&id, Some(date("2026-12-08")), rule).unwrap();
    assert_eq!(
        starts(&events(&doc, "2026-12-01", "2027-01-31")),
        ["2026-12-01T15:00", "2026-12-08T15:00", "2026-12-22T15:00"]
    );
}

#[test]
fn d3_every_weekday_leaves_the_weekend_out() {
    let rule = "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR";
    let found = days("2027-03-01T08:00", rule, "2027-03-01", "2027-03-14");
    assert_eq!(found.len(), 10);
    assert!(!found.contains(&"2027-03-06".into()));
}

#[test]
fn d7_the_last_date_of_a_series_is_there_in_every_zone() {
    for zone in [
        "America/Los_Angeles",
        "UTC",
        BERLIN,
        "Asia/Tokyo",
        "Pacific/Kiritimati",
    ] {
        for time in ["00:00", "00:30", "12:00", "23:30"] {
            let start = When::parse(&format!("2027-03-01T{time}"), Some(zone)).unwrap();
            let last = When::parse(&format!("2027-03-15T{time}"), Some(zone)).unwrap();
            let until = Timestamp::from_millisecond(last.utc_ms)
                .unwrap()
                .strftime("%Y%m%dT%H%M%SZ")
                .to_string();
            let rule = format!("FREQ=WEEKLY;UNTIL={until}");
            let found =
                recur::occurrences(&start, &rule, date("2027-03-01"), date("2027-04-30")).unwrap();
            assert_eq!(found.len(), 3, "{zone} {time}");
            assert_eq!(found[2].1, last, "{zone} {time}");
        }
    }
}

#[test]
fn d8_clock_changes_do_not_move_a_series() {
    let mut doc = TaskDoc::new();
    for time in ["00:00", "02:30", "09:00", "23:59"] {
        event(
            &mut doc,
            time,
            when(&format!("2027-01-04T{time}")),
            Some("FREQ=DAILY"),
        );
    }
    for day in [
        "2027-03-27",
        "2027-03-29",
        "2027-10-30",
        "2027-10-31",
        "2027-11-01",
    ] {
        let found = starts(&events(&doc, day, day));
        let expected: Vec<String> = ["00:00", "02:30", "09:00", "23:59"]
            .iter()
            .map(|t| format!("{day}T{t}"))
            .collect();
        assert_eq!(found, expected);
    }
    // 02:30 does not exist on this day, but the entry is still there.
    assert_eq!(events(&doc, "2027-03-28", "2027-03-28").len(), 4);
}

/// The same as a plain count over the calendar.
#[test]
fn random_rules_give_the_dates_a_calendar_gives() {
    const NAMES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let mut rng = Rng::new(77);
    for _ in 0..400 {
        let start = rng.date(300);
        let interval = 1 + rng.below(4) as i64;
        let weekly = rng.chance(60);
        let mut chosen: Vec<usize> = (0..7).filter(|_| rng.chance(35)).collect();
        let first = start.weekday().to_monday_zero_offset() as usize;
        if chosen.is_empty() || !weekly {
            chosen = vec![first];
        }
        let count = rng.chance(40).then(|| 1 + rng.below(12));
        let until = (count.is_none() && rng.chance(60))
            .then(|| start.saturating_add((rng.below(150) as i64).days()));

        let mut rule = format!(
            "FREQ={};INTERVAL={interval}",
            if weekly { "WEEKLY" } else { "DAILY" }
        );
        if weekly {
            let names: Vec<&str> = chosen.iter().map(|d| NAMES[*d]).collect();
            rule += &format!(";BYDAY={}", names.join(","));
        }
        if let Some(count) = count {
            rule += &format!(";COUNT={count}");
        }
        if let Some(until) = until {
            rule += &format!(";UNTIL={}", until.strftime("%Y%m%d"));
        }

        let monday = start.saturating_sub((first as i64).days());
        let end = start.saturating_add(200.days());
        let mut expected = Vec::new();
        let mut day = start;
        while day <= end {
            let passed = i64::from(monday.until(day).unwrap().get_days());
            let fits = if weekly {
                passed / 7 % interval == 0
                    && chosen.contains(&(day.weekday().to_monday_zero_offset() as usize))
            } else {
                i64::from(start.until(day).unwrap().get_days()) % interval == 0
            };
            if fits && until.is_none_or(|u| day <= u) && count.is_none_or(|c| expected.len() < c) {
                expected.push(day.to_string());
            }
            day = day.saturating_add(1.days());
        }
        let found = days(
            &format!("{start}T08:15"),
            &rule,
            &start.to_string(),
            &end.to_string(),
        );
        assert_eq!(found, expected, "{start} {rule}");
    }
}

#[test]
fn a_monthly_series_on_the_31st_keeps_to_the_31st() {
    assert_eq!(
        days(
            "2027-01-31T08:00",
            "FREQ=MONTHLY",
            "2027-01-01",
            "2027-08-01"
        ),
        ["2027-01-31", "2027-03-31", "2027-05-31", "2027-07-31"]
    );
}

#[test]
fn c2_odd_rules_are_refused_or_come_to_an_end() {
    let rules = [
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=WEEKLY;INTERVAL=0;BYDAY=MO",
        "FREQ=DAILY;COUNT=0",
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
        "FREQ=MONTHLY;BYMONTH=2;BYMONTHDAY=31",
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29",
        "FREQ=YEARLY;INTERVAL=65000",
        "FREQ=DAILY;INTERVAL=99999999999",
        "FREQ=YEARLY;BYWEEKNO=60",
        "FREQ=DAILY;BYDAY=5MO",
        "FREQ=MONTHLY;BYSETPOS=300;BYDAY=MO",
        "FREQ=DAILY;UNTIL=00000000",
        "FREQ=DAILY;UNTIL=99999999T999999Z",
        "FREQ=DAILY;UNTIL=x",
        "FREQ=DAILY;UNTIL=20270401;COUNT=3",
        "FREQ=DAILY;FREQ=YEARLY",
        "FREQ=DAILY;WKST=XX",
    ];
    for rule in rules {
        within(rule, move || {
            let mut doc = TaskDoc::new();
            for all_day in [true, false] {
                let start = when(if all_day {
                    "2027-03-01"
                } else {
                    "2027-03-01T08:00"
                });
                let new = NewEvent {
                    title: "x",
                    start: start.clone(),
                    end: None,
                    rrule: Some(rule),
                    color: None,
                    description: None,
                    preset: None,
                };
                let _ = doc.add_event(new);
                let new = NewTask {
                    title: "x",
                    due: Some(start),
                    rrule: Some(rule),
                    ..Default::default()
                };
                let _ = doc.add(new);
            }
            events(&doc, "2027-01-01", "2030-01-01");
            tasks(&doc, "2027-01-01", "2030-01-01");
            doc.agenda(date("2027-03-10"));
        });
    }
}

/// A series nobody ever sees cannot be found to be deleted.
#[test]
#[ignore = "known failure D10: it is taken and then in no list"]
fn d10_a_series_without_a_single_date_is_refused_or_listed() {
    let mut unseen = Vec::new();
    for rule in [
        "FREQ=DAILY;UNTIL=20270201",
        "FREQ=DAILY;COUNT=0",
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
    ] {
        let mut doc = TaskDoc::new();
        let new = NewTask {
            title: "x",
            due: Some(when("2027-03-01")),
            rrule: Some(rule),
            ..Default::default()
        };
        if doc.add(new).is_ok() {
            let page = doc
                .list_tasks(date("2027-02-25"), None, TaskStatus::All, page())
                .unwrap();
            if page.items.is_empty() {
                unseen.push(rule);
            }
        }
    }
    assert_eq!(unseen, Vec::<&str>::new());
}

#[test]
fn d10_a_series_moved_past_its_end_is_refused_or_listed() {
    let mut doc = TaskDoc::new();
    let id = task(
        &mut doc,
        "Essay",
        "2027-03-01",
        Some("FREQ=WEEKLY;UNTIL=20270401"),
    );
    let change = Change {
        start: Some("2027-05-03"),
        ..Default::default()
    };
    if doc.update_task(&id, &change).is_ok() {
        let page = doc.list_tasks(date("2027-04-28"), None, TaskStatus::All, page());
        assert_eq!(page.unwrap().items.len(), 1);
    }
}

#[test]
#[ignore = "known failure D11: only 800 days ahead are looked at"]
fn d11_a_task_that_comes_rarely_is_listed() {
    let mut doc = TaskDoc::new();
    task(&mut doc, "Leap day", "2024-02-29", Some("FREQ=YEARLY"));
    task(
        &mut doc,
        "Passport",
        "2026-06-01",
        Some("FREQ=YEARLY;INTERVAL=5"),
    );
    let page = doc
        .list_tasks(date("2026-12-24"), None, TaskStatus::All, page())
        .unwrap();
    let titles: Vec<String> = page.items.into_iter().map(|i| i.title).collect();
    assert_eq!(titles, ["Leap day", "Passport"]);
}

/// Homework of a series that was left undone more than a week ago.
#[test]
#[ignore = "known failure D11: undone dates are listed for a week"]
fn d11_an_undone_task_of_an_ended_series_does_not_vanish() {
    let mut doc = TaskDoc::new();
    task(&mut doc, "Essay", "2027-03-01", Some("FREQ=WEEKLY;COUNT=2"));
    let page = doc
        .list_tasks(date("2027-03-20"), None, TaskStatus::All, page())
        .unwrap();
    assert!(!page.items.is_empty());
}

/// 05:00 today on this device, entered in a zone where that is yesterday.
#[test]
#[ignore = "known failure D12: the date in the entry's own zone counts"]
fn d12_an_event_of_today_is_in_todays_list_whatever_zone_it_was_made_in() {
    let mut doc = TaskDoc::new();
    let mut start = When::parse("2027-03-10T05:00", None).unwrap();
    start.tz = "Pacific/Pago_Pago".into();
    event(&mut doc, "Call home", start, None);
    assert_eq!(events(&doc, "2027-03-10", "2027-03-10").len(), 1);
}

#[test]
fn c3_far_away_dates_do_not_crash() {
    for day in [
        "0001-01-01",
        "-009999-01-02",
        "9999-12-31",
        "9999-12-31T23:59",
        "9999-12-30",
    ] {
        for zone in ["Pacific/Kiritimati", "Pacific/Pago_Pago", "UTC"] {
            let Ok(start) = When::parse(day, Some(zone)) else {
                continue;
            };
            let mut doc = TaskDoc::new();
            for rule in [None, Some("FREQ=DAILY"), Some("FREQ=YEARLY")] {
                let new = NewEvent {
                    title: "x",
                    start: start.clone(),
                    end: Some(start.clone()),
                    rrule: rule,
                    color: None,
                    description: None,
                    preset: None,
                };
                if let Ok(made) = doc.add_event(new) {
                    let change = Change {
                        start: Some("2027-03-01"),
                        ..Default::default()
                    };
                    let _ = doc.update_event(&made.id, &change);
                }
            }
            events(&doc, "2027-01-01", "2028-01-01");
            for id in doc.events().into_iter().map(|e| e.id) {
                let _ = doc.set_repeat(&id, Some(date("2027-05-01")), "FREQ=WEEKLY");
            }
            doc.agenda(date("2027-03-10"));
            assert_eq!(start.tz, zone);
        }
    }
    assert_eq!(date("2027-03-01").weekday(), Weekday::Monday);
}
