//! Stable codes for failures, so that a UI never has to read the text.
//!
//! Errors inside the crate are `anyhow` errors. Those a user can run into carry
//! a [`Coded`] somewhere in their chain, which [`AppError`] picks up.

use std::fmt;

use serde::Serialize;

/// What went wrong. Codes are part of the UI API: add, never rename.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    // Input.
    EmptyTitle,
    EmptyName,
    InvalidDate,
    UnknownTimeZone,
    InvalidRrule,
    DateRequired,
    EndBeforeStart,
    InvalidInput,
    InvalidRange,
    InvalidColor,
    InvalidAddress,
    // Records.
    NotFound,
    NotRepeating,
    NotAnOccurrence,
    RepeatingTask,
    NewerData,
    // Devices and pairing.
    UnknownPeer,
    PeerRevoked,
    NetworkUnavailable,
    PeerUnreachable,
    ConnectionRejected,
    InvalidPairingCode,
    OwnPairingCode,
    PairingTimeout,
    PairingRejected,
    PairingCancelled,
    // WebUntis.
    UntisNotSetUp,
    UntisLoginFailed,
    UntisUnavailable,
    UntisNotAllowed,
    /// The other device's user said no to the login.
    UntisDeclined,
    /// The other device did not answer, or is busy with another offer.
    UntisNoAnswer,
    /// The other device's app is too old to take a login.
    UntisPeerOutdated,
    /// The other device accepted, but could not log in or keep the password.
    UntisPeerFailed,
    // Calendar import.
    NotACalendar,
    CalendarUnavailable,
    // Opening and saving the data.
    KeystoreUnavailable,
    KeyMissing,
    DataDamaged,
    Storage,
    /// Anything not expected to happen.
    Internal,
}

/// An error as a UI gets it.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: ErrorCode,
    /// English, with the details. Show it; don't match on it.
    pub message: String,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        Self::new(code_of(&e), format!("{e:#}"))
    }
}

/// A message with its code, usable as an error or as context.
#[derive(Debug)]
pub(crate) struct Coded {
    code: ErrorCode,
    message: String,
}

impl fmt::Display for Coded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Coded {}

pub(crate) fn coded(code: ErrorCode, message: impl Into<String>) -> Coded {
    Coded {
        code,
        message: message.into(),
    }
}

/// A new error with a code.
pub(crate) fn fail(code: ErrorCode, message: impl Into<String>) -> anyhow::Error {
    coded(code, message).into()
}

/// Give an existing error a code, keeping its text.
pub(crate) fn recode(code: ErrorCode) -> impl FnOnce(anyhow::Error) -> anyhow::Error {
    move |e| fail(code, format!("{e:#}"))
}

pub fn code_of(e: &anyhow::Error) -> ErrorCode {
    if let Some(coded) = e.downcast_ref::<Coded>() {
        coded.code
    } else if e.downcast_ref::<std::io::Error>().is_some() {
        ErrorCode::Storage
    } else {
        ErrorCode::Internal
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;
    use crate::{Change, Device, NewTask};

    #[test]
    fn codes_survive_added_context() {
        let e = Err::<(), _>(fail(ErrorCode::NotFound, "nothing with id x"))
            .context("while editing")
            .unwrap_err();
        let shown = AppError::from(e);
        assert_eq!(shown.code, ErrorCode::NotFound);
        assert_eq!(shown.message, "while editing: nothing with id x");

        let e = Err::<(), _>(anyhow::anyhow!("refused"))
            .context(coded(ErrorCode::PeerUnreachable, "could not reach it"))
            .unwrap_err();
        assert_eq!(code_of(&e), ErrorCode::PeerUnreachable);
        assert_eq!(code_of(&anyhow::anyhow!("?")), ErrorCode::Internal);
    }

    #[test]
    fn common_mistakes_have_their_own_codes() {
        let dir = tempfile::TempDir::new().unwrap();
        let device = Device::open(dir.path(), "x").unwrap();
        let code = |r: anyhow::Result<()>| code_of(&r.unwrap_err());
        let task = |title, rrule| NewTask {
            color: None,
            preset: None,
            description: None,
            title,
            due: None,
            rrule,
        };
        assert_eq!(
            code(device.add_task(task("  ", None)).map(drop)),
            ErrorCode::EmptyTitle
        );
        assert_eq!(
            code(device.add_task(task("x", Some("weekly"))).map(drop)),
            ErrorCode::InvalidRrule
        );
        assert_eq!(
            code(device.add_task(task("x", Some("FREQ=DAILY"))).map(drop)),
            ErrorCode::DateRequired
        );
        assert_eq!(
            code(device.update_task("nope", &Change::default())),
            ErrorCode::NotFound
        );
        assert_eq!(
            code(device.cancel_occurrence("nope", "soon")),
            ErrorCode::InvalidDate
        );
        assert_eq!(code(device.remove_peer("nope")), ErrorCode::UnknownPeer);
        assert_eq!(code(device.set_name(" ")), ErrorCode::EmptyName);
    }
}
