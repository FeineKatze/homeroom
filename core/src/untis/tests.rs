//! Against made-up answers in the shape WebUntis sends. No network.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::*;
use crate::error::code_of;
use crate::secrets::MemoryStore;
use crate::vault::Vault;

/// Answers by method, in order; the last one repeats. Remembers every call.
#[derive(Clone, Default)]
struct Fake {
    answers: Arc<Mutex<HashMap<String, VecDeque<Answer>>>>,
    calls: Arc<Mutex<Vec<Call>>>,
}

type Answer = Result<String, String>;
/// Method, URL, cookie.
type Call = (String, String, Option<String>);

impl Fake {
    fn on(&self, method: &str, answer: Value) -> &Self {
        self.push(method, Ok(answer.to_string()))
    }
    fn error(&self, method: &str, code: i64, message: &str) -> &Self {
        let body =
            json!({ "jsonrpc": "2.0", "id": "1", "error": { "code": code, "message": message } });
        self.push(method, Ok(body.to_string()))
    }
    fn down(&self, method: &str) -> &Self {
        self.push(method, Err("connection refused".into()))
    }
    fn push(&self, method: &str, answer: Answer) -> &Self {
        self.answers
            .lock()
            .unwrap()
            .entry(method.into())
            .or_default()
            .push_back(answer);
        self
    }
    fn methods(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.0.clone())
            .collect()
    }
}

impl Transport for Fake {
    fn post(&self, url: &str, cookie: Option<&str>, body: &str) -> Result<String> {
        let body: Value = serde_json::from_str(body)?;
        let method = body["method"].as_str().unwrap().to_string();
        self.calls.lock().unwrap().push((
            method.clone(),
            url.to_string(),
            cookie.map(String::from),
        ));
        let mut all = self.answers.lock().unwrap();
        let queue = all
            .get_mut(&method)
            .ok_or_else(|| anyhow!("no answer for {method}"))?;
        let next = if queue.len() > 1 {
            queue.pop_front()
        } else {
            queue.front().cloned()
        };
        next.unwrap().map_err(|e| anyhow!(e))
    }
}

fn result(value: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": "1", "result": value })
}

fn config() -> UntisConfig {
    UntisConfig {
        server: "https://My-School.webuntis.com/WebUntis/?date=2026-09-21#/basic/login".into(),
        school: "my-school".into(),
        user: "anna".into(),
    }
}

fn login(fake: &Fake) {
    fake.on(
        "authenticate",
        result(
            json!({ "sessionId": "ABC123", "personType": 5, "personId": 3514, "klasseId": 1171 }),
        ),
    );
    fake.on("logout", result(json!({})));
}

fn lesson(date: u32, start: u32, end: u32, subject: u32, code: Option<&str>) -> Value {
    let mut l = json!({
        "id": 1, "date": date, "startTime": start, "endTime": end, "lstype": "ls",
        "kl": [{ "id": 1171, "name": "11 X", "longname": "11 X" }],
        "te": [{ "id": 87, "name": "Al", "longname": "Albers" }],
        "su": [{ "id": subject, "name": "1ph1", "longname": "Physik Q11" }],
        "ro": [{ "id": 32, "name": "C204", "longname": "C204" }],
        "lstext": "", "substText": "", "activityType": "Unterricht"
    });
    if let Some(code) = code {
        l["code"] = json!(code);
    }
    l
}

fn school(fake: &Fake, lessons: Vec<Value>) {
    login(fake);
    fake.on(
        "getTimegridUnits",
        result(json!([
            { "day": 2, "timeUnits": [
                { "name": "1", "startTime": 800, "endTime": 845 },
                { "name": "2", "startTime": 850, "endTime": 935 },
                { "name": "3", "startTime": 945, "endTime": 1030 },
            ]},
            { "day": 3, "timeUnits": [{ "name": "1", "startTime": 800, "endTime": 845 }] },
        ])),
    );
    fake.on(
        "getStatusData",
        result(json!({
            "lstypes": [{ "ls": { "foreColor": "000000", "backColor": "f49f25" } }],
            "codes": [
                { "cancelled": { "foreColor": "111111", "backColor": "b1b3b4" } },
                { "irregular": { "foreColor": "000000", "backColor": "a781b5" } },
            ]
        })),
    );
    fake.on(
        "getSubjects",
        result(json!([
            { "id": 15, "name": "1ph1", "longName": "Physik Q11", "active": true, "foreColor": "ffffff", "backColor": "804040" },
            { "id": 16, "name": "1m1", "longName": "Mathematik Q11", "active": true, "foreColor": "000000", "backColor": "" },
        ])),
    );
    fake.on("getTimetable", result(json!(lessons)));
}

fn client(fake: &Fake) -> Untis<Fake> {
    Untis::new(fake.clone(), config(), "secret".into()).unwrap()
}

#[test]
fn the_address_can_be_pasted_whole_and_is_checked() {
    assert_eq!(config().host().unwrap(), "my-school.webuntis.com");
    for bad in ["", "localhost", "evil .com", "https://"] {
        let c = UntisConfig {
            server: bad.into(),
            ..config()
        };
        assert_eq!(
            code_of(&c.host().unwrap_err()),
            ErrorCode::InvalidInput,
            "{bad:?}"
        );
    }
    let c = UntisConfig {
        user: " ".into(),
        ..config()
    };
    assert!(Untis::new(Fake::default(), c, "x".into()).is_err());
}

#[test]
fn connecting_logs_in_with_the_school_in_the_address() {
    let fake = Fake::default();
    login(&fake);
    let identity = client(&fake).connect().unwrap();
    assert_eq!(
        identity,
        Identity {
            person_type: 5,
            person_id: 3514
        }
    );
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls[0].0, "authenticate");
    assert_eq!(
        calls[0].1,
        "https://my-school.webuntis.com/WebUntis/jsonrpc.do?school=my-school"
    );
    assert_eq!(calls[0].2, None, "no cookie before there is a session");
}

#[test]
fn a_school_name_with_odd_characters_is_encoded() {
    let fake = Fake::default();
    login(&fake);
    let c = UntisConfig {
        school: "Gym Függer".into(),
        ..config()
    };
    Untis::new(fake.clone(), c, "x".into())
        .unwrap()
        .connect()
        .unwrap();
    assert!(
        fake.calls.lock().unwrap()[0]
            .1
            .ends_with("school=Gym%20F%C3%BCgger")
    );
}

#[test]
fn a_wrong_password_is_a_login_failure() {
    let fake = Fake::default();
    fake.error("authenticate", -8504, "bad credentials");
    let error = client(&fake).connect().unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisLoginFailed);
}

#[test]
fn no_network_is_unavailable() {
    let fake = Fake::default();
    fake.down("authenticate");
    let error = client(&fake).connect().unwrap_err();
    assert_eq!(
        code_of(&error),
        ErrorCode::Internal,
        "the transport's own error passes through"
    );
    // The real transport codes its failures; see `transport.rs`.
}

#[test]
fn an_answer_that_is_not_json_is_unavailable() {
    let fake = Fake::default();
    fake.push("authenticate", Ok("<html>maintenance</html>".into()));
    let error = client(&fake).connect().unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisUnavailable);
}

#[test]
fn a_week_has_five_days_with_colors_and_status() {
    let fake = Fake::default();
    school(
        &fake,
        vec![
            lesson(20261215, 800, 845, 15, None),
            lesson(20261215, 850, 935, 16, Some("cancelled")),
            lesson(20261217, 945, 1030, 15, Some("irregular")),
        ],
    );
    let table = client(&fake).week("2026-12-16").unwrap(); // a Wednesday
    assert_eq!(table.week_start, "2026-12-14");
    let dates: Vec<_> = table.days.iter().map(|d| d.date.as_str()).collect();
    assert_eq!(
        dates,
        [
            "2026-12-14",
            "2026-12-15",
            "2026-12-16",
            "2026-12-17",
            "2026-12-18"
        ]
    );
    assert!(
        table.days[0].lessons.is_empty(),
        "an empty day is still there"
    );

    let tuesday = &table.days[1].lessons;
    assert_eq!(tuesday.len(), 2);
    assert_eq!(
        (tuesday[0].start.as_str(), tuesday[0].end.as_str()),
        ("08:00", "08:45")
    );
    assert_eq!(tuesday[0].subjects[0].long_name, "Physik Q11");
    assert_eq!(
        tuesday[0].colors,
        Some(Colors {
            back: "804040".into(),
            fore: "ffffff".into()
        })
    );
    assert_eq!(tuesday[0].teachers[0].name, "Al");
    assert_eq!(tuesday[0].rooms[0].name, "C204");
    assert_eq!(tuesday[1].status, LessonStatus::Cancelled);
    assert_eq!(
        tuesday[1].colors, None,
        "a subject without a color has none"
    );
    assert_eq!(table.days[3].lessons[0].status, LessonStatus::Irregular);

    assert_eq!(table.status_colors.cancelled.back, "b1b3b4");
    assert_eq!(table.status_colors.cancelled.fore, "111111");
    assert_eq!(table.grid.len(), 3, "the day with most periods is the grid");
    assert_eq!(table.grid[1].start, "08:50");
    assert!(table.fetched_at > 0);
}

#[test]
fn the_request_asks_for_the_persons_own_week() {
    let fake = Fake::default();
    school(&fake, vec![]);
    client(&fake).week("2026-12-14").unwrap();
    let calls = fake.calls.lock().unwrap();
    let (_, _, cookie) = calls.iter().find(|c| c.0 == "getTimetable").unwrap();
    assert_eq!(cookie.as_deref(), Some("JSESSIONID=ABC123"));
}

#[test]
fn a_double_period_is_one_lesson_but_different_ones_are_not_merged() {
    let fake = Fake::default();
    school(
        &fake,
        vec![
            // Periods 1 and 2 of the same lesson, with the break between them.
            lesson(20261214, 800, 845, 15, None),
            lesson(20261214, 850, 935, 15, None),
            // Period 3 is another subject.
            lesson(20261214, 945, 1030, 16, None),
            // The same subject, but a gap that is no period: not joined.
            lesson(20261215, 800, 845, 15, None),
            lesson(20261215, 945, 1030, 15, None),
            // The same subject and time, but one is cancelled: not joined.
            lesson(20261216, 800, 845, 15, None),
            lesson(20261216, 850, 935, 15, Some("cancelled")),
        ],
    );
    let table = client(&fake).week("2026-12-14").unwrap();
    let times = |d: usize| {
        table.days[d]
            .lessons
            .iter()
            .map(|l| format!("{}-{}", l.start, l.end))
            .collect::<Vec<_>>()
    };
    assert_eq!(times(0), ["08:00-09:35", "09:45-10:30"]);
    assert_eq!(times(1), ["08:00-08:45", "09:45-10:30"]);
    assert_eq!(times(2), ["08:00-08:45", "08:50-09:35"]);
}

#[test]
fn an_expired_session_logs_in_again_once() {
    let fake = Fake::default();
    school(&fake, vec![]);
    fake.error("getSubjects", -8520, "not authenticated");
    fake.on(
        "getSubjects",
        result(json!([{ "id": 15, "name": "x", "longName": "X", "foreColor": "000000", "backColor": "ffffff" }])),
    );
    // `school` queued the working answer first; put the failure in front.
    fake.answers
        .lock()
        .unwrap()
        .get_mut("getSubjects")
        .unwrap()
        .rotate_left(1);
    let subjects = client(&fake).subjects().unwrap();
    assert_eq!(subjects.len(), 1);
    let methods = fake.methods();
    assert_eq!(methods.iter().filter(|m| *m == "authenticate").count(), 2);
}

#[test]
fn a_session_that_keeps_failing_is_reported_not_retried_forever() {
    let fake = Fake::default();
    login(&fake);
    fake.error("getLatestImportTime", -8520, "not authenticated");
    let error = client(&fake).latest_import().unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisUnavailable);
    assert_eq!(
        fake.methods()
            .iter()
            .filter(|m| *m == "authenticate")
            .count(),
        2
    );
}

#[test]
fn a_date_the_school_does_not_allow_is_its_own_error() {
    let fake = Fake::default();
    school(&fake, vec![]);
    fake.answers.lock().unwrap().remove("getTimetable");
    fake.error("getTimetable", -7004, "no allowed date");
    let error = client(&fake).week("2025-01-06").unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisNotAllowed);
}

#[test]
fn the_fixed_data_is_fetched_once() {
    let fake = Fake::default();
    school(&fake, vec![]);
    let untis = client(&fake);
    untis.week("2026-12-14").unwrap();
    untis.week("2026-12-21").unwrap();
    let methods = fake.methods();
    for once in [
        "authenticate",
        "getSubjects",
        "getStatusData",
        "getTimegridUnits",
    ] {
        assert_eq!(methods.iter().filter(|m| *m == once).count(), 1, "{once}");
    }
    assert_eq!(methods.iter().filter(|m| *m == "getTimetable").count(), 2);
}

#[test]
fn the_subjects_have_their_colors() {
    let fake = Fake::default();
    school(&fake, vec![]);
    let subjects = client(&fake).subjects().unwrap();
    assert_eq!(subjects[0].long_name, "Physik Q11");
    assert_eq!(subjects[0].colors.as_ref().unwrap().back, "804040");
    assert_eq!(subjects[1].colors, None);
}

#[test]
fn the_latest_import_and_logging_out() {
    let fake = Fake::default();
    login(&fake);
    fake.on("getLatestImportTime", result(json!(1797353800502u64)));
    let untis = client(&fake);
    assert_eq!(untis.latest_import().unwrap(), 1797353800502);
    untis.disconnect();
    assert_eq!(fake.methods().last().unwrap(), "logout");
    untis.disconnect(); // nothing to say goodbye to now
    assert_eq!(fake.methods().iter().filter(|m| *m == "logout").count(), 1);
}

#[test]
fn the_password_goes_to_the_keystore_only() {
    let keystore = MemoryStore::default();
    let secrets: Option<&dyn crate::secrets::SecretStore> = Some(&keystore);
    assert_eq!(credentials::load_password(secrets, "dev1").unwrap(), None);
    credentials::store_password(secrets, "dev1", "p4ss").unwrap();
    assert_eq!(
        credentials::load_password(secrets, "dev1")
            .unwrap()
            .as_deref(),
        Some("p4ss")
    );
    assert_eq!(
        credentials::load_password(secrets, "dev2").unwrap(),
        None,
        "per device"
    );
    credentials::forget_password(secrets, "dev1").unwrap();
    assert_eq!(credentials::load_password(secrets, "dev1").unwrap(), None);

    let error = credentials::store_password(None, "dev1", "p4ss").unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::KeystoreUnavailable);
}

fn table(week_start: &str) -> WeekTable {
    let colors = Colors {
        back: "ffffff".into(),
        fore: "000000".into(),
    };
    WeekTable {
        week_start: week_start.into(),
        days: vec![Day {
            date: week_start.into(),
            lessons: vec![],
        }],
        grid: vec![],
        status_colors: StatusColors {
            cancelled: colors.clone(),
            irregular: colors,
        },
        fetched_at: 1,
    }
}

#[test]
fn the_cache_is_encrypted_and_keeps_the_newest_weeks() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = MemoryStore::default();
    let vault = Vault::open(dir.path(), "dev1", Some(&keystore), false).unwrap();
    let path = dir.path().join("untis.cache");

    assert!(
        cache::Cache::load(&path, &vault)
            .unwrap()
            .get("2026-12-14")
            .is_none()
    );

    let mut cache = cache::Cache::default();
    for week in 0..20 {
        cache.put(table(&format!("2026-{:02}-01", week + 1)));
    }
    cache.save(&path, &vault).unwrap();

    let raw = std::fs::read(&path).unwrap();
    assert!(
        !String::from_utf8_lossy(&raw).contains("week_start"),
        "not plain text"
    );

    let loaded = cache::Cache::load(&path, &vault).unwrap();
    assert!(
        loaded.get("2026-01-01").is_none(),
        "the oldest were dropped"
    );
    assert_eq!(loaded.get("2026-20-01").unwrap().fetched_at, 1);

    // Another key cannot read it: the caller deletes the file and fetches again.
    let other_dir = tempfile::tempdir().unwrap();
    let other = Vault::open(
        other_dir.path(),
        "dev2",
        Some(&MemoryStore::default()),
        false,
    )
    .unwrap();
    assert!(cache::Cache::load(&path, &other).is_err());
    cache::Cache::clear(&path);
    assert!(
        cache::Cache::load(&path, &vault)
            .unwrap()
            .get("2026-20-01")
            .is_none()
    );
}

#[test]
fn any_day_gives_its_monday() {
    for (day, monday) in [
        ("2026-12-14", "2026-12-14"),
        ("2026-12-20", "2026-12-14"),
        ("2026-12-21", "2026-12-21"),
    ] {
        assert_eq!(monday_of(day).unwrap().to_string(), monday);
    }
    assert_eq!(
        code_of(&monday_of("soon").unwrap_err()),
        ErrorCode::InvalidDate
    );
}

/// Needs the internet: the real HTTPS code against a real WebUntis, without a
/// login (it only has to answer "not authenticated").
/// `cargo test -p schoolsync-core real_server -- --ignored`
#[test]
#[ignore]
fn real_server_answers_over_https() {
    let https = transport::Https::new();
    let body = r#"{"id":"1","method":"getLatestImportTime","params":{},"jsonrpc":"2.0"}"#;
    let text = https
        .post(
            "https://my-school.webuntis.com/WebUntis/jsonrpc.do?school=my-school",
            None,
            body,
        )
        .unwrap();
    assert!(text.contains("-8520"), "{text}");
}
