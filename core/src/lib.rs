//! Peer-to-peer sync between paired devices.
//!
//! This crate holds all logic and has no UI dependencies. The two entry points:
//!
//! * [`Device`]: the on-disk state (identity, trusted peers, task document).
//!   Works fully offline.
//! * [`Node`]: networking on top of a `Device` (pairing, discovery, transport,
//!   sync). Needs a tokio runtime.
//!
//! The public surface uses plain structs, strings and one event enum so that it
//! can be wrapped by UniFFI or flutter_rust_bridge later.

pub mod addr;
#[cfg(test)]
mod breakage;
mod device;
pub mod discovery;
pub mod doc;
mod edit;
mod error;
mod events;
pub mod ics;
pub mod identity;
#[cfg(test)]
mod large;
mod node;
pub mod pairing;
mod query;
mod recur;
pub mod reminders;
mod repeats;
pub mod revoke;
pub mod secrets;
mod store;
pub mod time;
pub mod tls;
pub mod untis;
mod vault;
mod wire;

pub use addr::ConnPath;
pub use device::Device;
pub use discovery::{Candidate, DiscoveryMode, PeerLocator};
pub use doc::{
    CalendarEvent, ColorPreset, DEFAULT_COLOR, ImportGroup, ImportOptions, Imported, Kind,
    NewEvent, NewTask, Note, NoteInfo, SavedNote, StoredItem, Task, Trashed,
};
pub use edit::Change;
pub use error::{AppError, ErrorCode, code_of};
pub use events::{Event, PairingEnd};
pub use ics::CalendarPreview;
pub use node::{Node, NodeOptions, PeerStatus};
pub use query::{ItemPage, MAX_PAGE, PageRequest, TaskStatus};
pub use recur::{Agenda, Exception, Item};
pub use revoke::RevokedDevice;
pub use store::{Settings, StoredAddr, TrustedPeer};
pub use time::When;

/// Default UDP port for the QUIC endpoint.
pub const DEFAULT_PORT: u16 = 47600;

pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
