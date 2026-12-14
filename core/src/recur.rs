//! Repeating tasks and events, expanded when they are shown.
//!
//! The document stores the series, plus separate records for what differs on
//! one date: an [`Exception`], or a task ticked off. An occurrence is named by
//! the date the rule gives it, in the series' own time zone, even if an
//! exception moves it elsewhere.
//!
//! Rules are expanded in wall-clock time and each result converted on its own,
//! so that 09:00 stays 09:00 across clock changes, and a time that a change
//! skips still yields an occurrence.

use anyhow::{Result, anyhow};
use jiff::{Timestamp, ToSpan, civil::Date, civil::DateTime, tz::TimeZone};
use rrule::RRuleSet;
use serde::{Deserialize, Serialize};

use crate::{
    doc::{CalendarEvent, Task},
    time::When,
};

/// What is different about one occurrence of a series.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exception {
    #[serde(default)]
    pub cancelled: bool,
    /// Moved to another time.
    #[serde(default)]
    pub start: Option<When>,
    #[serde(default)]
    pub end: Option<When>,
    #[serde(default)]
    pub title: Option<String>,
    /// This date has no end, although the series has one.
    #[serde(default)]
    pub no_end: bool,
    /// As stored: a color, possibly following a preset.
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

impl Exception {
    /// Whether the occurrence differs from the series, apart from cancelling.
    pub(crate) fn changes(&self) -> bool {
        self.start.is_some()
            || self.end.is_some()
            || self.title.is_some()
            || self.color.is_some()
            || self.description.is_some()
            || self.no_end
    }
}

/// One line of the agenda: a one-off record, or one occurrence of a series.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Item {
    pub id: String,
    /// Which occurrence; `None` for something that does not repeat.
    pub date: Option<String>,
    pub title: String,
    /// The due time of a task, or the start of an event.
    pub when: Option<When>,
    pub end: Option<When>,
    pub rrule: Option<String>,
    pub done: bool,
    /// `#rrggbb`.
    pub color: String,
    pub description: Option<String>,
    /// An exception changed this occurrence.
    pub changed: bool,
    /// The preset the color comes from.
    pub preset: Option<String>,
    /// When to remind of an event; `None` for the standard time.
    pub remind: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Agenda {
    pub tasks: Vec<Item>,
    pub events: Vec<Item>,
}

/// The per-date records of the document.
pub(crate) trait Records {
    fn exceptions(&self, id: &str) -> Vec<(Date, Exception)>;
    fn done_on(&self, id: &str, date: Date) -> bool;
    /// The color and preset a stored color stands for.
    fn resolve_color(&self, stored: &str) -> (String, Option<String>);
}

/// How far back an unfinished repeating task is still shown.
const OVERDUE_DAYS: i64 = 7;
/// How far ahead to look for occurrences; more than a year, for yearly rules.
const TASK_HORIZON_DAYS: i64 = 800;
const EVENT_HORIZON_DAYS: i64 = 60;
const EVENTS_PER_SERIES: usize = 5;
/// A stop for rules that would run for ever.
const MAX_STEPS: usize = 100_000;

fn civil(when: &When) -> Result<DateTime> {
    let zone = TimeZone::get(&when.tz)?;
    Ok(Timestamp::from_millisecond(when.utc_ms)?
        .to_zoned_datetime(zone)
        .datetime())
}

/// The date of a moment in its own zone.
pub(crate) fn date_of(when: &When) -> Option<Date> {
    civil(when).ok().map(|d| d.date())
}

fn compact(d: DateTime) -> String {
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}",
        d.year(),
        d.month(),
        d.day(),
        d.hour(),
        d.minute(),
        d.second()
    )
}

/// `UNTIL` is a UTC instant or a date; expansion works in wall-clock time.
fn wall_clock_until(value: &str, zone: &TimeZone) -> String {
    if value.len() == 8 {
        return format!("{value}T235959Z");
    }
    let Some(utc) = value.strip_suffix('Z') else {
        return format!("{value}Z");
    };
    DateTime::strptime("%Y%m%dT%H%M%S", utc)
        .and_then(|d| d.to_zoned_datetime(TimeZone::UTC))
        .map(|z| {
            format!(
                "{}Z",
                compact(z.timestamp().to_zoned_datetime(zone.clone()).datetime())
            )
        })
        .unwrap_or_else(|_| value.to_string())
}

/// The rule, anchored at `start`'s wall-clock time, which is labelled as UTC.
pub(crate) fn rule_set(start: &When, rule: &str) -> Result<RRuleSet> {
    let zone = TimeZone::get(&start.tz)?;
    let rule: Vec<String> = rule
        .split(';')
        .map(|part| match part.strip_prefix("UNTIL=") {
            Some(until) => format!("UNTIL={}", wall_clock_until(until, &zone)),
            None => part.to_string(),
        })
        .collect();
    format!(
        "DTSTART:{}Z\nRRULE:{}",
        compact(civil(start)?),
        rule.join(";")
    )
    .parse::<RRuleSet>()
    .map_err(|e| anyhow!("invalid RRULE: {e}"))
}

/// The occurrences whose date lies in `from..=to`, oldest first, as their date
/// and time.
pub(crate) fn occurrences(
    start: &When,
    rule: &str,
    from: Date,
    to: Date,
) -> Result<Vec<(Date, When)>> {
    let set = rule_set(start, rule)?.limit();
    let zone = TimeZone::get(&start.tz)?;
    let mut found = Vec::new();
    for at in (&set).into_iter().take(MAX_STEPS) {
        let local = Timestamp::from_second(at.timestamp())?
            .to_zoned_datetime(TimeZone::UTC)
            .datetime();
        if local.date() > to {
            break;
        }
        if local.date() >= from {
            let utc_ms = local
                .to_zoned_datetime(zone.clone())?
                .timestamp()
                .as_millisecond();
            let when = When {
                utc_ms,
                tz: start.tz.clone(),
                all_day: start.all_day,
            };
            found.push((local.date(), when));
        }
    }
    Ok(found)
}

fn shift(date: Date, days: i64) -> Date {
    date.saturating_add(days.days())
}

/// The end of an occurrence that starts at `start`, keeping the series' length.
pub(crate) fn end_of(series_start: &When, series_end: &When, start: &When) -> Option<When> {
    let utc_ms = if series_start.all_day {
        // Whole days: a clock change must not move the end to another date.
        let length = date_of(series_start)?.until(date_of(series_end)?).ok()?;
        let day = shift(date_of(start)?, length.get_days().into());
        day.at(0, 0, 0, 0)
            .to_zoned_datetime(TimeZone::get(&start.tz).ok()?)
            .ok()?
            .timestamp()
            .as_millisecond()
    } else {
        start.utc_ms + (series_end.utc_ms - series_start.utc_ms)
    };
    Some(When {
        utc_ms,
        tz: series_end.tz.clone(),
        all_day: series_end.all_day,
    })
}

pub(crate) struct Series<'a> {
    id: &'a str,
    title: &'a str,
    start: &'a When,
    end: Option<&'a When>,
    rrule: &'a str,
    color: &'a str,
    preset: Option<&'a str>,
    description: Option<&'a str>,
    remind: Option<&'a str>,
}

/// The occurrences shown in `from..=to`, with exceptions applied. A moved
/// occurrence counts where it has moved to.
pub(crate) fn expand(
    series: &Series<'_>,
    records: &impl Records,
    from: Date,
    to: Date,
) -> Result<Vec<Item>> {
    let item = |date: Date, when: When, exception: Option<&Exception>| {
        let moved = exception.and_then(|e| e.start.clone());
        let end = exception.and_then(|e| e.end.clone()).or_else(|| {
            if exception.is_some_and(|e| e.no_end) {
                return None;
            }
            let start = moved.as_ref().unwrap_or(&when);
            end_of(series.start, series.end?, start)
        });
        let (color, preset) = match exception.and_then(|e| e.color.as_deref()) {
            Some(own) => records.resolve_color(own),
            None => (series.color.into(), series.preset.map(Into::into)),
        };
        Item {
            id: series.id.into(),
            date: Some(date.to_string()),
            title: exception
                .and_then(|e| e.title.clone())
                .unwrap_or_else(|| series.title.into()),
            when: Some(moved.unwrap_or(when)),
            end,
            rrule: Some(series.rrule.into()),
            done: records.done_on(series.id, date),
            color,
            preset,
            description: exception
                .and_then(|e| e.description.clone())
                .or_else(|| series.description.map(Into::into)),
            changed: exception.is_some_and(Exception::changes),
            remind: series.remind.map(Into::into),
        }
    };
    let shown = |i: &Item| {
        i.when
            .as_ref()
            .and_then(date_of)
            .is_some_and(|d| d >= from && d <= to)
    };

    let exceptions = records.exceptions(series.id);
    let mut items: Vec<Item> = occurrences(series.start, series.rrule, from, to)?
        .into_iter()
        .filter_map(|(date, when)| {
            let exception = exceptions.iter().find(|(d, _)| *d == date).map(|(_, e)| e);
            if exception.is_some_and(|e| e.cancelled) {
                return None;
            }
            Some(item(date, when, exception))
        })
        .filter(shown)
        .collect();
    // Moved into the range from a date outside it.
    for (date, exception) in &exceptions {
        if (*date < from || *date > to)
            && !exception.cancelled
            && let Some(start) = &exception.start
            // The series may have been moved since, leaving this date behind.
            && !occurrences(series.start, series.rrule, *date, *date)?.is_empty()
        {
            let moved = item(*date, start.clone(), Some(exception));
            if shown(&moved) {
                items.push(moved);
            }
        }
    }
    items.sort_by_key(|i| i.when.as_ref().map(|w| w.utc_ms));
    Ok(items)
}

fn one_off(id: &str, title: &str, when: Option<When>) -> Item {
    Item {
        id: id.into(),
        date: None,
        title: title.into(),
        when,
        end: None,
        rrule: None,
        done: false,
        color: String::new(),
        preset: None,
        description: None,
        changed: false,
        remind: None,
    }
}

pub(crate) fn task_series(task: &Task) -> Option<Series<'_>> {
    let (rrule, due) = task.rrule.as_deref().zip(task.due.as_ref())?;
    Some(Series {
        id: &task.id,
        title: &task.title,
        start: due,
        end: None,
        rrule,
        color: &task.color,
        preset: task.preset.as_deref(),
        description: task.description.as_deref(),
        remind: task.remind.as_deref(),
    })
}

pub(crate) fn event_series(event: &CalendarEvent) -> Option<Series<'_>> {
    Some(Series {
        id: &event.id,
        title: &event.title,
        start: &event.start,
        end: event.end.as_ref(),
        rrule: event.rrule.as_deref()?,
        color: &event.color,
        preset: event.preset.as_deref(),
        description: event.description.as_deref(),
        remind: event.remind.as_deref(),
    })
}

/// The line for a record that does not repeat.
pub(crate) fn single_task(task: &Task) -> Item {
    Item {
        done: task.done,
        rrule: task.rrule.clone(),
        color: task.color.clone(),
        preset: task.preset.clone(),
        description: task.description.clone(),
        remind: task.remind.clone(),
        ..one_off(&task.id, &task.title, task.due.clone())
    }
}

pub(crate) fn single_event(event: &CalendarEvent) -> Item {
    Item {
        end: event.end.clone(),
        rrule: event.rrule.clone(),
        color: event.color.clone(),
        preset: event.preset.clone(),
        description: event.description.clone(),
        remind: event.remind.clone(),
        ..one_off(&event.id, &event.title, Some(event.start.clone()))
    }
}

/// What to show on `today`.
///
/// Every one-off record is listed. A repeating task shows what was left undone
/// in the past week, then the next occurrence (and the one after it once that
/// is done). A repeating event shows its next few occurrences.
pub(crate) fn agenda(
    tasks: &[Task],
    events: &[CalendarEvent],
    records: &impl Records,
    today: Date,
) -> Agenda {
    let mut agenda = Agenda::default();
    for task in tasks {
        let series = task_series(task);
        let (from, to) = (shift(today, -OVERDUE_DAYS), shift(today, TASK_HORIZON_DAYS));
        // A rule that cannot be expanded leaves the task listed once.
        match series.map(|s| expand(&s, records, from, to)) {
            Some(Ok(items)) => {
                for item in items {
                    let past = item
                        .when
                        .as_ref()
                        .and_then(date_of)
                        .is_some_and(|d| d < today);
                    if past {
                        if !item.done {
                            agenda.tasks.push(item);
                        }
                        continue;
                    }
                    let done = item.done;
                    agenda.tasks.push(item);
                    if !done {
                        break;
                    }
                }
            }
            _ => agenda.tasks.push(single_task(task)),
        }
    }
    for event in events {
        let series = event_series(event);
        let to = shift(today, EVENT_HORIZON_DAYS);
        match series.map(|s| expand(&s, records, today, to)) {
            Some(Ok(items)) => agenda
                .events
                .extend(items.into_iter().take(EVENTS_PER_SERIES)),
            _ => agenda.events.push(single_event(event)),
        }
    }
    agenda
        .events
        .sort_by_key(|i| i.when.as_ref().map(|w| w.utc_ms));
    agenda
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Change,
        doc::{NewEvent, NewTask, TaskDoc},
    };

    fn at(local: &str) -> When {
        When::parse(local, Some("Europe/Berlin")).unwrap()
    }

    fn day(s: &str) -> Date {
        s.parse().unwrap()
    }

    fn shown(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .map(|i| {
                i.when
                    .as_ref()
                    .unwrap()
                    .display()
                    .replace(" Europe/Berlin", "")
            })
            .collect()
    }

    fn dates(start: &str, rule: &str, from: &str, to: &str) -> Vec<String> {
        occurrences(&at(start), rule, day(from), day(to))
            .unwrap()
            .into_iter()
            .map(|(_, w)| w.display().replace(" Europe/Berlin", ""))
            .collect()
    }

    #[test]
    fn the_wall_clock_time_survives_clock_changes() {
        // Berlin springs forward on 2027-03-28.
        assert_eq!(
            dates(
                "2027-03-22T09:00",
                "FREQ=WEEKLY",
                "2027-03-22",
                "2027-04-05"
            ),
            ["2027-03-22 09:00", "2027-03-29 09:00", "2027-04-05 09:00"]
        );
        // 02:30 does not exist that night, but the day is not lost.
        assert_eq!(
            dates("2027-03-27T02:30", "FREQ=DAILY", "2027-03-27", "2027-03-29"),
            ["2027-03-27 02:30", "2027-03-28 03:30", "2027-03-29 02:30"]
        );
    }

    #[test]
    fn count_until_and_short_months_end_where_they_should() {
        assert_eq!(
            dates(
                "2027-01-31",
                "FREQ=MONTHLY;COUNT=3",
                "2027-01-01",
                "2028-01-01"
            ),
            ["2027-01-31", "2027-03-31", "2027-05-31"]
        );
        // 08:00 UTC is 09:00 in Berlin: the last one is included.
        assert_eq!(
            dates(
                "2027-01-04T09:00",
                "FREQ=WEEKLY;UNTIL=20270118T080000Z",
                "2027-01-01",
                "2027-12-31"
            )
            .len(),
            3
        );
        assert_eq!(
            dates(
                "2027-01-04",
                "FREQ=DAILY;UNTIL=20270106",
                "2027-01-01",
                "2027-12-31"
            )
            .len(),
            3
        );
        // A series that began long ago still reaches the present.
        assert_eq!(
            dates("2000-01-01", "FREQ=DAILY", "2027-05-05", "2027-05-05"),
            ["2027-05-05"]
        );
    }

    #[test]
    fn exceptions_cancel_move_and_rename_single_dates() {
        let mut doc = TaskDoc::new();
        let lecture = doc
            .add_event(NewEvent {
                color: None,
                preset: None,
                description: None,
                title: "lecture",
                start: at("2027-01-04T09:00"),
                end: Some(at("2027-01-04T10:30")),
                rrule: Some("FREQ=WEEKLY"),
            })
            .unwrap();
        doc.set_cancelled(&lecture.id, day("2027-01-11"), true)
            .unwrap();
        let moved = Change {
            start: Some("2027-01-19T14:00"),
            title: Some("lecture (moved)"),
            ..Change::default()
        };
        doc.edit_occurrence(&lecture.id, day("2027-01-18"), &moved)
            .unwrap();
        // Not a date of the series.
        assert!(
            doc.set_cancelled(&lecture.id, day("2027-01-12"), true)
                .is_err()
        );

        let events = doc.agenda(day("2027-01-04")).events;

        assert_eq!(
            shown(&events)[..3],
            ["2027-01-04 09:00", "2027-01-19 14:00", "2027-01-25 09:00"]
        );
        assert_eq!(events.len(), EVENTS_PER_SERIES);
        assert_eq!(events[1].title, "lecture (moved)");
        assert_eq!(events[1].date.as_deref(), Some("2027-01-18"));
        assert_eq!(events[1].end, Some(at("2027-01-19T15:30")));
        assert!(events[1].changed && !events[0].changed);

        doc.set_cancelled(&lecture.id, day("2027-01-11"), false)
            .unwrap();
        assert_eq!(doc.agenda(day("2027-01-04")).events[1].title, "lecture");
    }

    #[test]
    fn an_occurrence_moved_into_view_from_outside_is_shown() {
        let mut doc = TaskDoc::new();
        let exam = doc
            .add_event(NewEvent {
                color: None,
                preset: None,
                description: None,
                title: "club",
                start: at("2027-01-04T17:00"),
                end: None,
                rrule: Some("FREQ=WEEKLY"),
            })
            .unwrap();
        let earlier = Change {
            start: Some("2027-01-12T17:00"),
            ..Change::default()
        };
        doc.edit_occurrence(&exam.id, day("2027-06-07"), &earlier)
            .unwrap();
        let events = doc.agenda(day("2027-01-12")).events;
        assert_eq!(events[0].date.as_deref(), Some("2027-06-07"));
    }

    #[test]
    fn repeating_tasks_are_ticked_off_per_date() {
        let mut doc = TaskDoc::new();
        let task = doc
            .add(NewTask {
                color: None,
                preset: None,
                description: None,
                title: "vocabulary",
                due: Some(at("2027-01-04")),
                rrule: Some("FREQ=DAILY"),
            })
            .unwrap();
        let today = day("2027-01-06");

        // Two days overdue, and today's.
        let open = doc.agenda(today).tasks;
        assert_eq!(shown(&open), ["2027-01-04", "2027-01-05", "2027-01-06"]);

        doc.set_occurrence_done(&task.id, day("2027-01-04"), true)
            .unwrap();
        doc.set_occurrence_done(&task.id, today, true).unwrap();
        let items = doc.agenda(today).tasks;
        // Today's stays, ticked, and tomorrow's appears.
        assert_eq!(shown(&items), ["2027-01-05", "2027-01-06", "2027-01-07"]);
        assert_eq!(
            items.iter().map(|i| i.done).collect::<Vec<_>>(),
            [false, true, false]
        );
        // The series as a whole cannot be ticked.
        assert!(doc.set_done(&task.id, true).is_err());
    }

    #[test]
    fn per_date_records_sync_and_go_with_their_series() {
        let mut a = TaskDoc::new();
        let task = a
            .add(NewTask {
                color: None,
                preset: None,
                description: None,
                title: "read",
                due: Some(at("2027-01-04")),
                rrule: Some("FREQ=DAILY"),
            })
            .unwrap();
        let mut b = a.fork();
        // Both devices tick different dates while apart.
        a.set_occurrence_done(&task.id, day("2027-01-04"), true)
            .unwrap();
        b.set_occurrence_done(&task.id, day("2027-01-05"), true)
            .unwrap();
        a.merge(&mut b).unwrap();
        assert!(a.done_on(&task.id, day("2027-01-04")));
        assert!(a.done_on(&task.id, day("2027-01-05")));

        a.delete(&task.id).unwrap();
        assert!(!a.done_on(&task.id, day("2027-01-04")));
        assert!(a.agenda(day("2027-01-06")).tasks.is_empty());
    }

    #[test]
    fn a_repeating_task_needs_a_date() {
        let mut doc = TaskDoc::new();
        let task = NewTask {
            color: None,
            preset: None,
            description: None,
            title: "when?",
            due: None,
            rrule: Some("FREQ=DAILY"),
        };
        assert!(doc.add(task).is_err());
        assert!(doc.tasks().is_empty());
    }
}
