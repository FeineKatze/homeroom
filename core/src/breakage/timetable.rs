//! WebUntis: odd answers, changed accounts, and where the password goes.

use std::{
    path::Path,
    sync::{Arc, Condvar, Mutex},
};

use anyhow::Result;
use serde_json::{Value, json};

use super::*;
use crate::{
    Device, ErrorCode, code_of,
    secrets::MemoryStore,
    untis::{UntisConfig, transport::Transport},
};

const PASSWORD: &str = "correct horse battery";

/// From the method and its parameters.
type Answer = dyn Fn(&str, &Value) -> String + Send + Sync;

/// Answers from a function, and counts the calls.
struct School {
    answer: Box<Answer>,
    calls: Mutex<Vec<String>>,
}

impl Transport for School {
    fn post(&self, _: &str, _: Option<&str>, body: &str) -> Result<String> {
        let body: Value = serde_json::from_str(body)?;
        let method = body["method"].as_str().unwrap();
        self.calls.lock().unwrap().push(method.into());
        Ok((self.answer)(method, &body["params"]))
    }
}

fn usual(method: &str) -> Value {
    match method {
        "authenticate" => {
            json!({ "sessionId": "S", "personType": 5, "personId": 7, "klasseId": 3 })
        }
        "getTimegridUnits" => json!([{ "day": 2, "timeUnits": [
            { "name": "1", "startTime": 800, "endTime": 845 },
            { "name": "2", "startTime": 850, "endTime": 935 },
        ]}]),
        "getStatusData" => json!({ "codes": [
            { "cancelled": { "foreColor": "111111", "backColor": "b1b3b4" } },
        ]}),
        "getSubjects" => json!([
            { "id": 15, "name": "ph", "longName": "Physics", "backColor": "804040" },
        ]),
        "getTimetable" => json!([lesson("Horn")]),
        _ => json!({}),
    }
}

fn lesson(teacher: &str) -> Value {
    json!({
        "id": 1, "date": 20270301, "startTime": 800, "endTime": 845,
        "kl": [{ "id": 3, "name": "12", "longname": "12" }],
        "te": [{ "id": 87, "name": teacher, "longname": teacher }],
        "su": [{ "id": 15, "name": "ph", "longname": "Physics" }],
        "ro": [{ "id": 32, "name": "B2", "longname": "B2" }],
    })
}

fn result(value: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": "1", "result": value }).to_string()
}

fn config(user: &str) -> UntisConfig {
    UntisConfig {
        server: "school.webuntis.com".into(),
        school: "school".into(),
        user: user.into(),
    }
}

fn device(
    dir: &Path,
    answer: impl Fn(&str, &Value) -> String + Send + Sync + 'static,
) -> (Device, Arc<School>) {
    let secrets = Arc::new(MemoryStore::default());
    let device = Device::open_with(dir, "x", Some(secrets)).unwrap();
    let school = Arc::new(School {
        answer: Box::new(answer),
        calls: Mutex::default(),
    });
    device.use_untis_transport(school.clone());
    (device, school)
}

fn teacher(table: &crate::untis::WeekTable) -> String {
    table.days[0].lessons[0].teachers[0].name.clone()
}

/// Every field of every answer missing, empty or of another kind, one by one.
#[test]
fn c4_answers_with_holes_do_not_crash() {
    fn holes(value: &Value, found: &mut Vec<Value>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    for other in [
                        None,
                        Some(Value::Null),
                        Some(json!("")),
                        Some(json!(-1)),
                        Some(json!([])),
                    ] {
                        let mut copy = map.clone();
                        match other {
                            Some(other) => drop(copy.insert(key.clone(), other)),
                            None => drop(copy.remove(key)),
                        }
                        found.push(Value::Object(copy));
                    }
                    let mut deeper = Vec::new();
                    holes(inner, &mut deeper);
                    for one in deeper {
                        let mut copy = map.clone();
                        copy.insert(key.clone(), one);
                        found.push(Value::Object(copy));
                    }
                }
            }
            Value::Array(list) => {
                found.push(json!([]));
                found.push(json!([null]));
                for (at, inner) in list.iter().enumerate() {
                    let mut deeper = Vec::new();
                    holes(inner, &mut deeper);
                    for one in deeper {
                        let mut copy = list.clone();
                        copy[at] = one;
                        found.push(Value::Array(copy));
                    }
                }
            }
            _ => {}
        }
    }
    let mut tried = 0;
    for method in [
        "authenticate",
        "getTimegridUnits",
        "getStatusData",
        "getSubjects",
        "getTimetable",
    ] {
        let mut answers = vec![Value::Null, json!(1), json!("x"), json!({})];
        holes(&usual(method), &mut answers);
        for odd in answers {
            tried += 1;
            let dir = tempfile::TempDir::new().unwrap();
            let shown = odd.to_string();
            let (device, _) = device(dir.path(), move |m, _| {
                result(if m == method { odd.clone() } else { usual(m) })
            });
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if device.untis_connect(config("anna"), PASSWORD).is_ok() {
                    let _ = device.untis_week("2027-03-01", false);
                    let _ = device.untis_week("2027-03-01", true);
                    let _ = device.untis_add_subject_presets();
                }
            }));
            assert!(outcome.is_ok(), "{method} answering {shown} crashes");
        }
    }
    assert!(tried > 100);
}

#[test]
fn c4_errors_with_parts_missing_are_errors() {
    for error in [
        json!({}),
        json!({ "code": "x" }),
        json!({ "message": 3 }),
        Value::Null,
    ] {
        let dir = tempfile::TempDir::new().unwrap();
        let (device, _) = device(dir.path(), move |m, _| match m {
            "getTimetable" => json!({ "id": "1", "error": error }).to_string(),
            m => result(usual(m)),
        });
        device.untis_connect(config("anna"), PASSWORD).unwrap();
        assert!(device.untis_week("2027-03-01", false).is_err());
    }
}

#[test]
fn c5_a_page_instead_of_an_answer_keeps_the_saved_week() {
    let dir = tempfile::TempDir::new().unwrap();
    let moved = Arc::new(Mutex::new(false));
    let seen = moved.clone();
    let (device, _) = device(dir.path(), move |m, _| {
        if *seen.lock().unwrap() {
            return "<!doctype html><title>Your WebUntis has a new home</title>".into();
        }
        result(usual(m))
    });
    device.untis_connect(config("anna"), PASSWORD).unwrap();
    device.untis_week("2027-03-01", false).unwrap();
    *moved.lock().unwrap() = true;
    let week = device.untis_week("2027-03-01", false).unwrap();
    assert!(week.stale);
    let never = device.untis_week("2027-04-05", false).unwrap_err();
    assert_eq!(code_of(&never), ErrorCode::UntisUnavailable);
}

/// The first account's week is still on its way when the second logs in.
#[test]
#[ignore = "known failure C6: the answer is stored whoever is logged in"]
fn c6_a_late_answer_for_the_old_account_is_not_kept_for_the_new_one() {
    let dir = tempfile::TempDir::new().unwrap();
    let gate = Arc::new((Mutex::new((false, false)), Condvar::new()));
    let hold = gate.clone();
    let (device, _) = device(dir.path(), move |m, _| {
        if m == "getTimetable" {
            let (lock, wake) = &*hold;
            let mut state = lock.lock().unwrap();
            state.0 = true;
            wake.notify_all();
            while !state.1 {
                state = wake.wait(state).unwrap();
            }
        }
        result(usual(m))
    });
    let device = Arc::new(device);
    device.untis_connect(config("anna"), PASSWORD).unwrap();
    let other = device.clone();
    let loading = std::thread::spawn(move || other.untis_week("2027-03-01", false));
    let (lock, wake) = &*gate;
    drop(wake.wait_while(lock.lock().unwrap(), |s| !s.0).unwrap());
    device.untis_connect(config("ben"), PASSWORD).unwrap();
    lock.lock().unwrap().1 = true;
    wake.notify_all();
    let _ = loading.join().unwrap();
    let cached = device.untis_cached_week("2027-03-01", false).unwrap();
    assert!(
        cached.is_none(),
        "{} is shown to ben",
        teacher(&cached.unwrap())
    );
}

#[test]
fn c6_another_account_starts_without_the_weeks_of_the_first() {
    let dir = tempfile::TempDir::new().unwrap();
    let (device, _) = device(dir.path(), |m, _| result(usual(m)));
    device.untis_connect(config("anna"), PASSWORD).unwrap();
    device.untis_week("2027-03-01", false).unwrap();
    device.untis_connect(config("ben"), PASSWORD).unwrap();
    assert_eq!(device.untis_cached_week("2027-03-01", false).unwrap(), None);
}

#[test]
fn b2_the_password_is_in_no_file_no_event_and_not_in_the_settings() {
    let dir = tempfile::TempDir::new().unwrap();
    let (device, _) = device(dir.path(), |m, _| result(usual(m)));
    let mut heard = device.subscribe();
    device.untis_connect(config("anna"), PASSWORD).unwrap();
    device.untis_week("2027-03-01", false).unwrap();
    device.untis_add_subject_presets().unwrap();
    while let Ok(event) = heard.try_recv() {
        assert!(!format!("{event:?}").contains(PASSWORD));
    }
    assert!(!format!("{:?}", device.settings()).contains(PASSWORD));
    let mut files = 0;
    for file in std::fs::read_dir(dir.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        files += 1;
        assert!(!String::from_utf8_lossy(&bytes).contains(PASSWORD));
    }
    assert!(files > 2);
}

/// Schools lock an account after some wrong passwords.
#[test]
#[ignore = "known failure B8: every week shown logs in again"]
fn b8_a_password_that_was_refused_is_not_sent_again_and_again() {
    let dir = tempfile::TempDir::new().unwrap();
    let changed = Arc::new(Mutex::new(false));
    let seen = changed.clone();
    let (device, school) = device(dir.path(), move |m, _| {
        let refused = |code: i64| json!({ "id": "1", "error": { "code": code, "message": "no" } });
        match (m, *seen.lock().unwrap()) {
            ("authenticate", true) => refused(-8504).to_string(),
            ("logout", _) | (_, false) => result(usual(m)),
            _ => refused(-8520).to_string(),
        }
    });
    device.untis_connect(config("anna"), PASSWORD).unwrap();
    device.untis_week("2027-03-01", false).unwrap();
    // The password was changed at school, and the user looks through the weeks.
    *changed.lock().unwrap() = true;
    school.calls.lock().unwrap().clear();
    for week in 1..=10 {
        let day = date("2027-03-01").saturating_add((week * 7).days());
        let error = device.untis_week(&day.to_string(), false).unwrap_err();
        assert_eq!(code_of(&error), ErrorCode::UntisLoginFailed);
    }
    let calls = school.calls.lock().unwrap();
    let logins = calls.iter().filter(|m| *m == "authenticate").count();
    assert!(logins <= 2, "the wrong password was sent {logins} times");
}
