//! A device's local state. Everything here works without a network.

use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::SystemTime,
};

use anyhow::{Context, Result, anyhow};
use tokio::sync::{broadcast, watch};

use crate::{
    Event,
    discovery::DiscoveryMode,
    doc::{CalendarEvent, NewEvent, NewTask, Task, TaskDoc},
    identity::{Fingerprint, Identity},
    revoke::Revocation,
    secrets::SecretStore,
    store::{DOC_FILE, PendingPairing, Settings, Store, TrustedPeer},
};

/// How long a pairing code stays valid.
const PAIRING_TTL_MS: u64 = 5 * 60 * 1000;

type FileStamp = Option<(SystemTime, u64)>;

struct DocState {
    doc: TaskDoc,
    /// What the file looked like when we last read or wrote it.
    stamp: FileStamp,
}

pub struct Device {
    pub identity: Identity,
    key_location: String,
    pub(crate) store: Store,
    doc: Mutex<DocState>,
    events: broadcast::Sender<Event>,
    /// Bumped on every document change; sync sessions watch it.
    changed: watch::Sender<u64>,
    revoked: Mutex<HashSet<Fingerprint>>,
}

impl Device {
    /// Open the data directory, creating identity and settings on first run.
    /// `default_name` is only used when there are no settings yet.
    ///
    /// The private key is kept in a file. Applications should use
    /// [`Device::open_with`] and [`secrets::os_store`](crate::secrets::os_store).
    pub fn open(data_dir: &Path, default_name: &str) -> Result<Self> {
        Self::open_with(data_dir, default_name, None)
    }

    /// Like [`Device::open`], keeping the private key in `secrets`.
    pub fn open_with(
        data_dir: &Path,
        default_name: &str,
        secrets: Option<Arc<dyn SecretStore>>,
    ) -> Result<Self> {
        let store = Store::open(data_dir)?;
        let (identity, key_location, doc) = {
            let _lock = store.lock()?;
            let (identity, key_location) =
                Identity::load_or_create(store.dir(), secrets.as_deref())?;
            if store.settings()?.is_none() {
                store.save_settings(&Settings {
                    name: default_name.to_string(),
                    ..Settings::default()
                })?;
            }
            let path = store.path(DOC_FILE);
            let doc = if path.exists() {
                TaskDoc::load(&std::fs::read(&path)?).context("loading task document")?
            } else {
                TaskDoc::new()
            };
            let stamp = stamp(&path);
            (identity, key_location, DocState { doc, stamp })
        };
        let revoked = store
            .revoked()?
            .iter()
            .map(|hex| Fingerprint::from_hex(hex))
            .collect::<Result<_>>()?;
        let device = Self {
            identity,
            key_location,
            store,
            doc: Mutex::new(doc),
            events: broadcast::channel(256).0,
            changed: watch::channel(0).0,
            revoked: Mutex::new(revoked),
        };
        device.apply_revocations();
        Ok(device)
    }

    pub fn id(&self) -> &str {
        &self.identity.device_id
    }

    /// Where the private key is kept, for display.
    pub fn key_location(&self) -> &str {
        &self.key_location
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    pub(crate) fn emit(&self, event: Event) {
        match &event {
            Event::Error { .. } => tracing::warn!("{event}"),
            Event::TasksChanged | Event::PeersChanged => tracing::debug!("{event}"),
            _ => tracing::info!("{event}"),
        }
        // Fails only when nobody is listening.
        let _ = self.events.send(event);
    }

    pub(crate) fn watch_changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    // --- settings ---------------------------------------------------------

    pub fn settings(&self) -> Settings {
        match self.store.settings() {
            Ok(s) => s.unwrap_or_default(),
            Err(e) => {
                self.emit(Event::Error {
                    message: format!("{e:#}"),
                });
                Settings::default()
            }
        }
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<()> {
        let _lock = self.store.lock()?;
        let mut settings = self.store.settings()?.unwrap_or_default();
        f(&mut settings);
        self.store.save_settings(&settings)
    }

    pub fn set_discovery_mode(&self, mode: DiscoveryMode) -> Result<()> {
        self.update_settings(|s| s.discovery = mode)
    }

    // --- tasks ------------------------------------------------------------

    fn doc(&self) -> MutexGuard<'_, DocState> {
        // A panic while holding the lock cannot leave the CRDT half-written
        // in a way that matters more than losing the whole node.
        self.doc.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn tasks(&self) -> Vec<Task> {
        self.doc().doc.tasks()
    }

    pub fn add_task(&self, new: NewTask<'_>) -> Result<Task> {
        self.edit(|doc| doc.add(new))
    }

    pub fn events(&self) -> Vec<CalendarEvent> {
        self.doc().doc.events()
    }

    pub fn add_event(&self, new: NewEvent<'_>) -> Result<CalendarEvent> {
        self.edit(|doc| doc.add_event(new))
    }

    pub fn delete_event(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.delete_event(id))
    }

    pub fn set_task_done(&self, id: &str, done: bool) -> Result<()> {
        self.edit(|doc| doc.set_done(id, done))
    }

    pub fn set_task_title(&self, id: &str, title: &str) -> Result<()> {
        self.edit(|doc| doc.set_title(id, title))
    }

    pub fn delete_task(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.delete(id))
    }

    fn edit<R>(&self, f: impl FnOnce(&mut TaskDoc) -> Result<R>) -> Result<R> {
        let result = {
            let mut state = self.doc();
            state.doc.check_writable()?;
            let result = f(&mut state.doc)?;
            self.persist(&mut state)?;
            result
        };
        self.notify_changed();
        Ok(result)
    }

    /// Run `f` on the document for the sync protocol. `f` returns whether the
    /// document changed.
    pub(crate) fn with_doc_for_sync<R>(
        &self,
        f: impl FnOnce(&mut TaskDoc) -> Result<(bool, R)>,
    ) -> Result<R> {
        let (changed, result) = {
            let mut state = self.doc();
            let (changed, result) = f(&mut state.doc)?;
            if changed {
                self.persist(&mut state)?;
            }
            (changed, result)
        };
        if changed {
            self.notify_changed();
        }
        Ok(result)
    }

    fn notify_changed(&self) {
        // First, so that sessions woken below no longer trust revoked peers.
        self.apply_revocations();
        self.changed.send_modify(|v| *v += 1);
        self.emit(Event::TasksChanged);
    }

    /// Write the document, first merging whatever another process wrote.
    fn persist(&self, state: &mut DocState) -> Result<()> {
        let _lock = self.store.lock()?;
        let path = self.store.path(DOC_FILE);
        if stamp(&path) != state.stamp && path.exists() {
            let mut on_disk = TaskDoc::load(&std::fs::read(&path)?)?;
            state.doc.merge(&mut on_disk)?;
        }
        crate::store::write_private(&path, &state.doc.save())?;
        state.stamp = stamp(&path);
        Ok(())
    }

    /// Pick up changes written by another process using the same data dir.
    pub(crate) fn reload_if_changed(&self) -> Result<()> {
        let changed = {
            let mut state = self.doc();
            let path = self.store.path(DOC_FILE);
            let current = stamp(&path);
            if current == state.stamp || current.is_none() {
                return Ok(());
            }
            let _lock = self.store.lock()?;
            let mut on_disk = TaskDoc::load(&std::fs::read(&path)?)?;
            state.stamp = stamp(&path);
            state.doc.merge(&mut on_disk)?
        };
        if changed {
            self.notify_changed();
        }
        Ok(())
    }

    // --- revocation -------------------------------------------------------

    fn revoked_set(&self) -> MutexGuard<'_, HashSet<Fingerprint>> {
        self.revoked.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_revoked(&self, fp: Fingerprint) -> bool {
        self.revoked_set().contains(&fp)
    }

    /// Revoke a paired device for every device sharing this document. It
    /// cannot be paired again unless it creates a new identity.
    pub fn revoke_peer(&self, id: &str) -> Result<()> {
        let peer = self
            .peer(id)
            .ok_or_else(|| anyhow!("no paired peer with id {id}"))?;
        let target = Fingerprint::from_hex(&peer.fingerprint)?;
        let revocation = Revocation::sign(&self.identity, target, crate::now_ms())?;
        {
            let mut state = self.doc();
            state.doc.add_revocation(&revocation)?;
            self.persist(&mut state)?;
        }
        self.notify_changed();
        Ok(())
    }

    /// Act on revocations in the document that we have not seen yet.
    fn apply_revocations(&self) {
        let entries = self.doc().doc.revocations();
        let mut new = Vec::new();
        for entry in entries {
            match entry.verify() {
                Ok((target, _)) if !self.is_revoked(target) => new.push(target),
                Ok(_) => {}
                Err(e) => tracing::warn!("ignoring a revocation: {e:#}"),
            }
        }
        if new.is_empty() {
            return;
        }
        self.revoked_set().extend(new.iter().copied());
        if new.contains(&self.identity.fingerprint) {
            self.emit(Event::Error {
                message: "this device has been revoked by another device".into(),
            });
        }
        let hex: Vec<String> = new.iter().map(|f| f.to_hex()).collect();
        let removed = self.store.add_revoked(&hex).and_then(|()| {
            self.store.update_peers(|peers| {
                let (gone, kept) = std::mem::take(peers)
                    .into_iter()
                    .partition::<Vec<_>, _>(|p| hex.contains(&p.fingerprint));
                *peers = kept;
                gone
            })
        });
        match removed {
            Ok(gone) => {
                for p in gone {
                    self.emit(Event::Revoked {
                        peer_id: p.id,
                        name: p.name,
                    });
                    self.emit(Event::PeersChanged);
                }
            }
            // Still refused: the in-memory set is checked on every connection.
            Err(e) => self.emit(Event::Error {
                message: format!("saving revocation: {e:#}"),
            }),
        }
    }

    // --- peers ------------------------------------------------------------

    pub fn peers(&self) -> Vec<TrustedPeer> {
        match self.store.peers() {
            Ok(p) => p,
            Err(e) => {
                self.emit(Event::Error {
                    message: format!("{e:#}"),
                });
                Vec::new()
            }
        }
    }

    pub fn peer(&self, id: &str) -> Option<TrustedPeer> {
        self.peers().into_iter().find(|p| p.id == id)
    }

    pub(crate) fn peer_by_fingerprint(&self, fp: Fingerprint) -> Option<TrustedPeer> {
        if self.is_revoked(fp) {
            return None;
        }
        let hex = fp.to_hex();
        self.peers().into_iter().find(|p| p.fingerprint == hex)
    }

    pub(crate) fn update_peer(&self, id: &str, f: impl FnOnce(&mut TrustedPeer)) -> Result<()> {
        self.store.update_peers(|peers| {
            if let Some(p) = peers.iter_mut().find(|p| p.id == id) {
                f(p);
            }
        })
    }

    /// Add a peer, or replace it if it was paired before.
    pub(crate) fn trust_peer(&self, mut peer: TrustedPeer) -> Result<()> {
        if self.is_revoked(Fingerprint::from_hex(&peer.fingerprint)?) {
            return Err(anyhow!("{} has been revoked", peer.name));
        }
        self.store.update_peers(|peers| {
            if let Some(i) = peers.iter().position(|p| p.id == peer.id) {
                peer.keep_knowledge_of(&peers[i]);
                peers[i] = peer;
            } else {
                peers.push(peer);
            }
        })?;
        self.emit(Event::PeersChanged);
        Ok(())
    }

    /// Forget a peer. Its next connection attempt is rejected.
    pub fn remove_peer(&self, id: &str) -> Result<()> {
        self.store
            .update_peers(|peers| peers.retain(|p| p.id != id))?;
        self.emit(Event::PeersChanged);
        Ok(())
    }

    /// Add an address (`host`, `ip` or `host:port`) to try for a peer.
    pub fn add_manual_address(&self, peer_id: &str, address: &str) -> Result<()> {
        let address = address.trim().to_string();
        crate::discovery::parse_host_port(&address, 1)?;
        let found = self.store.update_peers(|peers| {
            let Some(p) = peers.iter_mut().find(|p| p.id == peer_id) else {
                return false;
            };
            if !p.manual_addresses.contains(&address) {
                p.manual_addresses.push(address.clone());
            }
            true
        })?;
        if !found {
            return Err(anyhow!("no paired peer with id {peer_id}"));
        }
        self.emit(Event::PeersChanged);
        Ok(())
    }

    pub fn remove_manual_address(&self, peer_id: &str, address: &str) -> Result<()> {
        self.update_peer(peer_id, |p| p.manual_addresses.retain(|a| a != address))?;
        self.emit(Event::PeersChanged);
        Ok(())
    }

    /// Forget every address stored for a peer, both reported and typed in.
    pub fn clear_addresses(&self, peer_id: &str) -> Result<()> {
        self.update_peer(peer_id, |p| {
            p.addresses.clear();
            p.manual_addresses.clear();
        })?;
        self.emit(Event::PeersChanged);
        Ok(())
    }

    // --- pairing window ---------------------------------------------------

    /// Open a pairing window and return its one-time secret.
    pub(crate) fn start_pairing_window(&self) -> Result<[u8; 16]> {
        let mut secret = [0u8; 16];
        getrandom::fill(&mut secret).map_err(|e| anyhow!("random: {e}"))?;
        let _lock = self.store.lock()?;
        self.store.set_pending_pairing(Some(&PendingPairing {
            secret,
            expires_at: crate::now_ms() + PAIRING_TTL_MS,
            failures: 0,
        }))?;
        Ok(secret)
    }

    /// True while a pairing code is waiting to be used.
    pub fn pairing_window_open(&self) -> bool {
        matches!(self.store.pending_pairing(), Ok(Some(_)))
    }

    pub fn cancel_pairing(&self) -> Result<()> {
        let _lock = self.store.lock()?;
        self.store.set_pending_pairing(None)
    }
}

fn stamp(path: &Path) -> FileStamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_data_is_read_only() {
        let dir = tempfile::TempDir::new().unwrap();
        let device = Device::open(dir.path(), "x").unwrap();
        let task = device
            .add_task(NewTask {
                title: "written by us",
                ..NewTask::default()
            })
            .unwrap();
        device
            .with_doc_for_sync(|d| {
                d.set_schema_version(crate::doc::SCHEMA_VERSION + 1);
                Ok((true, ()))
            })
            .unwrap();

        assert!(device.add_task(NewTask::default()).is_err());
        assert!(device.set_task_done(&task.id, true).is_err());
        assert!(device.delete_task(&task.id).is_err());
        assert_eq!(device.tasks().len(), 1);
    }
}
