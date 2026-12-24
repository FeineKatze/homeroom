//! Data nobody should send: damaged, from another build, or made up.

use super::*;
use crate::wire::Message;

#[test]
fn b4_random_bytes_do_not_crash_the_reader_of_messages() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut rng = Rng::new(4);
    for _ in 0..5000 {
        let len = rng.below(40);
        let mut bytes: Vec<u8> = (0..len).map(|_| rng.below(256) as u8).collect();
        if rng.chance(70) && len > 5 {
            // A plausible head, so that the inside is reached.
            bytes[..4].copy_from_slice(&(len as u32 - 4).to_be_bytes());
            bytes[4] = rng.below(4) as u8;
        }
        let _ = runtime.block_on(Message::read(&mut bytes.as_slice()));
    }
}

#[test]
fn b4_damaged_sync_messages_change_nothing_or_are_refused() {
    let mut a = TaskDoc::new();
    for n in 0..5 {
        task(&mut a, &format!("T{n}"), "2027-03-10", Some("FREQ=WEEKLY"));
    }
    let mut rng = Rng::new(44);
    for _ in 0..1500 {
        let mut b = TaskDoc::new();
        let (mut mine, mut theirs) = (sync::State::new(), sync::State::new());
        for _ in 0..6 {
            if let Some(m) = b.generate_sync_message(&mut theirs) {
                a.receive_sync_message(&mut mine, &m).unwrap();
            }
            let Some(mut m) = a.generate_sync_message(&mut mine) else {
                break;
            };
            if rng.chance(50) {
                let at = rng.below(m.len());
                m[at] ^= 1 << rng.below(8);
            }
            if rng.chance(10) {
                m.truncate(rng.below(m.len()));
            }
            if b.receive_sync_message(&mut theirs, &m).is_err() {
                break;
            }
        }
        // Still usable, and can be stored.
        let bytes = b.save();
        TaskDoc::load(&bytes).unwrap();
        tasks(&b, "2027-03-01", "2027-04-01");
    }
}

/// What another build or a faulty one may have written into a record.
#[test]
#[ignore = "known failure B6: a reminder of absurd size overflows (debug builds only)"]
fn b6_broken_fields_do_not_break_the_lists() {
    let texts = [
        "",
        "x",
        "null",
        "{}",
        "{\"utc_ms\":0,\"tz\":\"Nowhere\",\"all_day\":true}",
        "{\"utc_ms\":9223372036854775807,\"tz\":\"UTC\"}",
        "{\"utc_ms\":-9223372036854775808,\"tz\":\"Europe/Berlin\",\"all_day\":true}",
        "{\"start\":{\"utc_ms\":9223372036854775807,\"tz\":\"UTC\"},\"end\":null}",
        "{\"start\":{\"utc_ms\":0,\"tz\":\"UTC\"},\"end\":{\"utc_ms\":-9223372036854775808,\"tz\":\"UTC\"}}",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=SECONDLY",
        "d999999999999@25:99",
        "-9223372036854775808",
        "9223372036854775807+start",
        "#zzz@nothing",
        "\u{0}",
    ];
    let fields = [
        "title",
        "due_at",
        "time",
        "rrule",
        "remind",
        "color",
        "description",
        "deleted_at",
        "uid",
        "import",
    ];
    let mut crashes = Vec::new();
    for field in fields {
        for text in texts {
            let mut doc = TaskDoc::new();
            let healthy = task(&mut doc, "Healthy", "2027-03-10", None);
            let one = task(&mut doc, "Task", "2027-03-10", Some("FREQ=DAILY"));
            let two = event(
                &mut doc,
                "Event",
                when("2027-03-10T10:00"),
                Some("FREQ=DAILY"),
            );
            for id in [&one, &two] {
                doc.set_text_for_test(id, field, text);
            }
            let listed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let items = [
                    tasks(&doc, "2027-03-01", "2027-04-01"),
                    events(&doc, "2027-03-01", "2027-04-01"),
                ]
                .concat();
                let berlin = jiff::tz::TimeZone::get(BERLIN).unwrap();
                crate::reminders::due_reminders(&items, 0, &berlin);
                crate::reminders::next_reminder_at(&items, 0, &berlin);
                doc.agenda(date("2027-03-10"));
                doc.trashed();
                doc.imports();
                doc.empty_expired(crate::now_ms()).unwrap();
                items
            }));
            match listed {
                Ok(items) => {
                    assert!(items.iter().any(|i| i.id == healthy), "{field} = {text:?}")
                }
                Err(_) => crashes.push(format!("{field} = {text:?}")),
            }
        }
    }
    assert_eq!(crashes, Vec::<String>::new());
}

#[test]
fn b6_odd_records_of_single_dates_are_passed_over() {
    let mut doc = TaskDoc::new();
    let id = event(
        &mut doc,
        "Chess",
        when("2027-03-01T10:00"),
        Some("FREQ=WEEKLY;COUNT=3"),
    );
    for key in [
        format!("except:{id}:"),
        format!("except:{id}:x:title"),
        format!("except:{id}:2027-03-08"),
        format!("except:{id}:2027-03-08:"),
        format!("except:{id}:2027-03-08:time"),
        format!("except:{id}:2027-03-08:cancelled"),
        format!("done:{id}:2027-03-08"),
        "task:".into(),
        "event:x".into(),
        "import:x".into(),
        "note:x".into(),
        "preset:x".into(),
        "trash_days".into(),
        "revoke:x".into(),
    ] {
        doc.set_root_for_test(&key, "odd");
    }
    assert_eq!(events(&doc, "2027-03-01", "2027-03-31").len(), 3);
    doc.trashed();
    doc.notes(false);
    doc.presets();
    assert!(doc.revocations().is_empty());
}
