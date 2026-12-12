use std::fmt;

use serde::Serialize;

use crate::{addr::ConnPath, error::ErrorCode};

/// Everything the core reports to a UI or log.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Listening {
        port: u16,
    },
    /// A paired peer showed up in discovery.
    PeerFound {
        peer_id: String,
        name: String,
        addr: String,
        via: String,
    },
    Paired {
        peer_id: String,
        name: String,
    },
    Connected {
        peer_id: String,
        name: String,
        path: ConnPath,
        addr: String,
    },
    Disconnected {
        peer_id: String,
        name: String,
        reason: String,
    },
    SyncStarted {
        peer_id: String,
        name: String,
    },
    SyncFinished {
        peer_id: String,
        name: String,
    },
    /// A device was revoked, here or elsewhere, and is now refused.
    Revoked {
        peer_id: String,
        name: String,
        /// It is this device: the others will no longer talk to it.
        this_device: bool,
    },
    /// The task list changed (locally or by sync).
    TasksChanged,
    /// The set of paired peers or their addresses changed.
    PeersChanged,
    Info {
        message: String,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Listening { port } => write!(f, "listening on UDP port {port}"),
            Self::PeerFound {
                name, addr, via, ..
            } => {
                write!(f, "peer found: {name} at {addr} ({via})")
            }
            Self::Paired { name, peer_id } => write!(f, "paired with {name} ({peer_id})"),
            Self::Connected {
                name, path, addr, ..
            } => {
                write!(f, "connected to {name} via {path} ({addr})")
            }
            Self::Disconnected { name, reason, .. } => {
                write!(f, "disconnected from {name}: {reason}")
            }
            Self::SyncStarted { name, .. } => write!(f, "sync with {name} started"),
            Self::SyncFinished { name, .. } => write!(f, "sync with {name} finished"),
            Self::Revoked {
                this_device: true, ..
            } => f.write_str("this device has been revoked by another device"),
            Self::Revoked { name, .. } => write!(f, "{name} was revoked and is now refused"),
            Self::TasksChanged => f.write_str("tasks changed"),
            Self::PeersChanged => f.write_str("peers changed"),
            Self::Info { message } => f.write_str(message),
            Self::Error { message, .. } => write!(f, "error: {message}"),
        }
    }
}
