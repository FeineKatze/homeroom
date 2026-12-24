//! When to remind of tasks and events, and what to tell the system so that it
//! rings with the app closed. The rules are those of `ui/src/reminders.ts`, which
//! shows the same reminders inside the app.
//!
//! [`Planner`] keeps what the system was told in step with the items. It knows
//! nothing of Android: the system is an [`AlarmSink`].

use std::collections::HashSet;

use anyhow::Result;
use jiff::{
    Span, Timestamp,
    civil::{Date, DateTime},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};

use crate::{Device, Item, PageRequest, TaskStatus, When, query::MAX_PAGE, time};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
/// Before something with a time, in minutes.
const STANDARD_MINUTES: i64 = 15;
/// On the day of something without a time, as the hour of that day.
const STANDARD_ALL_DAY_HOUR: i64 = 8;
/// How long after its time something is still worth saying.
const LATE: i64 = 15 * MINUTE;
/// The soonest ones handed to the system; Android allows an app 500.
const MOST: usize = 100;
/// More than can be due at once; older ones are forgotten.
const TOLD_KEPT: usize = 200;

/// What follows the time of a reminder when it is also to ring at the start.
pub const AND_AT_START: &str = "+start";

/// The reminder time of a setting, and whether it is also to ring at the start.
pub fn split_remind(remind: Option<&str>) -> (Option<&str>, bool) {
    match remind.and_then(|r| r.strip_suffix(AND_AT_START)) {
        Some(base) => (Some(base), true),
        None => (remind, false),
    }
}

/// The date of something without a time. It stays the same in every zone, so it
/// is read in the zone it was written in.
fn date_of_day(start: &When, tz: &TimeZone) -> Option<Date> {
    let zone = TimeZone::get(&start.tz).unwrap_or_else(|_| tz.clone());
    let at = Timestamp::from_millisecond(start.utc_ms).ok()?;
    Some(at.to_zoned_datetime(zone).date())
}

/// What a clock in `tz` shows as `local`, in Unix milliseconds.
fn on_the_clock(local: DateTime, tz: &TimeZone) -> Option<i64> {
    let at = local.to_zoned_datetime(tz.clone()).ok()?;
    Some(at.timestamp().as_millisecond())
}

/// When to remind of something, or `None` for never. `tz` is this device's zone.
/// The setting may end in [`AND_AT_START`], which does not change this time.
///
/// Days are days of the calendar, also when the clocks change: a whole day is
/// reminded of by this device's clock, and whole days before a time are the
/// same time of day.
pub fn remind_at(start: &When, remind: Option<&str>, tz: &TimeZone) -> Option<i64> {
    let remind = split_remind(remind).0.filter(|r| !r.is_empty());
    if remind == Some("off") {
        return None;
    }
    if let Some((days, hour, minute)) = remind.and_then(custom) {
        let date = if start.all_day {
            date_of_day(start, tz)?
        } else {
            Timestamp::from_millisecond(start.utc_ms)
                .ok()?
                .to_zoned_datetime(tz.clone())
                .date()
        };
        let day = date.checked_sub(Span::new().try_days(days).ok()?).ok()?;
        return on_the_clock(day.at(hour, minute, 0, 0), tz);
    }
    let minutes = match remind {
        Some(minutes) => minutes.parse::<i64>().ok()?,
        None if start.all_day => -STANDARD_ALL_DAY_HOUR * 60,
        None => STANDARD_MINUTES,
    };
    if start.all_day {
        let midnight = date_of_day(start, tz)?.at(0, 0, 0, 0);
        let span = Span::new().try_minutes(minutes).ok()?;
        return on_the_clock(midnight.checked_sub(span).ok()?, tz);
    }
    if minutes != 0 && minutes % (24 * 60) == 0 {
        let at = Timestamp::from_millisecond(start.utc_ms).ok()?;
        let local = at.to_zoned_datetime(tz.clone()).datetime();
        let span = Span::new().try_days(minutes / (24 * 60)).ok()?;
        return on_the_clock(local.checked_sub(span).ok()?, tz);
    }
    start.utc_ms.checked_sub(minutes.checked_mul(MINUTE)?)
}

/// `d2@18:00`: so many days before, at a time of day.
fn custom(remind: &str) -> Option<(i64, i8, i8)> {
    let (days, time) = remind.strip_prefix('d')?.split_once('@')?;
    let (hour, minute) = time.split_once(':')?;
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if days.is_empty() || !days.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !digits(hour, 2) || !digits(minute, 2) {
        return None;
    }
    let (hour, minute) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some((days.parse().ok()?, hour, minute))
}

/// The end of the time in which it is still worth saying: for a whole day, the
/// end of that day on this device.
fn say_until(start: &When, tz: &TimeZone) -> i64 {
    let day_ends = || {
        let next = date_of_day(start, tz)?.tomorrow().ok()?;
        on_the_clock(next.at(0, 0, 0, 0), tz)
    };
    match start.all_day {
        true => day_ends().unwrap_or(start.utc_ms + DAY),
        false => start.utc_ms + LATE,
    }
}

/// One date of one item; moving it makes it a new one.
pub fn reminder_key(item: &Item) -> String {
    let start = item.when.as_ref().map_or(0, |w| w.utc_ms);
    format!(
        "{}/{}/{start}",
        item.id,
        item.date.as_deref().unwrap_or_default()
    )
}

/// What a reminder is for: the item, when to say it, until when.
struct Reminder<'a> {
    item: &'a Item,
    at: i64,
    until: i64,
    /// The one at the start time, which an item can have besides its reminder.
    at_start: bool,
}

impl Reminder<'_> {
    fn key(&self) -> String {
        let key = reminder_key(self.item);
        if self.at_start {
            format!("{key}/start")
        } else {
            key
        }
    }

    fn alarm_id(&self) -> i32 {
        hashed(&self.name())
    }

    fn name(&self) -> String {
        let item = self.item;
        let name = format!("{}/{}", item.id, item.date.as_deref().unwrap_or_default());
        if self.at_start {
            format!("{name}/start")
        } else {
            name
        }
    }
}

fn reminders<'a>(items: &'a [Item], tz: &TimeZone) -> impl Iterator<Item = Reminder<'a>> {
    items.iter().flat_map(move |item| {
        let mut found = Vec::new();
        if let Some(start) = item.when.as_ref().filter(|_| !item.done) {
            let until = say_until(start, tz);
            let before = remind_at(start, item.remind.as_deref(), tz);
            if let Some(at) = before {
                found.push(Reminder {
                    item,
                    at,
                    until,
                    at_start: false,
                });
            }
            // Only something with a time has a start to ring at.
            let also = split_remind(item.remind.as_deref()).1 && !start.all_day;
            if also && before != Some(start.utc_ms) {
                found.push(Reminder {
                    item,
                    at: start.utc_ms,
                    until,
                    at_start: true,
                });
            }
        }
        found
    })
}

/// The tasks and events to remind of at `now`.
pub fn due_reminders<'a>(items: &'a [Item], now: i64, tz: &TimeZone) -> Vec<&'a Item> {
    reminders(items, tz)
        .filter(|r| now >= r.at && now < r.until)
        .map(|r| r.item)
        .collect()
}

/// The first moment after `now` at which another reminder becomes due.
pub fn next_reminder_at(items: &[Item], now: i64, tz: &TimeZone) -> Option<i64> {
    reminders(items, tz)
        .map(|r| r.at)
        .filter(|at| *at > now)
        .min()
}

/// The date and time of something, as the notification says it. `pattern` is a
/// date format of the settings (`DD.MM.YYYY`); anything else gives `YYYY-MM-DD`.
pub fn when_text(when: &When, pattern: &str, tz: &TimeZone) -> String {
    let Ok(instant) = Timestamp::from_millisecond(when.utc_ms) else {
        return String::new();
    };
    let zone = if when.all_day {
        TimeZone::get(&when.tz).unwrap_or_else(|_| tz.clone())
    } else {
        tz.clone()
    };
    let zoned = instant.to_zoned_datetime(zone);
    let (year, month, day) = (
        format!("{:04}", zoned.year()),
        format!("{:02}", zoned.month()),
        format!("{:02}", zoned.day()),
    );
    let pattern = match pattern {
        "DD.MM.YYYY" | "DD/MM/YYYY" | "MM/DD/YYYY" => pattern,
        _ => "YYYY-MM-DD",
    };
    let date = pattern
        .replace("YYYY", &year)
        .replace("DD", &day)
        .replace("MM", &month);
    if when.all_day {
        date
    } else {
        format!("{date}, {:02}:{:02}", zoned.hour(), zoned.minute())
    }
}

/// How far ahead reminders are looked for, in days.
pub const LOOK_AHEAD_DAYS: i64 = 60;

/// The reminder settings of this device, with what the planner remembers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReminderSettings {
    /// Whether this device reminds.
    pub on: bool,
    /// How dates are written in the notification (a date format of the settings).
    pub date_format: String,
    plan: PlannerState,
}

fn shifted(date: &str, days: i64) -> Result<String> {
    let date: Date = date.parse()?;
    Ok(date.checked_add(Span::new().days(days))?.to_string())
}

fn all_pages(mut page: impl FnMut(PageRequest) -> Result<crate::ItemPage>) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    loop {
        let offset = u32::try_from(items.len())?;
        let got = page(PageRequest {
            offset,
            limit: MAX_PAGE,
        })?;
        let empty = got.items.is_empty();
        items.extend(got.items);
        if empty || items.len() >= got.total as usize {
            return Ok(items);
        }
    }
}

/// The open tasks and the events the next days, as the app lists them.
pub fn upcoming_items(device: &Device) -> Result<Vec<Item>> {
    let today = time::today();
    let (from, to) = (shifted(&today, -1)?, shifted(&today, LOOK_AHEAD_DAYS)?);
    let mut items =
        all_pages(|page| device.list_tasks(&today, Some((&from, &to)), TaskStatus::Open, page))?;
    let events_to = shifted(&today, LOOK_AHEAD_DAYS)?;
    items.extend(all_pages(|page| {
        device.list_events(&today, &events_to, page)
    })?);
    Ok(items)
}

/// A reminder as the system is told it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    /// The same for one date of an item every time, within the system's 32 bits.
    pub id: i32,
    pub title: String,
    pub body: String,
    /// Unix milliseconds.
    pub at: i64,
    /// After this there is nothing left to say, so a late one is dropped.
    pub until: i64,
}

/// The same number for one date of an item every time.
pub fn alarm_id(item: &Item) -> i32 {
    hashed(&format!(
        "{}/{}",
        item.id,
        item.date.as_deref().unwrap_or_default()
    ))
}

fn hashed(name: &str) -> i32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.bytes() {
        hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    (hash >> 1) as i32
}

/// What the system can be told.
pub trait AlarmSink {
    /// Ring these when their time comes. Setting one again replaces it.
    fn set(&mut self, alarms: &[Alarm]) -> Result<()>;
    fn cancel(&mut self, ids: &[i32]) -> Result<()>;
    /// Say this now.
    fn show(&mut self, alarm: &Alarm) -> Result<()>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    alarm: Alarm,
    key: String,
}

/// What a [`Planner`] remembers, to be kept on the device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerState {
    kept: Vec<Kept>,
    /// What was already said, so that a restart does not say it again.
    told: Vec<String>,
}

pub struct Planner {
    state: PlannerState,
    /// Handed over since the start: a force stop or an update drops them all, so
    /// each is set once more.
    current: HashSet<i32>,
}

impl Planner {
    pub fn new(state: PlannerState) -> Self {
        Self {
            state,
            current: HashSet::new(),
        }
    }

    pub fn state(&self) -> &PlannerState {
        &self.state
    }

    /// A planner with what the device remembered of the last one.
    pub fn for_device(device: &Device) -> Self {
        Self::new(device.settings().reminders.plan)
    }

    /// [`Planner::sync`] for the items of `device`, as its settings say, and
    /// remember the result there. With reminders off nothing is wanted.
    pub fn sync_device(&mut self, device: &Device, sink: &mut dyn AlarmSink) -> Result<()> {
        let settings = device.settings().reminders;
        let tz = TimeZone::system();
        let items = if settings.on {
            upcoming_items(device)?
        } else {
            Vec::new()
        };
        let body = |item: &Item| {
            item.when
                .as_ref()
                .map(|when| when_text(when, &settings.date_format, &tz))
                .unwrap_or_default()
        };
        let now = Timestamp::now().as_millisecond();
        self.sync(&items, now, &tz, &body, sink)?;
        if settings.plan != *self.state() {
            let plan = self.state().clone();
            device.update_settings(|s| s.reminders.plan = plan)?;
        }
        Ok(())
    }

    /// Whether the system was told to ring this one at `at`.
    pub fn handed(&self, key: &str, at: i64) -> bool {
        self.state
            .kept
            .iter()
            .any(|k| k.key == key && k.alarm.at == at)
    }

    /// Make the system match `items` at `now`: set the coming reminders, cancel
    /// those that went, and say what is due and was not said yet. `body` is the
    /// text under the title. On an error nothing is remembered, so the next try
    /// does it all again. `items` empty cancels everything coming.
    pub fn sync(
        &mut self,
        items: &[Item],
        now: i64,
        tz: &TimeZone,
        body: &dyn Fn(&Item) -> String,
        sink: &mut dyn AlarmSink,
    ) -> Result<()> {
        let mut coming: Vec<Reminder> = reminders(items, tz).filter(|r| r.at > now).collect();
        coming.sort_by_key(|r| r.at);
        let wanted: Vec<Kept> = coming
            .iter()
            .take(MOST)
            .map(|r| Kept {
                alarm: Alarm {
                    id: r.alarm_id(),
                    title: r.item.title.clone(),
                    body: body(r.item),
                    at: r.at,
                    until: r.until,
                },
                key: r.key(),
            })
            .collect();
        let ids: HashSet<i32> = wanted.iter().map(|k| k.alarm.id).collect();

        // Cancelling also takes away a notification that is showing, so what has
        // rung already is left alone.
        let gone: Vec<i32> = self
            .state
            .kept
            .iter()
            .filter(|k| k.alarm.at > now && !ids.contains(&k.alarm.id))
            .map(|k| k.alarm.id)
            .collect();
        if !gone.is_empty() {
            sink.cancel(&gone)?;
        }

        let fresh: Vec<Alarm> = wanted
            .iter()
            .filter(|k| {
                let old = self.state.kept.iter().find(|o| o.alarm.id == k.alarm.id);
                !self.current.contains(&k.alarm.id) || old.is_none_or(|o| o.alarm != k.alarm)
            })
            .map(|k| k.alarm.clone())
            .collect();
        if !fresh.is_empty() {
            sink.set(&fresh)?;
        }
        self.current.extend(fresh.iter().map(|a| a.id));

        // What is due now and was neither handed over nor said.
        for r in reminders(items, tz).filter(|r| now >= r.at && now < r.until) {
            let (item, key) = (r.item, r.key());
            if self.state.told.contains(&key) || self.handed(&key, r.at) {
                continue;
            }
            let alarm = Alarm {
                id: r.alarm_id(),
                title: item.title.clone(),
                body: body(item),
                at: r.at,
                until: r.until,
            };
            // Best effort: it is tried again at the next change if it fails.
            if sink.show(&alarm).is_ok() {
                self.state.told.push(key);
            }
        }
        let over = self.state.told.len().saturating_sub(TOLD_KEPT);
        self.state.told.drain(..over);

        let mut kept: Vec<Kept> = self
            .state
            .kept
            .iter()
            .filter(|k| k.alarm.at <= now && k.alarm.until > now && !ids.contains(&k.alarm.id))
            .cloned()
            .collect();
        kept.extend(wanted);
        self.state.kept = kept;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vienna() -> TimeZone {
        TimeZone::get("Europe/Vienna").unwrap()
    }

    fn at(local: &str) -> i64 {
        let local = if local.len() == 10 {
            format!("{local}T00:00")
        } else {
            local.to_string()
        };
        let when = When::parse(&local, Some("Europe/Vienna")).unwrap();
        when.utc_ms
    }

    fn item(id: &str, start: &str, remind: Option<&str>) -> Item {
        Item {
            id: id.into(),
            date: Some(start[..10].into()),
            title: id.into(),
            when: Some(When::parse(start, Some("Europe/Vienna")).unwrap()),
            end: None,
            rrule: None,
            done: false,
            color: "#808080".into(),
            description: None,
            changed: false,
            preset: None,
            remind: remind.map(Into::into),
        }
    }

    fn due(item: &Item, now: &str) -> bool {
        !due_reminders(std::slice::from_ref(item), at(now), &vienna()).is_empty()
    }

    #[test]
    fn the_standard_reminder_is_15_minutes_before_or_08_00_for_a_whole_day() {
        let timed = item("t", "2026-12-21T17:00", None);
        assert!(!due(&timed, "2026-12-21T16:44"));
        assert!(due(&timed, "2026-12-21T16:45"));
        assert!(!due(&timed, "2026-12-21T17:20"));
        let day = item("d", "2026-12-21", None);
        assert!(!due(&day, "2026-12-21T07:59"));
        assert!(due(&day, "2026-12-21T08:00"));
        assert!(due(
            &item("d", "2026-12-21", Some("960")),
            "2026-12-20T08:00"
        ));
        assert!(!due(
            &item("t", "2026-12-21T17:00", Some("off")),
            "2026-12-21T16:50"
        ));
    }

    #[test]
    fn a_custom_reminder_and_none_for_what_is_done() {
        let essay = item("e", "2026-12-21", Some("d2@18:00"));
        assert!(!due(&essay, "2026-12-19T17:59"));
        assert!(due(&essay, "2026-12-19T18:00"));
        let mut done = essay;
        done.done = true;
        assert!(!due(&done, "2026-12-19T18:00"));
    }

    #[test]
    fn a_custom_time_of_day_keeps_its_clock_time_across_a_change_of_the_clocks() {
        // The clocks go forward on 2027-03-28.
        let essay = item("e", "2027-03-29", Some("d1@18:00"));
        let when = essay.when.as_ref().unwrap();
        assert_eq!(
            remind_at(when, Some("d1@18:00"), &vienna()),
            Some(at("2027-03-28T18:00"))
        );
        // 18:00 after the change is two hours ahead of UTC.
        let utc = Timestamp::from_millisecond(at("2027-03-28T18:00")).unwrap();
        assert_eq!(utc.to_string(), "2027-03-28T16:00:00Z");
    }

    #[test]
    fn nonsense_is_never_due() {
        for bad in ["soon", "d@18:00", "d1@1800", "d1@25:00", "d1@18:60", "1.5"] {
            let it = item("x", "2026-12-21T17:00", Some(bad));
            assert!(!due(&it, "2026-12-21T16:50"), "{bad}");
        }
    }

    #[test]
    fn the_next_reminder_is_the_earliest_one_still_to_come() {
        let items = [
            item("a", "2027-03-01T10:00", None),
            item("b", "2027-03-01T09:00", None),
            item("c", "2027-03-01T08:00", Some("off")),
        ];
        let next = |now: &str| next_reminder_at(&items, at(now), &vienna());
        assert_eq!(next("2027-03-01T07:00"), Some(at("2027-03-01T08:45")));
        assert_eq!(next("2027-03-01T08:45"), Some(at("2027-03-01T09:45")));
        assert_eq!(next("2027-03-01T09:45"), None);
    }

    #[test]
    fn the_text_gives_the_date_as_chosen_and_the_time() {
        let timed = item("t", "2026-12-21T17:05", None).when.unwrap();
        let day = item("d", "2026-12-21", None).when.unwrap();
        let text = |w: &When, p: &str| when_text(w, p, &vienna());
        assert_eq!(text(&timed, "DD.MM.YYYY"), "21.12.2026, 17:05");
        assert_eq!(text(&timed, "MM/DD/YYYY"), "12/21/2026, 17:05");
        assert_eq!(text(&timed, "system"), "2026-12-21, 17:05");
        assert_eq!(text(&day, "DD/MM/YYYY"), "21/12/2026");
    }

    #[test]
    fn an_alarm_id_is_stable_and_not_negative() {
        let a = item("math", "2027-03-01T10:00", None);
        assert_eq!(alarm_id(&a), alarm_id(&a.clone()));
        assert!(alarm_id(&a) >= 0);
        assert_ne!(
            alarm_id(&a),
            alarm_id(&item("art", "2027-03-01T10:00", None))
        );
    }

    #[derive(Default)]
    struct Fake {
        set: Vec<Vec<Alarm>>,
        cancelled: Vec<Vec<i32>>,
        shown: Vec<Alarm>,
        broken: bool,
    }

    impl AlarmSink for Fake {
        fn set(&mut self, alarms: &[Alarm]) -> Result<()> {
            if self.broken {
                return Err(anyhow::anyhow!("cannot reach the fake"));
            }
            self.set.push(alarms.to_vec());
            Ok(())
        }
        fn cancel(&mut self, ids: &[i32]) -> Result<()> {
            self.cancelled.push(ids.to_vec());
            Ok(())
        }
        fn show(&mut self, alarm: &Alarm) -> Result<()> {
            self.shown.push(alarm.clone());
            Ok(())
        }
    }

    fn sync(planner: &mut Planner, items: &[Item], now: &str, sink: &mut Fake) -> Result<()> {
        planner.sync(items, at(now), &vienna(), &|_| String::new(), sink)
    }

    const NOW: &str = "2027-03-01T07:00";

    #[test]
    fn what_is_to_come_is_handed_over_once_and_again_after_a_start() {
        let math = item("math", "2027-03-01T10:00", None);
        let mut sink = Fake::default();
        let mut planner = Planner::new(PlannerState::default());
        sync(&mut planner, std::slice::from_ref(&math), NOW, &mut sink).unwrap();
        sync(&mut planner, std::slice::from_ref(&math), NOW, &mut sink).unwrap();
        assert_eq!(sink.set.len(), 1);
        assert_eq!(sink.set[0][0].at, at("2027-03-01T09:45"));
        assert_eq!(sink.set[0][0].title, "math");
        // A new start with what was kept.
        let mut later = Planner::new(planner.state().clone());
        sync(&mut later, &[math], NOW, &mut sink).unwrap();
        assert_eq!(sink.set.len(), 2);
    }

    #[test]
    fn a_change_is_set_again_and_what_is_gone_or_done_is_cancelled() {
        let mut sink = Fake::default();
        let mut planner = Planner::new(PlannerState::default());
        let math = item("math", "2027-03-01T10:00", None);
        let id = alarm_id(&math);
        sync(&mut planner, &[math], NOW, &mut sink).unwrap();
        let moved = item("math", "2027-03-01T11:00", None);
        sync(&mut planner, std::slice::from_ref(&moved), NOW, &mut sink).unwrap();
        assert_eq!(sink.set[1][0].at, at("2027-03-01T10:45"));
        let mut done = moved;
        done.done = true;
        sync(&mut planner, &[done], NOW, &mut sink).unwrap();
        assert_eq!(sink.cancelled, vec![vec![id]]);
        sync(
            &mut planner,
            &[item("math", "2027-03-01T10:00", None)],
            NOW,
            &mut sink,
        )
        .unwrap();
        sync(&mut planner, &[], NOW, &mut sink).unwrap();
        assert_eq!(sink.cancelled, vec![vec![id], vec![id]]);
    }

    #[test]
    fn one_that_has_rung_is_not_cancelled_and_not_said_again() {
        let math = item("math", "2027-03-01T10:00", None);
        let mut sink = Fake::default();
        let mut planner = Planner::new(PlannerState::default());
        sync(&mut planner, std::slice::from_ref(&math), NOW, &mut sink).unwrap();
        sync(
            &mut planner,
            std::slice::from_ref(&math),
            "2027-03-01T09:50",
            &mut sink,
        )
        .unwrap();
        assert!(sink.cancelled.is_empty());
        assert!(sink.shown.is_empty(), "the system rang it");
        assert!(planner.handed(&reminder_key(&math), at("2027-03-01T09:45")));
    }

    #[test]
    fn what_is_due_and_was_not_handed_over_is_said_once() {
        let math = item("math", "2027-03-01T10:00", None);
        let mut sink = Fake::default();
        let mut planner = Planner::new(PlannerState::default());
        // Made when its reminder time had passed.
        sync(
            &mut planner,
            std::slice::from_ref(&math),
            "2027-03-01T09:50",
            &mut sink,
        )
        .unwrap();
        sync(
            &mut planner,
            std::slice::from_ref(&math),
            "2027-03-01T09:51",
            &mut sink,
        )
        .unwrap();
        assert_eq!(sink.shown.len(), 1);
        let mut restarted = Planner::new(planner.state().clone());
        sync(&mut restarted, &[math], "2027-03-01T09:52", &mut sink).unwrap();
        assert_eq!(sink.shown.len(), 1);
        assert!(sink.set.is_empty());
    }

    #[test]
    fn a_failure_remembers_nothing_so_the_next_try_does_it_all() {
        let math = item("math", "2027-03-01T10:00", None);
        let mut sink = Fake {
            broken: true,
            ..Fake::default()
        };
        let mut planner = Planner::new(PlannerState::default());
        assert!(sync(&mut planner, std::slice::from_ref(&math), NOW, &mut sink).is_err());
        assert_eq!(planner.state(), &PlannerState::default());
        assert!(!planner.handed(&reminder_key(&math), at("2027-03-01T09:45")));
        sink.broken = false;
        sync(&mut planner, &[math], NOW, &mut sink).unwrap();
        assert_eq!(sink.set.len(), 1);
    }

    #[test]
    fn only_the_soonest_are_handed_over() {
        let items: Vec<Item> = (0..MOST + 20)
            .map(|i| {
                item(
                    &format!("n{i}"),
                    &format!("2027-04-01T{:02}:{:02}", 9 + i / 60, i % 60),
                    None,
                )
            })
            .collect();
        let mut sink = Fake::default();
        let mut planner = Planner::new(PlannerState::default());
        sync(&mut planner, &items, NOW, &mut sink).unwrap();
        assert_eq!(sink.set[0].len(), MOST);
    }

    #[test]
    fn the_state_can_be_stored() {
        let mut planner = Planner::new(PlannerState::default());
        let mut sink = Fake::default();
        sync(
            &mut planner,
            &[item("math", "2027-03-01T10:00", None)],
            NOW,
            &mut sink,
        )
        .unwrap();
        let json = serde_json::to_string(planner.state()).unwrap();
        assert_eq!(
            serde_json::from_str::<PlannerState>(&json).unwrap(),
            *planner.state()
        );
    }

    #[test]
    fn also_at_the_start() {
        let tz = vienna();
        let start = at("2027-05-10T10:00");
        let timed = item("t", "2027-05-10T10:00", Some("30+start"));
        let list = [timed.clone()];
        let times: Vec<i64> = reminders(&list, &tz).map(|r| r.at).collect();
        assert_eq!(times, vec![start - 30 * MINUTE, start]);
        // The standard time, and only the start.
        let plain = [item("t", "2027-05-10T10:00", Some("+start"))];
        let times: Vec<i64> = reminders(&plain, &tz).map(|r| r.at).collect();
        assert_eq!(times, vec![start - 15 * MINUTE, start]);
        let only = [item("t", "2027-05-10T10:00", Some("off+start"))];
        let times: Vec<i64> = reminders(&only, &tz).map(|r| r.at).collect();
        assert_eq!(times, vec![start]);
        // Both at one time are one.
        let same = [item("t", "2027-05-10T10:00", Some("0+start"))];
        assert_eq!(reminders(&same, &tz).count(), 1);
        // Nothing at the start of a day.
        let all_day = [item("a", "2027-05-10", Some("off+start"))];
        assert_eq!(reminders(&all_day, &tz).count(), 0);
        // The two have their own alarm and key.
        let both: Vec<_> = reminders(&list, &tz).collect();
        assert_ne!(both[0].alarm_id(), both[1].alarm_id());
        assert_ne!(both[0].key(), both[1].key());
        assert_eq!(both[0].alarm_id(), alarm_id(&timed));
        assert_eq!(both[0].key(), reminder_key(&timed));
    }

    #[test]
    fn both_reminders_are_planned_and_said() {
        let tz = vienna();
        let list = [item("t", "2027-05-10T10:00", Some("30+start"))];
        let mut sink = Fake::default();
        let mut planner = Planner::new(PlannerState::default());
        let body = |_: &Item| String::new();
        planner
            .sync(&list, at("2027-05-10T09:00"), &tz, &body, &mut sink)
            .unwrap();
        assert_eq!(sink.set[0].len(), 2);
        // The system rings what was handed to it.
        planner
            .sync(&list, at("2027-05-10T10:00"), &tz, &body, &mut sink)
            .unwrap();
        assert!(sink.shown.is_empty());
        // Without that, both are said once.
        let mut late = Planner::new(PlannerState::default());
        late.sync(&list, at("2027-05-10T10:00"), &tz, &body, &mut sink)
            .unwrap();
        assert_eq!(sink.shown.len(), 2);
        late.sync(&list, at("2027-05-10T10:01"), &tz, &body, &mut sink)
            .unwrap();
        assert_eq!(sink.shown.len(), 2);
    }

    #[test]
    fn a_device_is_planned_from_its_own_items_and_settings() {
        let dir = tempfile::TempDir::new().unwrap();
        let device = Device::open(dir.path(), "test").unwrap();
        let tomorrow = shifted(&time::today(), 1).unwrap();
        device
            .add_event(crate::NewEvent {
                title: "Exam",
                start: When::parse(&format!("{tomorrow}T10:00"), None).unwrap(),
                end: None,
                rrule: None,
                color: None,
                description: None,
                preset: None,
            })
            .unwrap();
        let mut sink = Fake::default();
        // Off: nothing is wanted.
        let mut planner = Planner::for_device(&device);
        planner.sync_device(&device, &mut sink).unwrap();
        assert!(sink.set.is_empty());

        device
            .update_settings(|s| {
                s.reminders.on = true;
                s.reminders.date_format = "DD.MM.YYYY".into();
            })
            .unwrap();
        planner.sync_device(&device, &mut sink).unwrap();
        assert_eq!(sink.set.len(), 1);
        let alarm = sink.set[0][0].clone();
        assert_eq!(alarm.title, "Exam");
        let day = tomorrow.split('-').rev().collect::<Vec<_>>().join(".");
        assert_eq!(alarm.body, format!("{day}, 10:00"));

        // What it remembers is on the device: a new start does not set it again
        // before it must, but does once, as every start does.
        let mut restarted = Planner::for_device(&device);
        assert!(restarted.handed(
            &reminder_key(&upcoming_items(&device).unwrap()[0]),
            alarm.at
        ));
        restarted.sync_device(&device, &mut sink).unwrap();
        assert_eq!(sink.set.len(), 2);

        // Switched off again: the coming one is cancelled.
        device.update_settings(|s| s.reminders.on = false).unwrap();
        restarted.sync_device(&device, &mut sink).unwrap();
        assert_eq!(sink.cancelled, vec![vec![alarm.id]]);
    }
}
