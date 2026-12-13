//! Lists a page at a time, over a range of dates. See also the agenda in
//! `recur.rs`, which is what a task list without a range is made from.

use anyhow::Result;
use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

use crate::{
    doc::{CalendarEvent, Task},
    error::{ErrorCode, fail},
    recur::{self, Item, Records},
};

/// The longest range one query may cover, a little over three years.
const MAX_RANGE_DAYS: i64 = 1100;
pub const MAX_PAGE: u32 = 500;

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    #[default]
    All,
    Open,
    Done,
}

/// Part of a list.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemPage {
    pub items: Vec<Item>,
    /// How many there are in all, not only on this page.
    pub total: u32,
}

/// Which part of a list.
#[derive(Clone, Copy, Debug)]
pub struct PageRequest {
    pub offset: u32,
    /// 1 to [`MAX_PAGE`].
    pub limit: u32,
}

/// Both ends included.
#[derive(Clone, Copy, Debug)]
pub struct DateRange {
    pub from: Date,
    pub to: Date,
}

impl DateRange {
    fn check(&self) -> Result<()> {
        let days = self.from.duration_until(self.to).as_hours() / 24;
        if !(0..=MAX_RANGE_DAYS).contains(&days) {
            return Err(fail(
                ErrorCode::InvalidRange,
                format!("a range runs forwards, over at most {MAX_RANGE_DAYS} days"),
            ));
        }
        Ok(())
    }

    fn holds(&self, date: Date) -> bool {
        date >= self.from && date <= self.to
    }
}

/// By time, undated last. Stable, so equal ones keep the order they came in.
fn page(mut items: Vec<Item>, request: PageRequest) -> Result<ItemPage> {
    if request.limit == 0 || request.limit > MAX_PAGE {
        return Err(fail(
            ErrorCode::InvalidRange,
            format!("a page holds 1 to {MAX_PAGE} entries"),
        ));
    }
    items.sort_by_key(|i| i.when.as_ref().map_or(i64::MAX, |w| w.utc_ms));
    let total = items.len() as u32;
    let items = items
        .into_iter()
        .skip(request.offset as usize)
        .take(request.limit as usize)
        .collect();
    Ok(ItemPage { items, total })
}

/// With a range: everything due in it, every date of a series included, and no
/// undated tasks. Without: what is current on `today`.
pub(crate) fn tasks(
    tasks: &[Task],
    records: &impl Records,
    today: Date,
    range: Option<DateRange>,
    status: TaskStatus,
    request: PageRequest,
) -> Result<ItemPage> {
    let mut items = match range {
        None => recur::agenda(tasks, &[], records, today).tasks,
        Some(range) => {
            range.check()?;
            tasks
                .iter()
                .flat_map(|task| {
                    match recur::task_series(task)
                        .map(|s| recur::expand(&s, records, range.from, range.to))
                    {
                        Some(Ok(items)) => items,
                        _ => {
                            let due = task.due.as_ref().and_then(recur::date_of);
                            due.filter(|d| range.holds(*d))
                                .map(|_| recur::single_task(task))
                                .into_iter()
                                .collect()
                        }
                    }
                })
                .collect()
        }
    };
    match status {
        TaskStatus::All => {}
        TaskStatus::Open => items.retain(|i| !i.done),
        TaskStatus::Done => items.retain(|i| i.done),
    }
    page(items, request)
}

/// Every event that touches the range: one that began earlier and is still going
/// on is included.
pub(crate) fn events(
    events: &[CalendarEvent],
    records: &impl Records,
    range: DateRange,
    request: PageRequest,
) -> Result<ItemPage> {
    range.check()?;
    let days = |start: &Item| -> i64 {
        let dates = start
            .when
            .as_ref()
            .and_then(recur::date_of)
            .zip(start.end.as_ref().and_then(recur::date_of));
        dates.map_or(0, |(a, b)| a.duration_until(b).as_hours() / 24)
    };
    let mut items = Vec::new();
    for event in events {
        let single = recur::single_event(event);
        match recur::event_series(event) {
            Some(series) => {
                // Look back far enough for the longest occurrence.
                let longest = records
                    .exceptions(&event.id)
                    .iter()
                    .filter_map(|(_, e)| {
                        let start = e.start.as_ref().and_then(recur::date_of)?;
                        let end = e.end.as_ref().and_then(recur::date_of)?;
                        Some(start.duration_until(end).as_hours() / 24)
                    })
                    .fold(days(&single), i64::max);
                let from = range.from.saturating_sub(longest.days());
                match recur::expand(&series, records, from, range.to) {
                    Ok(found) => items.extend(found),
                    // A rule that cannot be expanded leaves the event once.
                    Err(_) => items.push(single),
                }
            }
            None => items.push(single),
        }
    }
    items.retain(|i| {
        let start = i.when.as_ref().and_then(recur::date_of);
        let end = i.end.as_ref().and_then(recur::date_of).or(start);
        start.is_some_and(|s| s <= range.to) && end.is_some_and(|e| e >= range.from)
    });
    page(items, request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        doc::{NewEvent, NewTask, TaskDoc},
        time::When,
    };

    fn at(local: &str) -> When {
        When::parse(local, Some("Europe/Berlin")).unwrap()
    }

    fn range(from: &str, to: &str) -> DateRange {
        DateRange {
            from: from.parse().unwrap(),
            to: to.parse().unwrap(),
        }
    }

    const ALL: PageRequest = PageRequest {
        offset: 0,
        limit: MAX_PAGE,
    };

    fn shown(page: &ItemPage) -> Vec<String> {
        page.items
            .iter()
            .map(|i| format!("{} {}", i.when.as_ref().unwrap().local(), i.title))
            .collect()
    }

    #[test]
    fn events_overlapping_a_range_in_pages() {
        let mut doc = TaskDoc::new();
        let mut add = |title, start, end: Option<&str>, rrule| {
            doc.add_event(NewEvent {
                color: None,
                preset: None,
                description: None,
                title,
                start: at(start),
                end: end.map(at),
                rrule,
            })
            .unwrap();
        };
        add("trip", "2027-01-08", Some("2027-01-12"), None);
        add("before", "2027-01-05", None, None);
        add("weekly", "2027-01-04T09:00", None, Some("FREQ=WEEKLY"));
        // Three days, starting each Saturday.
        add(
            "camp",
            "2027-01-02",
            Some("2027-01-04"),
            Some("FREQ=WEEKLY;COUNT=3"),
        );
        add("after", "2027-02-01", None, None);

        let window = range("2027-01-11", "2027-01-18");
        let page = doc.list_events(window, ALL).unwrap();
        assert_eq!(
            shown(&page),
            [
                "2027-01-08 trip",
                "2027-01-09 camp",
                "2027-01-11T09:00 weekly",
                "2027-01-16 camp",
                "2027-01-18T09:00 weekly",
            ]
        );
        let second = doc
            .list_events(
                window,
                PageRequest {
                    offset: 2,
                    limit: 2,
                },
            )
            .unwrap();
        assert_eq!(second.total, 5);
        assert_eq!(shown(&second), shown(&page)[2..4]);
    }

    #[test]
    fn tasks_by_range_status_and_page() {
        let mut doc = TaskDoc::new();
        let mut add = |title, due: Option<&str>, rrule| {
            doc.add(NewTask {
                color: None,
                preset: None,
                description: None,
                title,
                due: due.map(at),
                rrule,
            })
            .unwrap()
            .id
        };
        add("someday", None, None);
        let done = add("handed in", Some("2027-01-05"), None);
        add("later", Some("2027-03-01"), None);
        add("daily", Some("2027-01-04"), Some("FREQ=DAILY"));
        doc.set_done(&done, true).unwrap();
        let today = "2027-01-06".parse().unwrap();
        let week = Some(range("2027-01-04", "2027-01-06"));

        let all = doc.list_tasks(today, week, TaskStatus::All, ALL).unwrap();
        assert_eq!(
            shown(&all),
            [
                "2027-01-04 daily",
                "2027-01-05 handed in",
                "2027-01-05 daily",
                "2027-01-06 daily",
            ]
        );
        let finished = doc.list_tasks(today, week, TaskStatus::Done, ALL).unwrap();
        assert_eq!(shown(&finished), ["2027-01-05 handed in"]);
        // Without a range: what is current, undated last.
        let current = doc.list_tasks(today, None, TaskStatus::Open, ALL).unwrap();
        assert_eq!(current.items.last().unwrap().title, "someday");
        assert_eq!(current.total, 5);
    }

    #[test]
    fn silly_ranges_and_pages_are_refused() {
        let doc = TaskDoc::new();
        let code = |r: Result<ItemPage>| crate::code_of(&r.unwrap_err());
        let backwards = range("2027-02-01", "2027-01-01");
        let endless = range("2027-01-01", "2040-01-01");
        for bad in [backwards, endless] {
            assert_eq!(code(doc.list_events(bad, ALL)), ErrorCode::InvalidRange);
        }
        let none = PageRequest {
            offset: 0,
            limit: 0,
        };
        let day = range("2027-01-01", "2027-01-01");
        assert_eq!(code(doc.list_events(day, none)), ErrorCode::InvalidRange);
    }
}
