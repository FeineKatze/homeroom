//! From WebUntis's flat lesson list to days of lessons: colors added, the same
//! lesson in neighboring periods merged into one.

use std::collections::HashMap;

use serde::Deserialize;

use super::model::{Colors, Day, Lesson, LessonStatus, Named, TimeUnit};

#[derive(Deserialize)]
pub(crate) struct RawNamed {
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    longname: String,
    #[serde(default)]
    orgname: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawLesson {
    date: u32,
    start_time: u32,
    end_time: u32,
    #[serde(default)]
    code: String,
    #[serde(default)]
    lstext: String,
    #[serde(default)]
    subst_text: String,
    #[serde(default)]
    activity_type: String,
    #[serde(default)]
    kl: Vec<RawNamed>,
    #[serde(default)]
    te: Vec<RawNamed>,
    #[serde(default)]
    su: Vec<RawNamed>,
    #[serde(default)]
    ro: Vec<RawNamed>,
}

/// `20261216` as `2026-12-16`.
pub(crate) fn show_date(date: u32) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date / 10000,
        date / 100 % 100,
        date % 100
    )
}

/// `1045` as `10:45`, and `800` as `08:00`.
pub(crate) fn show_time(time: u32) -> String {
    format!("{:02}:{:02}", time / 100, time % 100)
}

fn named(raw: Vec<RawNamed>) -> Vec<Named> {
    raw.into_iter()
        .map(|n| Named {
            id: n.id,
            long_name: if n.longname.is_empty() {
                n.name.clone()
            } else {
                n.longname
            },
            name: n.name,
            instead_of: n.orgname,
        })
        .collect()
}

/// The lessons of the given days (`YYYY-MM-DD`, in order), each day sorted.
pub(crate) fn days(
    raw: Vec<RawLesson>,
    dates: &[String],
    subject_colors: &HashMap<u32, Colors>,
    grid: &[TimeUnit],
) -> Vec<Day> {
    let mut by_date: HashMap<String, Vec<Lesson>> = HashMap::new();
    for l in raw {
        let subjects = named(l.su);
        let colors = subjects
            .first()
            .and_then(|s| subject_colors.get(&s.id))
            .cloned();
        let teachers = named(l.te);
        let rooms = named(l.ro);
        // A swapped teacher or room is a change, also when WebUntis does not
        // flag the lesson.
        let swapped = teachers
            .iter()
            .chain(&rooms)
            .any(|n| !n.instead_of.is_empty());
        by_date.entry(show_date(l.date)).or_default().push(Lesson {
            start: show_time(l.start_time),
            end: show_time(l.end_time),
            subjects,
            teachers,
            rooms,
            classes: named(l.kl),
            text: l.lstext,
            substitution: l.subst_text,
            activity: l.activity_type,
            status: match l.code.as_str() {
                "cancelled" => LessonStatus::Cancelled,
                "irregular" => LessonStatus::Irregular,
                _ if swapped => LessonStatus::Irregular,
                _ => LessonStatus::Regular,
            },
            colors,
        });
    }
    dates
        .iter()
        .map(|date| {
            let mut lessons = by_date.remove(date).unwrap_or_default();
            lessons.sort_by(|a, b| a.start.cmp(&b.start).then(a.end.cmp(&b.end)));
            Day {
                date: date.clone(),
                lessons: merge(lessons, grid),
            }
        })
        .collect()
}

/// Lessons that are the same in every way and follow each other directly are
/// one lesson (a double period).
fn merge(lessons: Vec<Lesson>, grid: &[TimeUnit]) -> Vec<Lesson> {
    let mut out: Vec<Lesson> = Vec::new();
    for lesson in lessons {
        match out.last_mut() {
            Some(last) if same(last, &lesson) && follows(grid, &last.end, &lesson.start) => {
                last.end = lesson.end;
            }
            _ => out.push(lesson),
        }
    }
    out
}

fn same(a: &Lesson, b: &Lesson) -> bool {
    let ids = |v: &[Named]| {
        v.iter()
            .map(|n| (n.id, n.instead_of.clone()))
            .collect::<Vec<_>>()
    };
    ids(&a.subjects) == ids(&b.subjects)
        && ids(&a.teachers) == ids(&b.teachers)
        && ids(&a.rooms) == ids(&b.rooms)
        && ids(&a.classes) == ids(&b.classes)
        && a.text == b.text
        && a.substitution == b.substitution
        && a.activity == b.activity
        && a.status == b.status
}

/// `next` begins where `previous` ends, or in the period after it: the break
/// between two periods does not split a double period.
fn follows(grid: &[TimeUnit], previous_end: &str, next_start: &str) -> bool {
    if previous_end == next_start {
        return true;
    }
    grid.iter()
        .position(|u| u.end == previous_end)
        .and_then(|i| grid.get(i + 1))
        .is_some_and(|u| u.start == next_start)
}
