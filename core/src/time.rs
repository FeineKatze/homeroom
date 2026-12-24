//! Points in time: a UTC instant plus the IANA zone it was meant in.
//!
//! The instant says when something happens. The zone says how to show it, and
//! keeps a repeating "09:00 every Monday" at 09:00 across clock changes.

use anyhow::{Context, Result, anyhow, bail};
use jiff::{
    Timestamp,
    civil::{Date, DateTime},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, coded, fail, recode};

#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct When {
    /// Unix milliseconds.
    pub utc_ms: i64,
    /// IANA name, such as `Europe/Berlin`.
    pub tz: String,
    /// A date without a time; `utc_ms` is then the start of that day in `tz`.
    #[serde(default)]
    pub all_day: bool,
}

fn zone(name: &str) -> Result<TimeZone> {
    TimeZone::get(name).map_err(|_| {
        fail(
            ErrorCode::UnknownTimeZone,
            format!("unknown time zone {name:?}"),
        )
    })
}

/// The zone this device is set to, or UTC if that cannot be determined.
pub fn system_zone() -> String {
    TimeZone::try_system()
        .ok()
        .and_then(|z| z.iana_name().map(str::to_string))
        .unwrap_or_else(|| "UTC".into())
}

/// Today's date on this device, as `YYYY-MM-DD`.
pub fn today() -> String {
    let zone = TimeZone::system();
    Timestamp::now().to_zoned_datetime(zone).date().to_string()
}

impl When {
    /// Read a wall-clock time: `YYYY-MM-DD` (all day) or `YYYY-MM-DDTHH:MM`.
    /// Without `tz`, the device's zone is used.
    pub fn parse(local: &str, tz: Option<&str>) -> Result<Self> {
        let tz = tz.map_or_else(system_zone, str::to_string);
        let zone = zone(&tz)?;
        let local = local.trim();
        let all_day = !local.contains(['T', ' ']);
        let invalid = || {
            coded(
                ErrorCode::InvalidDate,
                format!("not a date (YYYY-MM-DD or YYYY-MM-DDTHH:MM): {local:?}"),
            )
        };
        let civil: DateTime = if all_day {
            local.parse::<Date>().with_context(invalid)?.at(0, 0, 0, 0)
        } else {
            local.replacen(' ', "T", 1).parse().with_context(invalid)?
        };
        // A time skipped or repeated by a clock change resolves to the later or
        // earlier instant respectively, as calendar apps do.
        let utc_ms = civil.to_zoned_datetime(zone)?.timestamp().as_millisecond();
        Ok(Self {
            utc_ms,
            tz,
            all_day,
        })
    }

    /// The wall-clock time in its own zone, as [`When::parse`] reads it.
    pub fn local(&self) -> String {
        let text = self.display();
        match text.rsplit_once(' ') {
            Some((local, _)) if !self.all_day => local.replace(' ', "T"),
            _ => text,
        }
    }

    /// Check a value that did not come from [`When::parse`].
    pub fn validate(&self) -> Result<()> {
        zone(&self.tz)?;
        Timestamp::from_millisecond(self.utc_ms)?;
        Ok(())
    }

    /// Wall-clock time in its own zone, e.g. `2027-01-15 09:00 Europe/Berlin`.
    pub fn display(&self) -> String {
        let local = zone(&self.tz)
            .ok()
            .zip(Timestamp::from_millisecond(self.utc_ms).ok())
            .map(|(zone, t)| t.to_zoned_datetime(zone).datetime());
        match local {
            Some(d) if self.all_day => d.date().to_string(),
            Some(d) => format!("{} {:02}:{:02} {}", d.date(), d.hour(), d.minute(), self.tz),
            None => format!("{} ({})", self.utc_ms, self.tz),
        }
    }
}

/// Check a recurrence rule (RFC 5545, without the `RRULE:` prefix).
///
/// Occurrences are identified by their date, so a rule may produce at most one
/// per day.
pub fn check_rrule(rule: &str) -> Result<()> {
    rule_parts(rule).map_err(recode(ErrorCode::InvalidRrule))
}

fn rule_parts(rule: &str) -> Result<()> {
    let mut frequency = false;
    for part in rule.split(';') {
        let (key, value) = part
            .split_once('=')
            .ok_or_else(|| anyhow!("invalid RRULE part {part:?}"))?;
        let well_formed = !key.is_empty()
            && key.chars().all(|c| c.is_ascii_uppercase())
            && !value.is_empty()
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ',' | '+' | '-'));
        if !well_formed {
            bail!("invalid RRULE part {part:?}");
        }
        match key {
            "FREQ" => frequency = matches!(value, "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY"),
            "BYHOUR" | "BYMINUTE" | "BYSECOND" => {
                bail!("repeating more than once a day is not supported")
            }
            _ => {}
        }
    }
    if !frequency {
        bail!("an RRULE needs FREQ=DAILY, WEEKLY, MONTHLY or YEARLY");
    }
    // Let the expansion library judge the rest.
    // A start before any rule's end: the entry's own start is not known here,
    // and a series may well have ended already.
    let start = When::parse("1970-01-01", Some("UTC"))?;
    crate::recur::rule_set(&start, rule)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_clock_time_becomes_utc() {
        let winter = When::parse("2027-01-15T09:00", Some("Europe/Berlin")).unwrap();
        let summer = When::parse("2027-07-15 09:00", Some("Europe/Berlin")).unwrap();
        let hour = |w: &When| (w.utc_ms / 3_600_000) % 24;
        assert_eq!((hour(&winter), hour(&summer)), (8, 7));
        assert_eq!(winter.display(), "2027-01-15 09:00 Europe/Berlin");
        assert!(!winter.all_day);
    }

    #[test]
    fn a_date_alone_is_all_day() {
        let day = When::parse("2027-01-15", Some("America/New_York")).unwrap();
        assert!(day.all_day);
        assert_eq!(day.display(), "2027-01-15");
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(When::parse("next week", Some("UTC")).is_err());
        assert!(When::parse("2027-02-30", Some("UTC")).is_err());
        assert!(When::parse("2027-01-15", Some("Mars/Olympus")).is_err());
    }

    #[test]
    fn rrules_are_checked() {
        check_rrule("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10").unwrap();
        for bad in [
            "",
            "WEEKLY",
            "FREQ=SOMETIMES",
            "BYDAY=MO",
            "FREQ=DAILY;;",
            "RRULE:FREQ=DAILY",
        ] {
            assert!(check_rrule(bad).is_err(), "{bad:?}");
        }
    }
}
