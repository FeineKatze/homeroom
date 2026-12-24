//! Calendar files: imported twice, on two devices, and written oddly.

use std::time::{Duration, Instant};

use super::*;
use crate::ics::Reason;

fn school_year() -> String {
    calendar(&format!(
        "X-WR-CALNAME:School\r\n{}{}{}",
        vevent("UID:trip@x\r\nSUMMARY:Trip\r\nDTSTART;VALUE=DATE:20270310"),
        vevent("UID:play@x\r\nSUMMARY:Play\r\nDTSTART;TZID=Europe/Berlin:20270312T190000"),
        vevent(
            "UID:chess@x\r\nSUMMARY:Chess\r\nDTSTART;TZID=Europe/Berlin:20270302T150000\r\n\
             RRULE:FREQ=WEEKLY;COUNT=4"
        ),
    ))
}

#[test]
fn a1_a_file_imported_twice_on_one_device_adds_nothing() {
    let mut doc = TaskDoc::new();
    assert_eq!(import(&mut doc, "School", &school_year()).added, 3);
    let again = import(&mut doc, "School", &school_year());
    assert_eq!((again.added, again.known), (0, 3));
}

#[test]
#[ignore = "known failure A1: imported entries get random ids"]
fn a1_a_file_imported_on_two_devices_before_they_sync_is_there_once() {
    let mut a = TaskDoc::new();
    let mut b = a.fork();
    import(&mut a, "School", &school_year());
    import(&mut b, "School", &school_year());
    merge(&mut a, &mut b);
    let titles: Vec<String> = a.events().into_iter().map(|e| e.title).collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
}

#[test]
#[ignore = "known failure A1: groups and presets get random ids"]
fn a1_a_file_imported_on_two_devices_makes_one_group_and_one_preset() {
    let mut a = TaskDoc::new();
    let mut b = a.fork();
    import(&mut a, "School", &school_year());
    import(&mut b, "School", &school_year());
    merge(&mut a, &mut b);
    assert_eq!((a.imports().len(), a.presets().len()), (1, 1));
}

#[test]
#[ignore = "known failure A2: imported entries get random ids"]
fn a2_a_calendar_refreshed_on_two_devices_gains_an_entry_once() {
    let mut a = TaskDoc::new();
    let options = ImportOptions {
        include_past: true,
        group: true,
        link: Some("https://example.org/school.ics".into()),
        ..Default::default()
    };
    a.import("School", &read(&school_year()).entries, &options)
        .unwrap();
    let group = a.imports()[0].id.clone();
    let mut b = a.fork();
    let more = school_year().replace(
        "END:VCALENDAR",
        &format!(
            "{}END:VCALENDAR",
            vevent("UID:fair@x\r\nSUMMARY:Fair\r\nDTSTART;VALUE=DATE:20270401")
        ),
    );
    for doc in [&mut a, &mut b] {
        assert_eq!(
            doc.refresh_import(&group, &read(&more).entries)
                .unwrap()
                .added,
            1
        );
    }
    merge(&mut a, &mut b);
    let fairs = a.events().iter().filter(|e| e.title == "Fair").count();
    assert_eq!(fairs, 1);
}

#[test]
#[ignore = "known failure A3: UIDs are compared across all calendars"]
fn a3_another_calendar_with_the_same_uids_is_imported_too() {
    let mut doc = TaskDoc::new();
    let one = calendar(&vevent(
        "UID:1\r\nSUMMARY:Trip\r\nDTSTART;VALUE=DATE:20270310",
    ));
    let other = calendar(&vevent(
        "UID:1\r\nSUMMARY:Football\r\nDTSTART;VALUE=DATE:20270520",
    ));
    import(&mut doc, "School", &one);
    let result = import(&mut doc, "Club", &other);
    assert_eq!(result.added, 1, "{result:?}");
}

#[test]
#[ignore = "known failure A4: SEQUENCE is not looked at"]
fn a4_the_newer_of_two_versions_of_an_entry_counts() {
    let version = |n: u32, day: u32| {
        vevent(&format!(
            "UID:exam\r\nSEQUENCE:{n}\r\nSUMMARY:Exam\r\nDTSTART;VALUE=DATE:202703{day}"
        ))
    };
    for text in [
        version(0, 10) + &version(2, 17),
        version(2, 17) + &version(0, 10),
    ] {
        let found = read(&calendar(&text));
        assert_eq!(found.entries.len(), 1);
        assert_eq!(
            found.entries[0].start.as_ref().unwrap().display(),
            "2027-03-17"
        );
    }
}

#[test]
#[ignore = "known failure A5: a file with two calendars is refused"]
fn a5_every_calendar_of_a_file_is_read() {
    let one = calendar(&vevent(
        "UID:1\r\nSUMMARY:One\r\nDTSTART;VALUE=DATE:20270310",
    ));
    let two = calendar(&vevent(
        "UID:2\r\nSUMMARY:Two\r\nDTSTART;VALUE=DATE:20270311",
    ));
    let found = read(&(one + &two));
    assert_eq!(found.entries.len() + found.skipped.len(), 2, "{found:?}");
}

/// Every entry of a file is either added or named as left out.
#[test]
fn a6_nothing_is_left_out_without_saying_so() {
    let starts = [
        "DTSTART;VALUE=DATE:20270310",
        "DTSTART:20270310",
        "DTSTART:20270310T100000Z",
        "DTSTART:20270310T100000",
        "DTSTART;TZID=Europe/Berlin:20270310T100000",
        "DTSTART;TZID=Israel Standard Time:20270310T100000",
        "DTSTART;TZID=\"(UTC+01:00) Berlin\":20270310T100000",
        "DTSTART:20270230",
        "DTSTART:",
        "DTSTART:tomorrow",
        "X-NOTHING:1",
    ];
    let extras = [
        "",
        "DTEND:20270311",
        "DTEND:20270310T110000Z",
        "DTEND:20270301T110000Z",
        "DURATION:PT1H",
        "DURATION:P0D",
        "DURATION:nonsense",
        "RRULE:FREQ=WEEKLY",
        "RRULE:FREQ=HOURLY",
        "RRULE:FREQ=MONTHLY;BYDAY=2TU",
        "RRULE:FREQ=WEEKLY;UNTIL=20270401",
        "RDATE:20270401",
        "STATUS:CANCELLED",
        "EXDATE:20270310",
        "CLASS:PRIVATE\r\nTRANSP:TRANSPARENT",
        "BEGIN:VALARM\r\nTRIGGER:-PT15M\r\nEND:VALARM",
        "BEGIN:VALARM\r\nTRIGGER;VALUE=DATE-TIME:20270310T090000Z\r\nEND:VALARM",
        "ATTENDEE;CN=\"Berg; Eva: Dr.\";ROLE=REQ-PARTICIPANT:mailto:a@example.org",
        "SUMMARY;LANGUAGE=de:Zwei",
    ];
    let mut rng = Rng::new(6);
    for round in 0..500 {
        let count = 1 + rng.below(6);
        let body: String = (0..count)
            .map(|n| {
                let uid = if rng.chance(90) {
                    format!("UID:{round}-{n}\r\n")
                } else {
                    String::new()
                };
                vevent(&format!(
                    "{uid}SUMMARY:Entry {n}\r\n{}\r\n{}",
                    rng.pick(&starts),
                    rng.pick(&extras)
                ))
                .replace("\r\n\r\n", "\r\n")
            })
            .collect();
        let found = ics::read(&calendar(&body), BERLIN, now())
            .unwrap_or_else(|e| panic!("refused as a whole: {e:#}\n{body}"));
        assert_eq!(
            found.entries.len() + found.skipped.len(),
            count,
            "{found:?}\n{body}"
        );
    }
}

#[test]
#[ignore = "known failure A6: a line without a colon makes the file unreadable"]
fn a6_one_broken_line_does_not_cost_the_whole_file() {
    let good = vevent("UID:1\r\nSUMMARY:Good\r\nDTSTART;VALUE=DATE:20270310");
    let mut lost = Vec::new();
    for broken in [
        "this line has no meaning",
        "DESCRIPTION",
        ":no name",
        "SUM MARY:x",
        "",
        "X-ÄÖ:umlaut",
    ] {
        let text = calendar(&format!(
            "{good}{}",
            vevent(&format!(
                "UID:2\r\nSUMMARY:Two\r\nDTSTART:20270311\r\n{broken}"
            ))
        ));
        let read = ics::read(&text, BERLIN, now());
        if !read.is_ok_and(|p| p.entries.iter().any(|e| e.title == "Good")) {
            lost.push(broken);
        }
    }
    assert_eq!(lost, Vec::<&str>::new());
}

#[test]
#[ignore = "known failure A6: lower case names and old line ends are not read"]
fn a6_files_written_a_little_differently_are_read() {
    let text = calendar(&vevent(
        "UID:1\r\nSUMMARY:Good\r\nDTSTART;VALUE=DATE:20270310",
    ));
    let forms = [
        ("unix lines", text.replace("\r\n", "\n")),
        ("a mark in front", format!("\u{feff}{text}")),
        ("blank lines in front", format!("\r\n\r\n{text}")),
        ("no line end at the end", text.trim_end().to_string()),
        (
            "lower case names",
            text.replace("SUMMARY", "summary")
                .replace("DTSTART", "dtstart"),
        ),
        (
            "lower case begin",
            text.replace("BEGIN:VCALENDAR", "begin:vcalendar")
                .replace("END:VCALENDAR", "end:vcalendar"),
        ),
        ("old Mac lines", text.replace("\r\n", "\r")),
    ];
    let failed: Vec<&str> = forms
        .iter()
        .filter(|(_, text)| !ics::read(text, BERLIN, now()).is_ok_and(|p| p.entries.len() == 1))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(failed, Vec::<&str>::new());
}

/// What was deleted here stays deleted, also once the trash is emptied.
#[test]
#[ignore = "known failure A23: nothing remembers what was deleted"]
fn a23_a_refresh_does_not_bring_back_what_was_deleted_for_good() {
    let mut doc = TaskDoc::new();
    import(&mut doc, "School", &school_year());
    let group = doc.imports()[0].id.clone();
    let trip = doc
        .events()
        .into_iter()
        .find(|e| e.title == "Trip")
        .unwrap();
    doc.trash(&trip.id).unwrap();
    let entries = read(&school_year()).entries;
    assert_eq!(doc.refresh_import(&group, &entries).unwrap().added, 0);
    doc.purge(&trip.id).unwrap();
    assert_eq!(doc.refresh_import(&group, &entries).unwrap().added, 0);
}

#[test]
fn b5_a_file_cannot_hang_the_reader() {
    // Each such line doubled the time in icalendar before 0.17.
    let text = |line: &str, n: usize| format!("BEGIN:VCALENDAR\r\n{}", line.repeat(n));
    for line in ["begin:asdf\r\n", "Begin:VEVENT\r\n", "BEGIN:VEVENT\r\n"] {
        for n in [12, 16, 18] {
            let start = Instant::now();
            let _ = ics::read(&text(line, n), BERLIN, now());
            let took = start.elapsed();
            assert!(took < Duration::from_secs(2), "{line:?} × {n}: {took:?}");
        }
    }
}

/// Run on its own by the test below: running out of stack ends the process.
#[test]
#[ignore = "helper of b5_a_deeply_nested_file_does_not_end_the_app"]
fn helper_reads_a_deeply_nested_file() {
    let n: usize = std::env::var("BREAK_DEPTH").unwrap().parse().unwrap();
    let text = format!("BEGIN:VCALENDAR\r\n{}", "BEGIN:VEVENT\r\n".repeat(n));
    let _ = ics::read(&text, BERLIN, now());
}

#[test]
#[ignore = "known failure B5: the parser runs out of stack"]
fn b5_a_deeply_nested_file_does_not_end_the_app() {
    let mut ended = Vec::new();
    for depth in [100, 1_000, 10_000, 100_000] {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact"])
            .arg("breakage::calendars::helper_reads_a_deeply_nested_file")
            .env("BREAK_DEPTH", depth.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        if !status.success() {
            ended.push(depth);
        }
    }
    assert_eq!(ended, Vec::<i32>::new());
}

#[test]
fn b5_a_large_calendar_is_read_in_reasonable_time() {
    let body: String = (0..5000)
        .map(|n| {
            vevent(&format!(
                "UID:{n}\r\nSUMMARY:Entry {n}\r\nDTSTART:20270310T100000Z\r\nDESCRIPTION:{}",
                "text ".repeat(20)
            ))
        })
        .collect();
    let start = Instant::now();
    assert_eq!(read(&calendar(&body)).entries.len(), 5000);
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn b5_random_damage_never_panics() {
    let text = school_year();
    let mut rng = Rng::new(5);
    for _ in 0..3000 {
        let mut bytes = text.clone().into_bytes();
        for _ in 0..1 + rng.below(4) {
            let at = rng.below(bytes.len());
            match rng.below(3) {
                0 => bytes[at] = rng.below(256) as u8,
                1 => bytes.truncate(at.max(20)),
                _ => {
                    let from = rng.below(bytes.len());
                    let part = bytes[from..(from + 12).min(bytes.len())].to_vec();
                    bytes.splice(at..at, part);
                }
            }
        }
        let damaged = String::from_utf8_lossy(&bytes).into_owned();
        if let Ok(found) = ics::read(&damaged, BERLIN, now()) {
            // What is read can also be added and listed.
            let mut doc = TaskDoc::new();
            let options = ImportOptions {
                include_past: true,
                ..Default::default()
            };
            let _ = doc.import("x", &found.entries, &options);
            events(&doc, "2027-01-01", "2028-01-01");
        }
    }
}

#[test]
#[ignore = "known failure D1: rules are checked against a start in 2027"]
fn d1_a_series_that_ended_before_2027_is_read() {
    let found = read(&calendar(&vevent(
        "UID:1\r\nSUMMARY:Course\r\nDTSTART;TZID=Europe/Berlin:20260907T150000\r\n\
         RRULE:FREQ=WEEKLY;UNTIL=20261221T235959Z",
    )));
    assert_eq!(found.skipped, []);
    assert!(found.entries[0].past);
}

#[test]
#[ignore = "known failure D2: the list of Windows names is short"]
fn d2_the_names_outlook_gives_time_zones_are_known() {
    let names = [
        "W. Europe Standard Time",
        "Israel Standard Time",
        "Central European Standard Time",
        "E. South America Standard Time",
        "Arabian Standard Time",
        "Arab Standard Time",
        "Egypt Standard Time",
        "Morocco Standard Time",
        "Korea Standard Time",
        "Singapore Standard Time",
        "SE Asia Standard Time",
        "New Zealand Standard Time",
        "Atlantic Standard Time",
        "Alaskan Standard Time",
        "Hawaiian Standard Time",
        "South Africa Standard Time",
        "Azores Standard Time",
    ];
    let unknown: Vec<&str> = names
        .into_iter()
        .filter(|name| {
            let text = calendar(&vevent(&format!(
                "UID:1\r\nSUMMARY:Call\r\nDTSTART;TZID={name}:20270315T100000"
            )));
            read(&text).entries.is_empty()
        })
        .collect();
    assert_eq!(unknown, Vec::<&str>::new());
}

/// A zone the file defines itself, under a name of its own.
#[test]
#[ignore = "known failure D2: VTIMEZONE is not read"]
fn d2_a_zone_defined_in_the_file_is_understood() {
    let text = calendar(&format!(
        "BEGIN:VTIMEZONE\r\nTZID:Customized Time Zone\r\nBEGIN:STANDARD\r\n\
         DTSTART:16010101T000000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0200\r\n\
         END:STANDARD\r\nEND:VTIMEZONE\r\n{}",
        vevent("UID:1\r\nSUMMARY:Call\r\nDTSTART;TZID=Customized Time Zone:20270115T100000")
    ));
    let found = read(&text);
    assert_eq!(found.skipped, []);
    let start: Timestamp = "2027-01-15T08:00:00Z".parse().unwrap();
    let got = found.entries[0].start.as_ref().unwrap().utc_ms;
    assert_eq!(got, start.as_millisecond());
}

/// 23:30 UTC on Monday is Tuesday in Berlin: "every Monday" is meant in UTC.
#[test]
#[ignore = "known failure D4: weekdays are applied in local time"]
fn d4_a_series_in_utc_keeps_its_weekday() {
    let mut doc = TaskDoc::new();
    import(
        &mut doc,
        "x",
        &calendar(&vevent(
            "UID:1\r\nSUMMARY:Late\r\nDTSTART:20270301T233000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=MO",
        )),
    );
    let found = events(&doc, "2027-03-01", "2027-03-17");
    assert_eq!(
        starts(&found),
        ["2027-03-02T00:30", "2027-03-09T00:30", "2027-03-16T00:30"]
    );
}

#[test]
#[ignore = "known failure D5: a date alone is read in the device's zone"]
fn d5_left_out_dates_count_however_they_are_written() {
    let series = |zone: &str, exdate: &str| {
        vevent(&format!(
            "UID:1\r\nSUMMARY:Chess\r\nDTSTART;TZID={zone}:20270301T150000\r\n\
             RRULE:FREQ=WEEKLY;COUNT=3\r\n{exdate}"
        ))
    };
    let cases = [
        (BERLIN, "EXDATE;TZID=Europe/Berlin:20270308T150000"),
        (BERLIN, "EXDATE:20270308T140000Z"),
        (BERLIN, "EXDATE;VALUE=DATE:20270308"),
        ("America/New_York", "EXDATE;VALUE=DATE:20270308"),
        ("Asia/Tokyo", "EXDATE;VALUE=DATE:20270308"),
        ("America/New_York", "EXDATE:20270308T200000Z"),
    ];
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(zone, exdate)| {
            read(&calendar(&series(zone, exdate))).entries[0].cancelled != ["2027-03-08"]
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn d5_a_moved_date_is_there_once() {
    let mut doc = TaskDoc::new();
    let text = calendar(&format!(
        "{}{}",
        vevent(
            "UID:1\r\nSUMMARY:Chess\r\nDTSTART;TZID=Europe/Berlin:20270301T150000\r\n\
             RRULE:FREQ=WEEKLY;COUNT=3"
        ),
        vevent(
            "UID:1\r\nSUMMARY:Chess\r\nRECURRENCE-ID:20270308T140000Z\r\n\
             DTSTART;TZID=Europe/Berlin:20270309T160000"
        )
    ));
    import(&mut doc, "x", &text);
    assert_eq!(
        starts(&events(&doc, "2027-03-01", "2027-03-31")),
        ["2027-03-01T15:00", "2027-03-09T16:00", "2027-03-15T15:00"]
    );
}

#[test]
fn d6_whole_days_stay_the_same_days_in_every_zone() {
    let text = calendar(&vevent(
        "UID:1\r\nSUMMARY:Holidays\r\nDTSTART;VALUE=DATE:20270322\r\nDTEND;VALUE=DATE:20270403",
    ));
    for zone in [
        "Pacific/Pago_Pago",
        "America/New_York",
        "UTC",
        BERLIN,
        "Asia/Tokyo",
        "Pacific/Kiritimati",
    ] {
        let e = read_in(&text, zone).entries.remove(0);
        let shown = |w: &Option<When>| w.as_ref().unwrap().display();
        assert_eq!(
            (shown(&e.start).as_str(), shown(&e.end).as_str()),
            ("2027-03-22", "2027-04-02"),
            "{zone}"
        );
    }
}

/// 2027-10-31 has 25 hours.
#[test]
#[ignore = "known failure D6: a day is counted as 24 hours"]
fn d6_a_length_in_days_holds_over_a_clock_change() {
    for (start, days, last) in [
        ("20271030", 2, "2027-10-31"),
        ("20271031", 2, "2027-11-01"),
        ("20270327", 2, "2027-03-28"),
        ("20271018", 14, "2027-10-31"),
        ("20271018", 21, "2027-11-07"),
    ] {
        let e = read(&calendar(&vevent(&format!(
            "UID:1\r\nSUMMARY:x\r\nDTSTART;VALUE=DATE:{start}\r\nDURATION:P{days}D"
        ))))
        .entries
        .remove(0);
        assert_eq!(
            e.end.map(|w| w.display()).as_deref(),
            Some(last),
            "{start} + {days} days"
        );
    }
}

/// RFC 5545 counts the start as the first date, whether it fits the rule or not.
#[test]
#[ignore = "known failure D9: only the rule's dates are used"]
fn d9_a_first_date_that_does_not_fit_the_rule_is_kept_or_named() {
    let mut doc = TaskDoc::new();
    let text = calendar(&vevent(
        "UID:1\r\nSUMMARY:Club\r\nDTSTART;TZID=Europe/Berlin:20270302T150000\r\n\
         RRULE:FREQ=WEEKLY;BYDAY=MO",
    ));
    let skipped = read(&text).skipped.len();
    import(&mut doc, "x", &text);
    let first = events(&doc, "2027-03-02", "2027-03-02").len();
    assert_eq!(first + skipped, 1);
}

#[test]
fn a_reason_is_given_for_an_unknown_zone() {
    let found = read(&calendar(&vevent(
        "UID:1\r\nSUMMARY:x\r\nDTSTART;TZID=Moon:20270315T100000",
    )));
    assert_eq!(
        found.skipped[0].reason,
        Reason::UnknownTimeZone("Moon".into())
    );
}
