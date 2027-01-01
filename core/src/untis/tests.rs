//! Against made-up answers in the shape WebUntis sends. No network.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::*;
use crate::error::{code_of, fail};
use crate::secrets::MemoryStore;
use crate::vault::Vault;

/// Answers by method, in order; the last one repeats. Remembers every call.
#[derive(Clone, Default)]
struct Fake {
    answers: Arc<Mutex<HashMap<String, VecDeque<Answer>>>>,
    calls: Arc<Mutex<Vec<Call>>>,
    /// Whose timetables were asked for.
    elements: Arc<Mutex<Vec<Value>>>,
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
        if method == "getTimetable" {
            let element = body["params"]["options"]["element"].clone();
            self.elements.lock().unwrap().push(element);
        }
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
        // As the real transport codes a failure to connect.
        next.unwrap()
            .map_err(|e| fail(ErrorCode::UntisUnavailable, e))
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
            person_id: 3514,
            class_id: 1171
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
    assert_eq!(code_of(&error), ErrorCode::UntisUnavailable);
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
    let table = client(&fake).week("2026-12-16", false).unwrap(); // a Wednesday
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
    client(&fake).week("2026-12-14", false).unwrap();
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
    let table = client(&fake).week("2026-12-14", false).unwrap();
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
    let error = client(&fake).week("2025-01-06", false).unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisNotAllowed);
}

#[test]
fn the_fixed_data_is_fetched_once() {
    let fake = Fake::default();
    school(&fake, vec![]);
    let untis = client(&fake);
    untis.week("2026-12-14", false).unwrap();
    untis.week("2026-12-21", false).unwrap();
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
        class_name: String::new(),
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
            .get("2026-12-14", false)
            .is_none()
    );

    let mut cache = cache::Cache::default();
    for week in 0..40 {
        cache.put(table(&format!("2026-{:02}-01", week + 1)), false);
    }
    cache.save(&path, &vault).unwrap();

    let raw = std::fs::read(&path).unwrap();
    assert!(
        !String::from_utf8_lossy(&raw).contains("week_start"),
        "not plain text"
    );

    let loaded = cache::Cache::load(&path, &vault).unwrap();
    assert!(
        loaded.get("2026-01-01", false).is_none(),
        "the oldest were dropped"
    );
    assert_eq!(loaded.get("2026-40-01", false).unwrap().fetched_at, 1);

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
            .get("2026-20-01", false)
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
/// `cargo test -p homeroom-core real_server -- --ignored`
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

// --- as a part of the device -------------------------------------------------

use crate::Device;

fn device(dir: &std::path::Path, keystore: Option<&Arc<MemoryStore>>, fake: &Fake) -> Device {
    let secrets = keystore.map(|k| k.clone() as Arc<dyn crate::secrets::SecretStore>);
    let device = Device::open_with(dir, "x", secrets).unwrap();
    device.use_untis_transport(Arc::new(fake.clone()));
    device
}

fn gone(fake: &Fake, method: &str) {
    fake.answers.lock().unwrap().remove(method);
    fake.down(method);
}

#[test]
fn set_up_once_then_it_works_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    school(&fake, vec![lesson(20261214, 800, 845, 15, None)]);

    let first = device(dir.path(), Some(&keystore), &fake);
    assert_eq!(first.untis_config(), None);
    assert_eq!(
        code_of(&first.untis_week("2026-12-14", false).unwrap_err()),
        ErrorCode::UntisNotSetUp
    );
    first.untis_connect(config(), "secret").unwrap();
    assert_eq!(first.untis_config().unwrap().user, "anna");
    drop(first);

    // A new run: the password comes from the keystore.
    let second = device(dir.path(), Some(&keystore), &fake);
    assert_eq!(second.untis_config().unwrap().school, "my-school");
    let week = second.untis_week("2026-12-16", false).unwrap();
    assert!(!week.stale);
    assert_eq!(week.table.days[0].lessons.len(), 1);
}

#[test]
fn the_password_is_nowhere_in_the_files() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    school(&fake, vec![]);
    let device = device(dir.path(), Some(&keystore), &fake);
    device.untis_connect(config(), "hunter2hunter2").unwrap();
    device.untis_week("2026-12-14", false).unwrap();
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap_or_default();
        assert!(!bytes.windows(14).any(|w| w == b"hunter2hunter2"));
    }
}

#[test]
fn settings_that_do_not_work_are_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    fake.error("authenticate", -8504, "bad credentials");
    let device = device(dir.path(), Some(&keystore), &fake);
    let error = device.untis_connect(config(), "wrong").unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisLoginFailed);
    assert_eq!(device.untis_config(), None);
    assert_eq!(
        credentials::load_password(Some(&*keystore), device.id()).unwrap(),
        None
    );
    let error = device.untis_connect(config(), "").unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::InvalidInput);
}

#[test]
fn without_a_keystore_nothing_is_set_up() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    login(&fake);
    let device = device(dir.path(), None, &fake);
    let error = device.untis_connect(config(), "secret").unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::KeystoreUnavailable);
    assert_eq!(device.untis_config(), None);
    assert!(
        fake.methods().contains(&"logout".to_string()),
        "the session is closed again"
    );
}

#[test]
fn offline_the_last_fetch_is_shown_as_stale() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    school(&fake, vec![lesson(20261214, 800, 845, 15, None)]);
    let device = device(dir.path(), Some(&keystore), &fake);
    device.untis_connect(config(), "secret").unwrap();

    assert_eq!(
        device.untis_cached_week("2026-12-14", false).unwrap(),
        None,
        "never fetched"
    );
    let fresh = device.untis_week("2026-12-14", false).unwrap();
    assert!(!fresh.stale);
    assert_eq!(
        device
            .untis_cached_week("2026-12-17", false)
            .unwrap()
            .unwrap(),
        fresh.table
    );

    gone(&fake, "getTimetable");
    let offline = device.untis_week("2026-12-14", false).unwrap();
    assert!(offline.stale);
    assert_eq!(offline.table, fresh.table);
    // A week never fetched has nothing to fall back on.
    let error = device.untis_week("2026-12-21", false).unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisUnavailable);
}

#[test]
fn a_login_that_stopped_working_is_not_hidden_by_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    school(&fake, vec![]);
    let first = device(dir.path(), Some(&keystore), &fake);
    first.untis_connect(config(), "secret").unwrap();
    first.untis_week("2026-12-14", false).unwrap();
    drop(first);

    // The password was changed at school.
    gone(&fake, "authenticate");
    fake.answers.lock().unwrap().remove("authenticate");
    fake.error("authenticate", -8504, "bad credentials");
    let second = device(dir.path(), Some(&keystore), &fake);
    let error = second.untis_week("2026-12-14", false).unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisLoginFailed);
    // The old weeks can still be looked at.
    assert!(
        second
            .untis_cached_week("2026-12-14", false)
            .unwrap()
            .is_some()
    );
}

#[test]
fn disconnecting_forgets_everything() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    school(&fake, vec![]);
    let device = device(dir.path(), Some(&keystore), &fake);
    device.untis_connect(config(), "secret").unwrap();
    device.untis_week("2026-12-14", false).unwrap();
    assert!(dir.path().join("untis.cache").exists());

    device.untis_disconnect().unwrap();
    assert_eq!(device.untis_config(), None);
    assert_eq!(
        credentials::load_password(Some(&*keystore), device.id()).unwrap(),
        None
    );
    assert!(!dir.path().join("untis.cache").exists());
    assert_eq!(
        code_of(&device.untis_week("2026-12-14", false).unwrap_err()),
        ErrorCode::UntisNotSetUp
    );
    assert!(fake.methods().contains(&"logout".to_string()));
    device.untis_disconnect().unwrap(); // twice is fine
}

#[test]
fn another_account_does_not_inherit_the_old_weeks() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    school(&fake, vec![]);
    let device = device(dir.path(), Some(&keystore), &fake);
    device.untis_connect(config(), "secret").unwrap();
    device.untis_week("2026-12-14", false).unwrap();
    device
        .untis_connect(
            UntisConfig {
                user: "ben".into(),
                ..config()
            },
            "other",
        )
        .unwrap();
    assert_eq!(device.untis_cached_week("2026-12-14", false).unwrap(), None);
}

#[test]
fn a_swapped_teacher_or_room_is_a_change_and_keeps_the_old_name() {
    let fake = Fake::default();
    let mut dropped = lesson(20261215, 800, 845, 15, None);
    dropped["te"] =
        json!([{ "id": 0, "name": "---", "longname": "", "orgid": 149, "orgname": "Mi" }]);
    school(&fake, vec![dropped]);

    let table = client(&fake).week("2026-12-14", false).unwrap();
    let lesson = &table.days[1].lessons[0];
    assert_eq!(lesson.status, LessonStatus::Irregular);
    assert_eq!(lesson.teachers[0].name, "---");
    assert_eq!(lesson.teachers[0].instead_of, "Mi");
    assert_eq!(lesson.rooms[0].instead_of, "");
    assert_eq!(table.class_name, "11 X");
}

#[test]
fn the_class_timetable_is_asked_for_by_the_class_and_kept_apart() {
    let fake = Fake::default();
    school(&fake, vec![lesson(20261215, 800, 845, 15, None)]);
    client(&fake).week("2026-12-14", true).unwrap();
    assert_eq!(
        fake.elements.lock().unwrap()[0],
        json!({ "id": 1171, "type": 1 })
    );

    let mut cache = cache::Cache::default();
    let mine = client(&fake).week("2026-12-14", false).unwrap();
    cache.put(mine, true);
    assert!(cache.get("2026-12-14", true).is_some());
    assert!(cache.get("2026-12-14", false).is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_goes_to_a_connected_device_only_when_its_user_takes_it() {
    use crate::{Node, NodeOptions};
    use std::time::Duration;

    async fn device(dir: &std::path::Path, name: &str) -> (Arc<Device>, Node, Fake) {
        let secrets: Option<Arc<dyn crate::secrets::SecretStore>> =
            Some(Arc::new(MemoryStore::default()));
        let device = Arc::new(Device::open_with(dir, name, secrets).unwrap());
        let fake = Fake::default();
        login(&fake);
        device.use_untis_transport(Arc::new(fake.clone()));
        let port = std::net::UdpSocket::bind("[::]:0")
            .or_else(|_| std::net::UdpSocket::bind("0.0.0.0:0"))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        device
            .update_settings(|s| {
                s.port = port;
                s.discovery = crate::DiscoveryMode::Known;
            })
            .unwrap();
        let options = NodeOptions {
            mdns: false,
            tailscale_cli: None,
            include_loopback: true,
            // Without LAN discovery, only the known addresses are left.
            fallback_delay: Duration::from_millis(100),
            ..NodeOptions::default()
        };
        let node = Node::start(device.clone(), options).await.unwrap();
        (device, node, fake)
    }

    async fn offered(device: &Device) -> share::UntisOffer {
        for _ in 0..2000 {
            if let Some(offer) = device.untis_offer() {
                return offer;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no offer arrived");
    }

    let (pc_dir, phone_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pc, pc_node, _) = device(pc_dir.path(), "PC").await;
    let (phone, phone_node, _) = device(phone_dir.path(), "Phone").await;
    let code = pc_node.pairing_code().unwrap();
    phone_node.pair(&code).await.unwrap();
    // Without LAN discovery the phone needs to be told where the PC is.
    let at = format!("127.0.0.1:{}", pc.settings().port);
    phone.add_manual_address(pc.id(), &at).unwrap();
    for _ in 0..2000 {
        if pc_node.peers().iter().any(|p| p.online) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    // An app too old for this refuses the protocol: `send_untis` tells that
    // apart from an unreachable device by the TLS alert.
    let old = crate::tls::client_config(
        &pc.identity,
        phone.identity.fingerprint,
        b"homeroom-unknown/1",
    )
    .unwrap();
    let mut client = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    client.set_default_client_config(old);
    let to = format!("127.0.0.1:{}", phone.settings().port)
        .parse()
        .unwrap();
    let error = client
        .connect(to, "homeroom.local")
        .unwrap()
        .await
        .unwrap_err();
    assert!(error.to_string().contains("error 120"), "{error}");

    // Nothing to send yet.
    let error = pc_node.send_untis(phone.id()).await.unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisNotSetUp);
    pc.untis_connect(config(), "secret").unwrap();

    // The phone has no login, so the extra is off: declined without asking.
    assert!(!phone.untis_on());
    let error = pc_node.send_untis(phone.id()).await.unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::UntisDeclined);
    assert_eq!(phone.untis_offer(), None);
    assert!(pc.untis_on(), "a login switches it on");
    phone.set_untis_on(true).unwrap();

    // Declined: nothing is kept.
    let id = phone.id().to_string();
    let send = pc_node.send_untis(&id);
    let answer = async {
        let offer = offered(&phone).await;
        assert_eq!((offer.from.as_str(), offer.user.as_str()), ("PC", "anna"));
        assert!(!offer.replaces);
        phone.untis_answer(offer.id, false).unwrap();
    };
    let (sent, ()) = tokio::join!(send, answer);
    assert_eq!(code_of(&sent.unwrap_err()), ErrorCode::UntisDeclined);
    assert_eq!(phone.untis_config(), None);
    assert_eq!(phone.untis_offer(), None);

    // Accepted: logged in, and kept in the phone's own keystore.
    let send = pc_node.send_untis(&id);
    let answer = async {
        let offer = offered(&phone).await;
        phone.untis_answer(offer.id, true).unwrap();
    };
    let (sent, ()) = tokio::join!(send, answer);
    sent.unwrap();
    assert_eq!(phone.untis_config().unwrap().user, "anna");
    assert_eq!(phone.untis_login_to_send().unwrap().password, "secret");

    // Switching off keeps the login; disconnecting leaves the extra on.
    phone.set_untis_on(false).unwrap();
    assert_eq!(phone.untis_config().unwrap().user, "anna");
    pc.untis_disconnect().unwrap();
    assert!(pc.untis_on());
    drop((pc_node, phone_node));
}

#[test]
fn ones_own_subjects_become_presets_once() {
    let dir = tempfile::tempdir().unwrap();
    let keystore = Arc::new(MemoryStore::default());
    let fake = Fake::default();
    // Only the weeks around today are looked at, so the lessons are in this one.
    let today: jiff::civil::Date = crate::time::today().parse().unwrap();
    let past_monday = i64::from(today.weekday().to_monday_zero_offset());
    let monday = today.saturating_sub(jiff::Span::new().days(past_monday));
    let number = |d: jiff::civil::Date| d.strftime("%Y%m%d").to_string().parse().unwrap();
    school(
        &fake,
        vec![
            lesson(number(monday), 800, 845, 15, None),
            lesson(number(monday.tomorrow().unwrap()), 800, 845, 15, None),
        ],
    );
    let device = device(dir.path(), Some(&keystore), &fake);
    device.untis_connect(config(), "secret").unwrap();

    assert_eq!(device.untis_add_subject_presets().unwrap(), 1);
    let presets = device.presets();
    let added: Vec<_> = presets
        .iter()
        .filter(|p| p.name.as_deref() == Some("Physik Q11"))
        .collect();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].color, "#804040");
    assert_eq!(device.untis_add_subject_presets().unwrap(), 0);
}
