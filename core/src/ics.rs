//! Reading iCalendar files (`.ics`, RFC 5545) into what the app can hold.
//!
//! Nothing is saved here: [`read`] says what a file would add and what it
//! would leave out, and why.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use icalendar::parser::{Component, Property, read_calendar, unfold};
use jiff::{Timestamp, ToSpan, civil::Date, civil::DateTime, tz::TimeZone};
use serde::Serialize;

use crate::{
    Kind,
    doc::GroupPlan,
    error::{ErrorCode, fail},
    recur,
    time::{When, check_rrule},
};

/// Far more than a calendar of many years needs.
const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Parts inside parts: an alarm in an event in a calendar is three.
const MAX_DEPTH: usize = 10;

/// The text of a calendar from what was pasted: a link to one (`https://` or
/// `webcal://`), which is downloaded, or else the text itself.
pub fn load(source: &str) -> Result<String> {
    match link(source)? {
        Some(url) => crate::untis::transport::download(&url, MAX_BYTES),
        None => Ok(source.to_string()),
    }
}

/// The address to download if `source` is a link rather than a calendar.
pub(crate) fn link(source: &str) -> Result<Option<String>> {
    let source = source.trim();
    let Some((scheme, rest)) = source.split_once("://") else {
        return Ok(None);
    };
    if source.contains(char::is_whitespace) {
        return Ok(None);
    }
    match scheme.to_ascii_lowercase().as_str() {
        "https" | "webcal" | "webcals" => Ok(Some(format!("https://{rest}"))),
        // The link is often all that protects the calendar.
        _ => Err(fail(
            ErrorCode::CalendarUnavailable,
            "only https and webcal links can be downloaded",
        )),
    }
}

/// What the app shows before an import.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CalendarPreview {
    /// The calendar, to be handed back for the import: a link is not asked twice.
    pub text: String,
    /// What the calendar calls itself, which names its group.
    pub name: String,
    /// The color of the group, if it was imported before and has one.
    pub group_color: Option<String>,
    /// Imported before and not under the group's color yet.
    pub ungrouped: u32,
    /// Earliest first.
    pub entries: Vec<PreviewEntry>,
    pub skipped: Vec<Skipped>,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PreviewEntry {
    pub kind: Kind,
    pub title: String,
    pub start: Option<When>,
    pub end: Option<When>,
    pub repeats: bool,
    /// Has a reminder of its own.
    pub alarm: bool,
    pub past: bool,
    /// Imported before, so it will be left alone.
    pub known: bool,
}

impl CalendarPreview {
    pub(crate) fn new(
        text: String,
        found: Preview,
        known: &BTreeSet<String>,
        group: GroupPlan,
    ) -> Self {
        let mut entries: Vec<PreviewEntry> = found
            .entries
            .into_iter()
            .map(|e| PreviewEntry {
                known: known.contains(&e.uid),
                kind: e.kind,
                title: e.title,
                repeats: e.rrule.is_some(),
                alarm: e.remind.is_some(),
                past: e.past,
                start: e.start,
                end: e.end,
            })
            .collect();
        entries.sort_by_key(|e| e.start.as_ref().map(|s| s.utc_ms));
        Self {
            text,
            name: found.name,
            group_color: group.color,
            ungrouped: group.ungrouped,
            entries,
            skipped: found.skipped,
        }
    }
}

/// What a file would add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Preview {
    /// What the calendar calls itself.
    pub name: String,
    pub entries: Vec<Entry>,
    pub skipped: Vec<Skipped>,
}

/// An event, or a to-do as a task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// The file's name for it, by which it is known again.
    pub uid: String,
    pub kind: Kind,
    pub title: String,
    /// The start of an event, or when a task is due.
    pub start: Option<When>,
    /// The last day, or the end time, of an event.
    pub end: Option<When>,
    pub rrule: Option<String>,
    pub description: Option<String>,
    /// As [`crate::doc::TaskDoc::set_reminder`] takes it; `None` for the
    /// standard time.
    pub remind: Option<String>,
    /// A to-do that is already done.
    pub done: bool,
    /// Over: an event that will not come again, or a done task.
    pub past: bool,
    /// Dates of a series that do not take place.
    pub cancelled: Vec<String>,
    /// Dates of a series that differ from the rest.
    pub changed: Vec<ChangedDate>,
}

/// One date of a series that differs. What is `None` is as in the series.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ChangedDate {
    /// The date the rule gives it.
    pub date: String,
    pub title: Option<String>,
    /// Given together with `end` when the date was moved or its length changed.
    pub start: Option<When>,
    pub end: Option<When>,
    pub description: Option<String>,
}

/// Something in the file that would not be added.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub title: String,
    pub reason: Reason,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "code", content = "value")]
pub enum Reason {
    NoTitle,
    /// An event without a start.
    NoStart,
    /// A date or time that cannot be read.
    BadDate,
    UnknownTimeZone(String),
    /// A way of repeating the app does not have.
    Repeat,
    Cancelled,
    /// A second entry with the same UID.
    Duplicate,
    /// A change to "this and all following" dates of a series: only that
    /// change is left out.
    ChangeOfFollowing,
}

/// The zones the file is read with.
struct Zones {
    /// This device's, for times that name none.
    device: String,
    /// For UTC times: the calendar's own if it names one.
    calendar: String,
}

/// Read a calendar. `device_zone` is this device's time zone, and `now` says
/// what is over.
pub fn read(text: &str, device_zone: &str, now: Timestamp) -> Result<Preview> {
    let not_a_calendar = || fail(ErrorCode::NotACalendar, "this is not a calendar (.ics)");
    if text.len() > MAX_BYTES {
        return Err(fail(ErrorCode::InvalidInput, "the calendar is too large"));
    }
    let text = text.trim_start_matches('\u{feff}').trim();
    if !text.starts_with("BEGIN:VCALENDAR") {
        return Err(not_a_calendar());
    }
    let text = unfold(text);
    if nested_too_deep(&text) {
        return Err(not_a_calendar());
    }
    let calendar = read_calendar(&text).map_err(|_| not_a_calendar())?;

    let calendar_zone = calendar
        .properties
        .iter()
        .find(|p| p.name == "X-WR-TIMEZONE")
        .and_then(|p| known_zone(p.val.as_str()));
    let zones = Zones {
        device: device_zone.to_string(),
        calendar: calendar_zone.unwrap_or_else(|| device_zone.to_string()),
    };
    let today = now
        .to_zoned_datetime(TimeZone::get(device_zone).unwrap_or(TimeZone::UTC))
        .date();

    // Changed dates of a series come as entries of their own, with its UID.
    let mut series: Vec<(Kind, &Component)> = Vec::new();
    let mut changes: BTreeMap<String, Vec<&Component>> = BTreeMap::new();
    for component in &calendar.components {
        let kind = match component.name.as_str() {
            "VEVENT" => Kind::Event,
            "VTODO" => Kind::Task,
            _ => continue,
        };
        match value(component, "UID") {
            Some(uid) if property(component, "RECURRENCE-ID").is_some() => {
                changes.entry(uid.to_string()).or_default().push(component);
            }
            _ => series.push((kind, component)),
        }
    }

    let name = calendar
        .properties
        .iter()
        .find(|p| p.name == "X-WR-CALNAME")
        .map(|p| p.val.clone().unescape_text().as_str().trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Imported calendar".into());
    let mut preview = Preview {
        name,
        ..Default::default()
    };
    let mut seen = BTreeSet::new();
    for (kind, component) in series {
        let entry = entry(kind, component, &zones, today, now);
        match entry {
            Ok(mut entry) => {
                if !seen.insert(entry.uid.clone()) {
                    skip(&mut preview, component, Reason::Duplicate);
                    continue;
                }
                for change in changes.remove(&entry.uid).unwrap_or_default() {
                    apply_change(&mut entry, change, &zones, &mut preview);
                }
                preview.entries.push(entry);
            }
            Err(reason) => {
                // Its changed dates mean nothing without it.
                if let Some(uid) = value(component, "UID") {
                    changes.remove(uid);
                }
                skip(&mut preview, component, reason);
            }
        }
    }
    // A single date of a series that the file does not have, as an invitation
    // to one meeting of many gives it: an entry of its own.
    for (uid, lone) in changes {
        for component in lone {
            let kind = match component.name.as_str() {
                "VTODO" => Kind::Task,
                _ => Kind::Event,
            };
            match entry(kind, component, &zones, today, now) {
                Ok(mut entry) => {
                    let date = value(component, "RECURRENCE-ID").unwrap_or_default();
                    entry.uid = format!("{uid}/{date}");
                    preview.entries.push(entry);
                }
                Err(reason) => skip(&mut preview, component, reason),
            }
        }
    }
    Ok(preview)
}

/// The parser takes one level of the stack for each part inside another, so a
/// file made for it could end the app. Real calendars nest two or three deep.
fn nested_too_deep(text: &str) -> bool {
    let mut open: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim().to_ascii_uppercase();
        if let Some(name) = line.strip_prefix("BEGIN:") {
            open.push(name.to_string());
        } else if let Some(name) = line.strip_prefix("END:")
            && open.last().is_some_and(|last| last == name)
        {
            open.pop();
        }
        if open.len() > MAX_DEPTH {
            return true;
        }
    }
    false
}

/// [`read`] with this device's zone and time.
pub fn read_here(text: &str) -> Result<Preview> {
    read(text, &crate::time::system_zone(), Timestamp::now())
}

fn skip(preview: &mut Preview, component: &Component, reason: Reason) {
    let title = text(component, "SUMMARY").unwrap_or_default();
    preview.skipped.push(Skipped { title, reason });
}

fn property<'a>(component: &'a Component, name: &str) -> Option<&'a Property<'a>> {
    component.properties.iter().find(|p| p.name == name)
}

fn properties<'a>(
    component: &'a Component<'a>,
    name: &'a str,
) -> impl Iterator<Item = &'a Property<'a>> {
    component.properties.iter().filter(move |p| p.name == name)
}

fn value<'a>(component: &'a Component, name: &str) -> Option<&'a str> {
    property(component, name)
        .map(|p| p.val.as_str().trim())
        .filter(|v| !v.is_empty())
}

/// A text value, without its escapes.
fn text(component: &Component, name: &str) -> Option<String> {
    let raw = property(component, name)?.val.clone();
    let text = raw.unescape_text().as_str().trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn parameter<'a>(property: &'a Property, name: &str) -> Option<&'a str> {
    property
        .params
        .iter()
        .find(|p| p.key == name)
        .and_then(|p| p.val.as_ref())
        .map(|v| v.as_str().trim_matches('"'))
}

fn description(component: &Component) -> Option<String> {
    let place = text(component, "LOCATION").map(|l| format!("Location: {l}"));
    let parts: Vec<String> = [text(component, "DESCRIPTION"), place]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// Windows names, which Outlook writes, and the zones they stand for.
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Romance Standard Time", "Europe/Paris"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("FLE Standard Time", "Europe/Kyiv"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("India Standard Time", "Asia/Kolkata"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("UTC", "UTC"),
];

fn known_zone(name: &str) -> Option<String> {
    let known = |n: &str| {
        TimeZone::get(n)
            .ok()
            .and_then(|z| z.iana_name().map(str::to_string))
    };
    if let Some(zone) = known(name) {
        return Some(zone);
    }
    if let Some((_, zone)) = WINDOWS_ZONES.iter().find(|(windows, _)| *windows == name) {
        return Some((*zone).to_string());
    }
    // Some put a path in front: `/mozilla.org/20070129_1/Europe/Berlin`.
    let parts: Vec<&str> = name.split('/').collect();
    (2..parts.len().min(4))
        .rev()
        .find_map(|n| known(&parts[parts.len() - n..].join("/")))
}

/// One date or time of a property, which may be one value of a list.
fn when(property: &Property, value: &str, zones: &Zones) -> std::result::Result<When, Reason> {
    let value = value.trim();
    let number = |from: usize, to: usize| {
        value
            .get(from..to)
            .and_then(|d| d.parse::<i16>().ok())
            .ok_or(Reason::BadDate)
    };
    let date = Date::new(number(0, 4)?, number(4, 6)? as i8, number(6, 8)? as i8)
        .map_err(|_| Reason::BadDate)?;
    let all_day = value.len() == 8;
    let time: DateTime = if all_day {
        date.at(0, 0, 0, 0)
    } else {
        if value.get(8..9) != Some("T") {
            return Err(Reason::BadDate);
        }
        jiff::civil::Time::new(
            number(9, 11)? as i8,
            number(11, 13)? as i8,
            number(13, 15)?.min(59) as i8,
            0,
        )
        .map(|t| date.to_datetime(t))
        .map_err(|_| Reason::BadDate)?
    };
    let utc = !all_day && value.ends_with('Z');
    let tz = match parameter(property, "TZID") {
        _ if all_day => zones.device.clone(),
        _ if utc => "UTC".to_string(),
        Some(name) => known_zone(name).ok_or_else(|| Reason::UnknownTimeZone(name.to_string()))?,
        None => zones.device.clone(),
    };
    let zone = TimeZone::get(&tz).map_err(|_| Reason::UnknownTimeZone(tz.clone()))?;
    let utc_ms = time
        .to_zoned_datetime(zone)
        .map_err(|_| Reason::BadDate)?
        .timestamp()
        .as_millisecond();
    Ok(When {
        utc_ms,
        // The same moment, shown as the calendar shows it.
        tz: if utc { zones.calendar.clone() } else { tz },
        all_day,
    })
}

fn property_when(
    component: &Component,
    name: &str,
    zones: &Zones,
) -> std::result::Result<Option<When>, Reason> {
    match property(component, name) {
        Some(p) => when(p, p.val.as_str(), zones).map(Some),
        None => Ok(None),
    }
}

/// A duration such as `-P1DT2H30M`, in seconds.
fn duration(value: &str) -> Option<i64> {
    let (sign, rest) = match value.trim() {
        v if v.starts_with('-') => (-1, &v[1..]),
        v => (1, v.trim_start_matches('+')),
    };
    let mut seconds: i64 = 0;
    let mut digits = String::new();
    for c in rest.strip_prefix('P')?.chars() {
        let unit = match c {
            '0'..='9' => {
                digits.push(c);
                continue;
            }
            'T' => continue,
            'W' => 7 * 86_400,
            'D' => 86_400,
            'H' => 3_600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        let count: i64 = std::mem::take(&mut digits).parse().ok()?;
        seconds = seconds.checked_add(count.checked_mul(unit)?)?;
    }
    digits.is_empty().then_some(sign * seconds)
}

fn date_in(when: &When, zone: &str) -> Option<Date> {
    recur::date_of(&When {
        tz: zone.to_string(),
        ..when.clone()
    })
}

/// The end of an event as the app has it: the last day of an all-day one, and
/// none where it is the start.
fn end_of(
    component: &Component,
    start: &When,
    zones: &Zones,
) -> std::result::Result<Option<When>, Reason> {
    let mut end = match property_when(component, "DTEND", zones)? {
        Some(end) => end,
        None => {
            let Some(seconds) = value(component, "DURATION").and_then(duration) else {
                return Ok(None);
            };
            let utc_ms = start.utc_ms.saturating_add(seconds.saturating_mul(1000));
            When {
                utc_ms,
                ..start.clone()
            }
        }
    };
    if end.all_day != start.all_day {
        return Err(Reason::BadDate);
    }
    if start.all_day {
        // In iCalendar the day after the last one; a day may have 23 hours, so
        // the date is counted rather than the milliseconds.
        let last = date_in(&end, &start.tz)
            .and_then(|d| d.checked_sub(1.day()).ok())
            .ok_or(Reason::BadDate)?;
        if Some(last) <= date_in(start, &start.tz) {
            return Ok(None);
        }
        end = When::parse(&last.to_string(), Some(&start.tz)).map_err(|_| Reason::BadDate)?;
    } else if end.utc_ms <= start.utc_ms {
        return Ok(None);
    }
    end.tz = start.tz.clone();
    Ok(Some(end))
}

/// The first alarm that rings before or at the start, as a reminder setting.
fn reminder(component: &Component, start: &When) -> Option<String> {
    component
        .components
        .iter()
        .filter(|c| c.name == "VALARM")
        .find_map(|alarm| {
            let trigger = property(alarm, "TRIGGER")?;
            // Relative to the start only: a set time or the end have no match.
            if parameter(trigger, "RELATED") == Some("END") {
                return None;
            }
            let seconds = duration(trigger.val.as_str())?;
            // After the start is something only an all-day entry has here.
            if seconds > 0 && !start.all_day {
                return None;
            }
            let minutes = -seconds / 60;
            (minutes.abs() <= 60 * 24 * 366).then(|| minutes.to_string())
        })
}

/// Whether a series has had its last date.
fn is_over(start: &When, rule: &str, today: Date) -> bool {
    let ends = rule
        .split(';')
        .any(|p| p.starts_with("COUNT=") || p.starts_with("UNTIL="));
    ends && recur::occurrences(start, rule, today, Date::MAX).is_ok_and(|left| left.is_empty())
}

fn entry(
    kind: Kind,
    component: &Component,
    zones: &Zones,
    today: Date,
    now: Timestamp,
) -> std::result::Result<Entry, Reason> {
    let title = text(component, "SUMMARY").ok_or(Reason::NoTitle)?;
    let status = value(component, "STATUS").unwrap_or_default();
    if status == "CANCELLED" {
        return Err(Reason::Cancelled);
    }
    let name = match kind {
        Kind::Event => "DTSTART",
        Kind::Task => "DUE",
    };
    let start = property_when(component, name, zones)?;
    let end = match (kind, &start) {
        (Kind::Event, None) => return Err(Reason::NoStart),
        (Kind::Event, Some(start)) => end_of(component, start, zones)?,
        (Kind::Task, _) => None,
    };

    if property(component, "RDATE").is_some() || property(component, "EXRULE").is_some() {
        return Err(Reason::Repeat);
    }
    let mut rules = properties(component, "RRULE");
    let rrule = rules.next().map(|p| p.val.as_str().trim().to_string());
    if rules.next().is_some() {
        return Err(Reason::Repeat);
    }
    // A to-do without a due date has nothing to repeat from.
    let rrule = rrule.filter(|_| start.is_some());
    if let (Some(rule), Some(start)) = (&rrule, &start) {
        check_rrule(rule).map_err(|_| Reason::Repeat)?;
        recur::rule_set(start, rule).map_err(|_| Reason::Repeat)?;
    }

    let mut cancelled = BTreeSet::new();
    if let (Some(_), Some(start)) = (&rrule, &start) {
        for excluded in properties(component, "EXDATE") {
            for one in excluded.val.as_str().split(',') {
                let one = when(excluded, one, zones)?;
                if let Some(date) = date_in(&one, &start.tz) {
                    cancelled.insert(date.to_string());
                }
            }
        }
    }

    let done =
        kind == Kind::Task && (status == "COMPLETED" || property(component, "COMPLETED").is_some());
    let past = match (kind, &start, &rrule) {
        (Kind::Task, ..) => done,
        (Kind::Event, Some(start), Some(rule)) => is_over(start, rule, today),
        (Kind::Event, Some(start), None) => {
            let last = end.as_ref().unwrap_or(start);
            if start.all_day {
                date_in(last, &last.tz).is_some_and(|d| d < today)
            } else {
                last.utc_ms < now.as_millisecond()
            }
        }
        (Kind::Event, None, _) => false,
    };

    let uid = value(component, "UID").map_or_else(
        // Required, but not every file has one: what it is names it then.
        || {
            let at = start.as_ref().map(When::display).unwrap_or_default();
            format!("no-uid:{at}:{title}")
        },
        str::to_string,
    );
    Ok(Entry {
        uid,
        kind,
        remind: start.as_ref().and_then(|s| reminder(component, s)),
        title,
        start,
        end,
        rrule,
        description: description(component),
        done,
        past,
        cancelled: cancelled.into_iter().collect(),
        changed: Vec::new(),
    })
}

/// Take a changed date into its series.
fn apply_change(entry: &mut Entry, component: &Component, zones: &Zones, preview: &mut Preview) {
    let (Some(series_start), Some(_), Some(id)) = (
        entry.start.clone(),
        &entry.rrule,
        property(component, "RECURRENCE-ID"),
    ) else {
        skip(preview, component, Reason::Duplicate);
        return;
    };
    if parameter(id, "RANGE").is_some() {
        skip(preview, component, Reason::ChangeOfFollowing);
        return;
    }
    let original = match when(id, id.val.as_str(), zones) {
        Ok(original) => original,
        Err(reason) => return skip(preview, component, reason),
    };
    let Some(date) = date_in(&original, &series_start.tz).map(|d| d.to_string()) else {
        return skip(preview, component, Reason::BadDate);
    };
    if value(component, "STATUS") == Some("CANCELLED") {
        if !entry.cancelled.contains(&date) {
            entry.cancelled.push(date);
            entry.cancelled.sort();
        }
        return;
    }

    let name = match entry.kind {
        Kind::Event => "DTSTART",
        Kind::Task => "DUE",
    };
    let moved = property_when(component, name, zones).and_then(|start| {
        let start = start.unwrap_or_else(|| original.clone());
        let end = match entry.kind {
            Kind::Event => end_of(component, &start, zones)?,
            Kind::Task => None,
        };
        Ok((start, end))
    });
    let (start, end) = match moved {
        Ok(times) => times,
        Err(reason) => return skip(preview, component, reason),
    };
    let length = |start: &When, end: &Option<When>| end.as_ref().map(|e| e.utc_ms - start.utc_ms);
    let elsewhen = start.utc_ms != original.utc_ms
        || length(&start, &end) != length(&series_start, &entry.end);

    let title = text(component, "SUMMARY").filter(|t| *t != entry.title);
    let described = description(component).filter(|d| Some(d) != entry.description.as_ref());
    if elsewhen || title.is_some() || described.is_some() {
        entry.changed.retain(|c| c.date != date);
        entry.changed.push(ChangedDate {
            date,
            title,
            start: elsewhen.then_some(start),
            end: end.filter(|_| elsewhen),
            description: described,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: &str = "Europe/Berlin";

    fn calendar(body: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{body}END:VCALENDAR\r\n")
    }

    fn preview(body: &str) -> Preview {
        let now = "2027-03-01T12:00:00Z".parse().unwrap();
        read(&calendar(body), ZONE, now).unwrap()
    }

    fn event(lines: &str) -> String {
        format!("BEGIN:VEVENT\r\n{lines}\r\nEND:VEVENT\r\n")
    }

    fn one(lines: &str) -> Entry {
        let mut preview = preview(&event(lines));
        assert_eq!(preview.skipped, []);
        preview.entries.remove(0)
    }

    fn shown(when: &Option<When>) -> String {
        when.as_ref().map(When::display).unwrap_or_default()
    }

    #[test]
    fn an_event_with_text_place_and_alarm() {
        let e = one(
            "UID:a\r\nSUMMARY:Parents\\, evening\r\nDTSTART;TZID=Europe/Berlin:20270315T180000\r\n\
             DTEND;TZID=Europe/Berlin:20270315T193000\r\nDESCRIPTION:Room plan\\nfollows and a li\r\n \
             ne that was folded\r\nLOCATION:Aula\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\n\
             TRIGGER:-PT1H\r\nEND:VALARM",
        );
        assert_eq!(e.title, "Parents, evening");
        assert_eq!(shown(&e.start), "2027-03-15 18:00 Europe/Berlin");
        assert_eq!(shown(&e.end), "2027-03-15 19:30 Europe/Berlin");
        assert_eq!(
            e.description.as_deref(),
            Some("Room plan\nfollows and a line that was folded\n\nLocation: Aula")
        );
        assert_eq!(e.remind.as_deref(), Some("60"));
        assert!(!e.past);
    }

    #[test]
    fn the_end_of_all_day_events_is_their_last_day() {
        // Also over the change to summer time.
        let holidays = one(
            "UID:a\r\nSUMMARY:Easter\r\nDTSTART;VALUE=DATE:20270322\r\nDTEND;VALUE=DATE:20270403",
        );
        assert_eq!(shown(&holidays.start), "2027-03-22");
        assert_eq!(shown(&holidays.end), "2027-04-02");
        let day = one(
            "UID:b\r\nSUMMARY:Trip\r\nDTSTART;VALUE=DATE:20270322\r\nDTEND;VALUE=DATE:20270323",
        );
        assert_eq!(day.end, None);
    }

    #[test]
    fn times_come_in_utc_floating_or_with_windows_names() {
        let utc = one("UID:a\r\nSUMMARY:x\r\nDTSTART:20270315T170000Z\r\nDURATION:PT45M");
        assert_eq!(shown(&utc.start), "2027-03-15 18:00 Europe/Berlin");
        assert_eq!(shown(&utc.end), "2027-03-15 18:45 Europe/Berlin");
        let floating = one("UID:b\r\nSUMMARY:x\r\nDTSTART:20270315T090000");
        assert_eq!(shown(&floating.start), "2027-03-15 09:00 Europe/Berlin");
        let windows =
            one("UID:c\r\nSUMMARY:x\r\nDTSTART;TZID=\"Eastern Standard Time\":20270315T090000");
        assert_eq!(shown(&windows.start), "2027-03-15 09:00 America/New_York");

        let unknown = preview(&event(
            "UID:d\r\nSUMMARY:x\r\nDTSTART;TZID=Mars/Base:20270315T090000",
        ));
        assert_eq!(
            unknown.skipped[0].reason,
            Reason::UnknownTimeZone("Mars/Base".into())
        );
    }

    #[test]
    fn a_series_keeps_its_left_out_and_changed_dates() {
        let start = "DTSTART;TZID=Europe/Berlin:";
        let series = event(&format!(
            "UID:s\r\nSUMMARY:Chess\r\n{start}20270301T150000\r\nRRULE:FREQ=WEEKLY;COUNT=6\r\n\
             EXDATE;TZID=Europe/Berlin:20270308T150000,20270315T150000"
        ));
        let moved = event(&format!(
            "UID:s\r\nRECURRENCE-ID;TZID=Europe/Berlin:20270322T150000\r\nSUMMARY:Chess final\r\n\
             {start}20270323T160000"
        ));
        let gone = event(&format!(
            "UID:s\r\nRECURRENCE-ID;TZID=Europe/Berlin:20270329T150000\r\nSUMMARY:Chess\r\n\
             STATUS:CANCELLED\r\n{start}20270329T150000"
        ));
        let preview = preview(&format!("{moved}{series}{gone}"));
        assert_eq!(preview.entries.len(), 1);
        let e = &preview.entries[0];
        assert_eq!(e.cancelled, ["2027-03-08", "2027-03-15", "2027-03-29"]);
        assert_eq!(e.changed.len(), 1);
        assert_eq!(e.changed[0].date, "2027-03-22");
        assert_eq!(e.changed[0].title.as_deref(), Some("Chess final"));
        assert_eq!(shown(&e.changed[0].start), "2027-03-23 16:00 Europe/Berlin");
    }

    #[test]
    fn what_is_over_is_marked() {
        let past = |lines: &str| one(&format!("UID:a\r\nSUMMARY:x\r\n{lines}")).past;
        assert!(past("DTSTART:20270228T090000"));
        assert!(!past("DTSTART;VALUE=DATE:20270301"));
        assert!(past("DTSTART:20270101T090000\r\nRRULE:FREQ=WEEKLY;COUNT=3"));
        assert!(!past("DTSTART:20270101T090000\r\nRRULE:FREQ=WEEKLY"));
        assert!(!past(
            "DTSTART:20270101T090000\r\nRRULE:FREQ=WEEKLY;UNTIL=20270601T000000Z"
        ));
    }

    #[test]
    fn to_dos_become_tasks() {
        let preview = preview(
            "BEGIN:VTODO\r\nUID:t\r\nSUMMARY:Essay\r\nDUE;VALUE=DATE:20270310\r\nEND:VTODO\r\n\
             BEGIN:VTODO\r\nUID:u\r\nSUMMARY:Old\r\nSTATUS:COMPLETED\r\nEND:VTODO\r\n",
        );
        let [essay, old] = &preview.entries[..] else {
            panic!("{preview:?}")
        };
        assert_eq!(
            (essay.kind, shown(&essay.start)),
            (Kind::Task, "2027-03-10".into())
        );
        assert!(!essay.done);
        assert!(old.done && old.past && old.start.is_none());
    }

    #[test]
    fn what_cannot_be_held_is_listed() {
        let when = "DTSTART:20270315T090000";
        let body = [
            format!("UID:1\r\nSUMMARY:Often\r\n{when}\r\nRRULE:FREQ=DAILY;BYHOUR=9,15"),
            format!("UID:2\r\n{when}"),
            "UID:3\r\nSUMMARY:Never".to_string(),
            format!("UID:4\r\nSUMMARY:Off\r\n{when}\r\nSTATUS:CANCELLED"),
            "UID:5\r\nSUMMARY:Odd\r\nDTSTART:tomorrow".to_string(),
            format!("UID:6\r\nSUMMARY:Twice\r\n{when}"),
            format!("UID:6\r\nSUMMARY:Twice\r\n{when}"),
        ]
        .map(|lines| event(&lines))
        .concat();
        let preview = preview(&body);
        assert_eq!(preview.entries.len(), 1);
        let reasons: Vec<_> = preview.skipped.into_iter().map(|s| s.reason).collect();
        assert_eq!(
            reasons,
            [
                Reason::Repeat,
                Reason::NoTitle,
                Reason::NoStart,
                Reason::Cancelled,
                Reason::BadDate,
                Reason::Duplicate,
            ]
        );
    }

    #[test]
    fn pasted_text_with_plain_line_ends_reads_the_same() {
        let text = calendar(&event(
            "UID:a\r\nSUMMARY:Long ti\r\n tle\r\nDTSTART:20270315T090000",
        ));
        let now = Timestamp::UNIX_EPOCH;
        let pasted = read(&text.replace("\r\n", "\n"), ZONE, now).unwrap();
        assert_eq!(pasted, read(&text, ZONE, now).unwrap());
        assert_eq!(pasted.entries[0].title, "Long title");
    }

    #[test]
    fn a_link_is_told_from_a_calendar() {
        fn url(source: &str) -> Option<String> {
            link(source).unwrap()
        }
        assert_eq!(
            url(" webcal://example.org/a.ics?key=1 ").as_deref(),
            Some("https://example.org/a.ics?key=1")
        );
        assert_eq!(
            url("HTTPS://example.org/a").as_deref(),
            Some("https://example.org/a")
        );
        assert_eq!(url(&calendar("URL:https://example.org\r\n")), None);
        assert_eq!(url("schools out"), None);
        assert!(link("http://example.org/a.ics").is_err());
    }

    #[test]
    fn something_else_is_refused() {
        let now = Timestamp::now();
        for text in ["", "<html></html>", "BEGIN:VCALENDAR\r\nBEGIN:VEVENT"] {
            assert!(read(text, ZONE, now).is_err(), "{text:?}");
        }
    }
}
