//! What the UI gets: a week as days of lessons, the time grid and the colors.

use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, fail};

/// Where and as whom to log in. The password is kept apart, in the keystore.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UntisConfig {
    /// `my-school.webuntis.com`, or the whole address from the browser.
    pub server: String,
    /// The school's name in WebUntis, as in `?school=` (often the first part of the server).
    pub school: String,
    pub user: String,
}

impl UntisConfig {
    /// The host, from what the user typed: a bare host or an address.
    pub fn host(&self) -> Result<String, anyhow::Error> {
        let typed = self.server.trim();
        let rest = typed
            .strip_prefix("https://")
            .or_else(|| typed.strip_prefix("http://"))
            .unwrap_or(typed);
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let valid = !host.is_empty()
            && host.contains('.')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        if !valid {
            return Err(fail(
                ErrorCode::InvalidInput,
                "the WebUntis server should look like school.webuntis.com",
            ));
        }
        Ok(host.to_ascii_lowercase())
    }

    pub(crate) fn check(&self) -> Result<(), anyhow::Error> {
        self.host()?;
        if self.school.trim().is_empty() || self.user.trim().is_empty() {
            return Err(fail(
                ErrorCode::InvalidInput,
                "the school and the user name are needed",
            ));
        }
        Ok(())
    }
}

/// A teacher, room, class or subject.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: u32,
    pub name: String,
    pub long_name: String,
    /// The short name of the teacher or room this one stands in for; empty if
    /// nothing was changed. A dropped teacher is named `---`.
    #[serde(default)]
    pub instead_of: String,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonStatus {
    Regular,
    Cancelled,
    /// Changed: another teacher or room, a moved or extra lesson.
    Irregular,
}

/// Text and background color, `RRGGBB`.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colors {
    pub back: String,
    pub fore: String,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lesson {
    /// `HH:MM`.
    pub start: String,
    pub end: String,
    pub subjects: Vec<Named>,
    pub teachers: Vec<Named>,
    pub rooms: Vec<Named>,
    pub classes: Vec<Named>,
    /// The lesson's own text.
    pub text: String,
    /// What a substitution says.
    pub substitution: String,
    /// "Veranstaltung" and the like; empty for a normal lesson.
    pub activity: String,
    pub status: LessonStatus,
    /// The first subject's colors, if it has any.
    pub colors: Option<Colors>,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub lessons: Vec<Lesson>,
}

/// One row of the school's time grid.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeUnit {
    pub name: String,
    pub start: String,
    pub end: String,
}

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusColors {
    pub cancelled: Colors,
    pub irregular: Colors,
}

/// Monday to Friday of one week.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekTable {
    /// The Monday, `YYYY-MM-DD`.
    pub week_start: String,
    /// Five days, empty ones included.
    pub days: Vec<Day>,
    pub grid: Vec<TimeUnit>,
    pub status_colors: StatusColors,
    /// Unix milliseconds; when WebUntis was asked.
    pub fetched_at: u64,
    /// The student's class (`11 X`), whose timetable can be asked for too;
    /// empty if there is none or it is not known.
    #[serde(default)]
    pub class_name: String,
}

/// Who WebUntis says we are, after logging in.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    /// 5 is a student, 2 a teacher.
    pub person_type: u32,
    pub person_id: u32,
    /// 0 if there is no class of one's own.
    #[serde(default)]
    pub class_id: u32,
}

/// A subject of the school, with its colors.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subject {
    pub id: u32,
    pub name: String,
    pub long_name: String,
    pub colors: Option<Colors>,
}
