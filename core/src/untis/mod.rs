//! WebUntis, the school's timetable service: log in with the student's own
//! account and read the week's lessons through the documented JSON-RPC API.
//!
//! Optional: nothing here runs until the user has set it up. The pieces:
//!
//! * [`Untis`]: the client. Blocking; call it from `spawn_blocking`.
//! * [`credentials`]: the password, in the OS keystore only.
//! * [`cache`]: the last weeks, encrypted, for offline.
//! * [`transport`]: the HTTPS, behind a trait so that tests need no network.

pub(crate) mod cache;
pub mod credentials;
mod device;
mod model;
mod rpc;
pub(crate) mod share;
pub mod transport;
mod week;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::Result;
use jiff::civil::Date;
use serde_json::{Value, json};

pub use device::{DeviceUntis, UntisWeek};
pub use model::{
    Colors, Day, Identity, Lesson, LessonStatus, Named, StatusColors, Subject, TimeUnit,
    UntisConfig, WeekTable,
};
use rpc::Rpc;
pub use share::UntisOffer;
use transport::Transport;

use crate::error::{ErrorCode, fail};

/// What is the same all session long, fetched once.
#[derive(Default)]
struct Fixed {
    subjects: Option<Vec<Subject>>,
    grid: Option<Vec<TimeUnit>>,
    status: Option<StatusColors>,
}

pub struct Untis<T: Transport> {
    rpc: Rpc<T>,
    fixed: Mutex<Fixed>,
}

impl<T: Transport> Untis<T> {
    pub fn new(transport: T, config: UntisConfig, password: String) -> Result<Self> {
        Ok(Self {
            rpc: Rpc::new(transport, config, password)?,
            fixed: Mutex::default(),
        })
    }

    /// Log in, to find out whether the settings work.
    pub fn connect(&self) -> Result<Identity> {
        self.rpc.identity()
    }

    /// Log out, as far as that works.
    pub fn disconnect(&self) {
        self.rpc.logout();
    }

    /// When the school last imported its timetable (Unix milliseconds): a cheap
    /// way to ask whether anything changed.
    pub fn latest_import(&self) -> Result<u64> {
        Ok(self
            .rpc
            .call("getLatestImportTime", json!({}))?
            .as_u64()
            .unwrap_or(0))
    }

    /// Every subject of the school (hundreds); a student's own are the ones in
    /// their lessons.
    pub fn subjects(&self) -> Result<Vec<Subject>> {
        if let Some(known) = &self.fixed.lock().unwrap().subjects {
            return Ok(known.clone());
        }
        let raw = self.rpc.call("getSubjects", json!({}))?;
        let colors = |item: &Value| {
            let back = item["backColor"].as_str().filter(|c| !c.is_empty())?;
            Some(Colors {
                back: back.to_string(),
                fore: item["foreColor"].as_str().unwrap_or("000000").to_string(),
            })
        };
        let subjects: Vec<Subject> = raw
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                Some(Subject {
                    id: item["id"].as_u64()? as u32,
                    name: item["name"].as_str().unwrap_or("").to_string(),
                    long_name: item["longName"].as_str().unwrap_or("").to_string(),
                    colors: colors(item),
                })
            })
            .collect();
        self.fixed.lock().unwrap().subjects = Some(subjects.clone());
        Ok(subjects)
    }

    fn grid(&self) -> Result<Vec<TimeUnit>> {
        if let Some(known) = &self.fixed.lock().unwrap().grid {
            return Ok(known.clone());
        }
        let raw = self.rpc.call("getTimegridUnits", json!({}))?;
        // The days differ little; the one with most periods is the model.
        let grid: Vec<TimeUnit> = raw
            .as_array()
            .into_iter()
            .flatten()
            .map(|day| {
                day["timeUnits"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|u| TimeUnit {
                        name: u["name"].as_str().unwrap_or("").to_string(),
                        start: week::show_time(u["startTime"].as_u64().unwrap_or(0) as u32),
                        end: week::show_time(u["endTime"].as_u64().unwrap_or(0) as u32),
                    })
                    .collect::<Vec<_>>()
            })
            .max_by_key(Vec::len)
            .unwrap_or_default();
        self.fixed.lock().unwrap().grid = Some(grid.clone());
        Ok(grid)
    }

    fn status_colors(&self) -> Result<StatusColors> {
        if let Some(known) = &self.fixed.lock().unwrap().status {
            return Ok(known.clone());
        }
        let raw = self.rpc.call("getStatusData", json!({}))?;
        // `codes` is a list of one-entry maps: `{"cancelled": {foreColor, backColor}}`.
        let code = |name: &str, fallback: &str| {
            let found = raw["codes"]
                .as_array()
                .into_iter()
                .flatten()
                .find_map(|entry| entry.get(name));
            Colors {
                back: found
                    .and_then(|c| c["backColor"].as_str())
                    .unwrap_or(fallback)
                    .to_string(),
                fore: found
                    .and_then(|c| c["foreColor"].as_str())
                    .unwrap_or("000000")
                    .to_string(),
            }
        };
        let status = StatusColors {
            cancelled: code("cancelled", "b1b3b4"),
            irregular: code("irregular", "a781b5"),
        };
        self.fixed.lock().unwrap().status = Some(status.clone());
        Ok(status)
    }

    /// Monday to Friday of the week with `day` (`YYYY-MM-DD`): one's own
    /// lessons, or all of one's class.
    pub fn week(&self, day: &str, whole_class: bool) -> Result<WeekTable> {
        let monday = monday_of(day)?;
        let dates: Vec<Date> = (0..5)
            .map(|i| monday.saturating_add(jiff::Span::new().days(i)))
            .collect();
        let identity = self.rpc.identity()?;
        // 1 is a class.
        let (id, kind) = match (whole_class, identity.class_id) {
            (false, _) => (identity.person_id, identity.person_type),
            (true, 0) => return Err(fail(ErrorCode::UntisNotAllowed, "there is no class")),
            (true, class) => (class, 1),
        };
        let grid = self.grid()?;
        let status_colors = self.status_colors()?;
        let colors: HashMap<u32, Colors> = self
            .subjects()?
            .into_iter()
            .filter_map(|s| Some((s.id, s.colors?)))
            .collect();

        let compact = |d: Date| d.strftime("%Y%m%d").to_string().parse::<u32>().unwrap_or(0);
        let fields = json!(["id", "name", "longname"]);
        let raw = self.rpc.call(
            "getTimetable",
            json!({ "options": {
                "element": { "id": id, "type": kind },
                "startDate": compact(dates[0]),
                "endDate": compact(dates[4]),
                "showSubstText": true,
                "showInfo": true,
                "showLsText": true,
                "klasseFields": fields,
                "roomFields": fields,
                "subjectFields": fields,
                "teacherFields": fields,
            }}),
        )?;
        let lessons: Vec<week::RawLesson> = serde_json::from_value(raw).map_err(|e| {
            fail(
                ErrorCode::UntisUnavailable,
                format!("the WebUntis timetable looks different than expected: {e}"),
            )
        })?;
        let iso: Vec<String> = dates.iter().map(Date::to_string).collect();
        let days = week::days(lessons, &iso, &colors, &grid);
        let class_name = days
            .iter()
            .flat_map(|d| &d.lessons)
            .flat_map(|l| &l.classes)
            .find(|c| c.id == identity.class_id)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        Ok(WeekTable {
            week_start: iso[0].clone(),
            days,
            class_name,
            grid,
            status_colors,
            fetched_at: crate::now_ms(),
        })
    }
}

/// The Monday on or before `day`.
pub fn monday_of(day: &str) -> Result<Date> {
    let date: Date = day
        .parse()
        .map_err(|_| fail(ErrorCode::InvalidDate, format!("not a date: {day}")))?;
    let back = i64::from(date.weekday().to_monday_zero_offset());
    Ok(date.saturating_sub(jiff::Span::new().days(back)))
}
