//! Changing what already exists. A [`Change`] names only what should differ, so
//! that fields nobody touched cannot overwrite another device's edit.

use anyhow::Result;

use crate::{
    error::{ErrorCode, fail},
    recur,
    time::When,
};

/// What to change, as typed. `None` leaves a field as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Change<'a> {
    pub title: Option<&'a str>,
    /// The due time of a task or the start of an event: `YYYY-MM-DD` or
    /// `YYYY-MM-DDTHH:MM`. Empty removes a task's date.
    pub start: Option<&'a str>,
    /// Empty removes the end.
    pub end: Option<&'a str>,
    /// The zone `start` and `end` are written in. On its own it moves the
    /// existing wall-clock times to that zone.
    pub tz: Option<&'a str>,
    /// `#rrggbb`. Empty goes back to the default, or for a single date to the
    /// series' color.
    pub color: Option<&'a str>,
    /// Id of a preset to follow. Empty stops following, keeping the color.
    pub preset: Option<&'a str>,
    /// Empty removes it, or for a single date goes back to the series'.
    pub description: Option<&'a str>,
}

/// An event's ends are both a date, or both a time of day.
pub(crate) fn check_ends(start: &When, end: Option<&When>) -> Result<()> {
    if end.is_some_and(|end| end.all_day != start.all_day) {
        return Err(fail(
            ErrorCode::InvalidInput,
            "give both the start and the end a time, or neither",
        ));
    }
    Ok(())
}

/// Start and end.
pub(crate) type Times = (Option<When>, Option<When>);

/// The times after applying `change`. An end that is not mentioned keeps the
/// length when the start moves.
pub(crate) fn apply(
    change: &Change<'_>,
    start: Option<&When>,
    end: Option<&When>,
) -> Result<Times> {
    let tz = change.tz.or_else(|| start.map(|w| w.tz.as_str()));
    // The same wall-clock time, in the new zone if one was given.
    let rezoned = |w: &When| match change.tz {
        Some(tz) if tz != w.tz => When::parse(&w.local(), Some(tz)),
        _ => Ok(w.clone()),
    };
    let new_start = match change.start {
        Some("") => None,
        Some(text) => Some(When::parse(text, tz)?),
        None => start.map(rezoned).transpose()?,
    };
    let new_end = match (change.end, &new_start) {
        (Some(""), _) | (_, None) => None,
        (Some(text), _) => Some(When::parse(text, tz)?),
        (None, Some(new_start)) => match (start, end) {
            (Some(old), Some(end))
                if change.start.is_some() && old.all_day == new_start.all_day =>
            {
                recur::end_of(old, end, new_start).map(|e| When {
                    tz: new_start.tz.clone(),
                    ..e
                })
            }
            // Timed became all day or the reverse: the length means nothing.
            (Some(old), Some(_)) if old.all_day != new_start.all_day => None,
            _ => end.map(rezoned).transpose()?,
        },
    };
    if let (Some(a), Some(b)) = (&new_start, &new_end)
        && b.utc_ms < a.utc_ms
    {
        return Err(fail(
            ErrorCode::EndBeforeStart,
            "an event cannot end before it starts",
        ));
    }
    Ok((new_start, new_end))
}
