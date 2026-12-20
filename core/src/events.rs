use std::fmt;

use serde::Serialize;

use crate::{addr::ConnPath, discovery::DiscoveryMode, error::ErrorCode};

/// Why a pairing code stopped working.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairingEnd {
    /// A device paired with it.
    Used,
    Expired,
    Cancelled,
    TooManyAttempts,
}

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
    /// A pairing code this device was showing stopped working.
    PairingEnded {
        reason: PairingEnd,
    },
    /// A paired device changed its name.
    PeerRenamed {
        peer_id: String,
        name: String,
        old_name: String,
    },
    /// This device's name changed.
    NameChanged {
        name: String,
    },
    DiscoveryChanged {
        mode: DiscoveryMode,
    },
    /// A paired device offers its WebUntis login: ask the user.
    UntisOffered {
        peer_id: String,
        name: String,
    },
    /// The offer was answered or withdrawn.
    UntisOfferEnded,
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
            Self::PairingEnded { reason } => f.write_str(match reason {
                PairingEnd::Used => "pairing code used",
                PairingEnd::Expired => "pairing code expired",
                PairingEnd::Cancelled => "pairing code cancelled",
                PairingEnd::TooManyAttempts => "pairing code withdrawn after wrong attempts",
            }),
            Self::PeerRenamed { name, old_name, .. } => {
                write!(f, "{old_name} is now called {name}")
            }
            Self::NameChanged { name } => write!(f, "this device is now called {name}"),
            Self::DiscoveryChanged { mode } => write!(f, "discovery set to {mode:?}"),
            Self::UntisOffered { name, .. } => write!(f, "{name} offers its WebUntis login"),
            Self::UntisOfferEnded => f.write_str("the WebUntis offer is over"),
            Self::TasksChanged => f.write_str("tasks changed"),
            Self::PeersChanged => f.write_str("peers changed"),
            Self::Info { message } => f.write_str(message),
            Self::Error { message, .. } => write!(f, "error: {message}"),
        }
    }
}
