//! A device's local state. Everything here works without a network.

use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, anyhow};
use tokio::sync::{broadcast, watch};

use crate::{
    Event, PairingEnd,
    discovery::DiscoveryMode,
    doc::{
        CalendarEvent, ColorPreset, ImportGroup, ImportOptions, Imported, NewEvent, NewTask, Note,
        NoteInfo, SavedNote, StoredItem, Task, TaskDoc, Trashed,
    },
    edit::Change,
    error::{ErrorCode, code_of, coded, fail, recode},
    ics::{self, CalendarPreview, Entry},
    identity::{Fingerprint, Identity},
    query::{DateRange, ItemPage, PageRequest, TaskStatus},
    recur::{Agenda, Item},
    revoke::{Revocation, RevokedDevice},
    secrets::SecretStore,
    store::{DOC_FILE, PendingPairing, Settings, Store, ToTell, TrustedPeer},
    vault::{Vault, is_encrypted},
};

type FileStamp = Option<(SystemTime, u64)>;

struct DocState {
    doc: TaskDoc,
    /// What the file looked like when we last read or wrote it.
    stamp: FileStamp,
}

/// How long a revoked device is tried to be told: 30 days.
const TELL_FOR_MS: u64 = 30 * 24 * 60 * 60 * 1000;

pub struct Device {
    pub identity: Identity,
    key_location: String,
    /// Encrypts the document file.
    pub(crate) vault: Vault,
    /// Where the private key and the WebUntis password are kept, if anywhere.
    pub(crate) secrets: Option<Arc<dyn SecretStore>>,
    pub(crate) store: Store,
    pub(crate) untis: crate::untis::DeviceUntis,
    doc: Mutex<DocState>,
    events: broadcast::Sender<Event>,
    /// Bumped on every document change; sync sessions watch it.
    changed: watch::Sender<u64>,
    revoked: Mutex<HashSet<Fingerprint>>,
    /// The name and discovery mode last reported in events.
    announced: Mutex<(String, DiscoveryMode)>,
    /// The settings file was damaged at the start, and replaced.
    settings_reset: bool,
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
        let mut settings_reset = false;
        let (identity, key_location, vault, doc) = {
            let _lock = store.lock()?;
            let (identity, key_location) =
                Identity::load_or_create(store.dir(), secrets.as_deref())?;
            // Names and settings are worth less than the data: a damaged file
            // must not lock that away.
            let found = match store.settings() {
                Ok(found) => found,
                Err(e) if code_of(&e) == ErrorCode::DataDamaged => {
                    tracing::warn!("starting with standard settings: {e:#}");
                    store.set_settings_aside()?;
                    settings_reset = true;
                    None
                }
                Err(e) => return Err(e),
            };
            if found.is_none() {
                store.save_settings(&Settings {
                    name: default_name.to_string(),
                    ..Settings::default()
                })?;
            }
            let path = store.path(DOC_FILE);
            let bytes = if path.exists() {
                let bytes = std::fs::read(&path)?;
                // Never written like that: a crash of the system can leave it.
                // Taken for no data, the next save would make that true.
                if bytes.is_empty() {
                    return Err(fail(
                        ErrorCode::DataDamaged,
                        format!("the data file is empty: {}", path.display()),
                    ));
                }
                Some(bytes)
            } else {
                None
            };
            let encrypted = bytes.as_deref().is_some_and(is_encrypted);
            let vault = Vault::open(
                store.dir(),
                &identity.device_id,
                secrets.as_deref(),
                encrypted,
            )?;
            let doc = match bytes {
                Some(bytes) => {
                    let plain = if encrypted {
                        vault.open_sealed(&bytes)?
                    } else {
                        bytes
                    };
                    let mut doc = TaskDoc::load(&plain)
                        .context(coded(ErrorCode::DataDamaged, "loading task document"))?;
                    if !encrypted {
                        // Written before encryption: rewrite it at once.
                        crate::store::write_private(&path, &vault.seal(&doc.save())?)?;
                    }
                    doc
                }
                None => TaskDoc::new(),
            };
            let stamp = stamp(&path);
            (identity, key_location, vault, DocState { doc, stamp })
        };
        let revoked = store
            .revoked()?
            .iter()
            .map(|hex| Fingerprint::from_hex(hex))
            .collect::<Result<_>>()?;
        let settings = store.settings()?.unwrap_or_default();
        let device = Self {
            identity,
            key_location,
            vault,
            secrets: secrets.clone(),
            untis: Default::default(),
            store,
            doc: Mutex::new(doc),
            events: broadcast::channel(256).0,
            changed: watch::channel(0).0,
            revoked: Mutex::new(revoked),
            announced: Mutex::new((settings.name, settings.discovery)),
            settings_reset,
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

    /// Where the key that encrypts the data is kept, for display.
    pub fn data_key_location(&self) -> &str {
        &self.vault.location
    }

    /// The settings were damaged, and standard ones are in use since the start.
    pub fn settings_were_reset(&self) -> bool {
        self.settings_reset
    }

    /// Set when the data key is only in a file.
    pub fn data_key_warning(&self) -> Option<&'static str> {
        self.vault.in_file.then_some(
            "The key to your data is stored next to it, so encryption protects little on this \
             device. Set up or unlock a keystore.",
        )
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
                    code: code_of(&e),
                    message: format!("{e:#}"),
                });
                Settings::default()
            }
        }
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<()> {
        {
            let _lock = self.store.lock()?;
            let mut settings = self.store.settings()?.unwrap_or_default();
            f(&mut settings);
            self.store.save_settings(&settings)?;
        }
        self.announce_settings();
        Ok(())
    }

    /// Report a new name or discovery mode once, whoever saved it.
    pub(crate) fn announce_settings(&self) {
        let settings = self.settings();
        let (name, mode) = {
            let mut known = self.announced.lock().unwrap_or_else(|e| e.into_inner());
            let name = (known.0 != settings.name).then(|| settings.name.clone());
            let mode = (known.1 != settings.discovery).then_some(settings.discovery);
            *known = (settings.name, settings.discovery);
            (name, mode)
        };
        if let Some(name) = name {
            self.emit(Event::NameChanged { name });
        }
        if let Some(mode) = mode {
            self.emit(Event::DiscoveryChanged { mode });
        }
    }

    /// Change the name paired devices see.
    pub fn set_name(&self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(fail(ErrorCode::EmptyName, "the name cannot be empty"));
        }
        self.update_settings(|s| s.name = name.to_string())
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

    /// See [`TaskDoc::known_entries`].
    pub fn known_entries(
        &self,
        name: &str,
        entries: &[Entry],
    ) -> std::collections::BTreeSet<String> {
        self.doc().doc.known_entries(name, entries)
    }

    /// What a calendar, pasted or behind a link, would add. Downloads, so it
    /// blocks.
    pub fn preview_calendar(&self, source: &str) -> Result<CalendarPreview> {
        let text = ics::load(source)?;
        let found = ics::read_here(&text)?;
        let (known, group) = {
            let state = self.doc();
            (
                state.doc.known_entries(&found.name, &found.entries),
                state.doc.group_plan(&found.name, &found.entries),
            )
        };
        Ok(CalendarPreview::new(text, found, &known, group))
    }

    /// Add the calendar a preview was made of.
    pub fn import_calendar(&self, text: &str, options: &ImportOptions) -> Result<Imported> {
        let found = ics::read_here(text)?;
        self.import(&found.name, &found.entries, options)
    }

    /// Add what was read from a calendar file.
    pub fn import(
        &self,
        name: &str,
        entries: &[Entry],
        options: &ImportOptions,
    ) -> Result<Imported> {
        self.edit(|doc| doc.import(name, entries, options))
    }

    /// See [`TaskDoc::erase_all`].
    pub fn erase_all(&self) -> Result<()> {
        self.edit(|doc| doc.erase_all())
    }

    /// See [`TaskDoc::imports`].
    pub fn imports(&self) -> Vec<ImportGroup> {
        self.doc().doc.imports()
    }

    /// Download a calendar again and add what is new in it, so it blocks.
    pub fn refresh_import(&self, group: &str) -> Result<Imported> {
        let link = self.doc().doc.import_link(group)?;
        let found = ics::read_here(&ics::load(&link)?)?;
        self.edit(|doc| doc.refresh_import(group, &found.entries))
    }

    pub fn delete_import(&self, group: &str) -> Result<()> {
        self.edit(|doc| doc.delete_import(group))
    }

    pub fn undo_import(&self, ids: &[String]) -> Result<()> {
        self.edit(|doc| doc.remove_imported(ids))
    }

    pub fn delete_event(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.trash(id))
    }

    /// Tasks and events as they should be listed on `today` (`YYYY-MM-DD`).
    pub fn agenda(&self, today: &str) -> Result<Agenda> {
        Ok(self.doc().doc.agenda(parse_date(today)?))
    }

    /// A page of tasks. `from` and `to` go together; see [`TaskDoc::list_tasks`].
    pub fn list_tasks(
        &self,
        today: &str,
        range: Option<(&str, &str)>,
        status: TaskStatus,
        page: PageRequest,
    ) -> Result<ItemPage> {
        let range = range.map(|(from, to)| date_range(from, to)).transpose()?;
        let today = parse_date(today)?;
        self.doc().doc.list_tasks(today, range, status, page)
    }

    /// A page of the events between two dates.
    pub fn list_events(&self, from: &str, to: &str, page: PageRequest) -> Result<ItemPage> {
        let range = date_range(from, to)?;
        self.doc().doc.list_events(range, page)
    }

    /// A task or event as stored.
    pub fn item(&self, id: &str) -> Result<StoredItem> {
        self.doc().doc.item_by_id(id)
    }

    pub fn update_task(&self, id: &str, change: &Change<'_>) -> Result<()> {
        self.edit(|doc| doc.update_task(id, change))
    }

    pub fn update_event(&self, id: &str, change: &Change<'_>) -> Result<()> {
        self.edit(|doc| doc.update_event(id, change))
    }

    /// Color presets, oldest first.
    pub fn presets(&self) -> Vec<ColorPreset> {
        self.doc().doc.presets()
    }

    pub fn add_preset(&self, name: Option<&str>, color: &str) -> Result<ColorPreset> {
        self.edit(|doc| doc.add_preset(name, color))
    }

    pub fn update_preset(&self, id: &str, name: Option<&str>, color: Option<&str>) -> Result<()> {
        self.edit(|doc| doc.update_preset(id, name, color))
    }

    pub fn delete_preset(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.delete_preset(id))
    }

    /// Notes without their text; see [`TaskDoc::notes`].
    pub fn notes(&self, deleted: bool) -> Vec<NoteInfo> {
        self.doc().doc.notes(deleted)
    }

    pub fn note(&self, id: &str) -> Result<Note> {
        self.doc().doc.note(id)
    }

    pub fn add_note(
        &self,
        name: Option<&str>,
        color: Option<&str>,
        preset: Option<&str>,
    ) -> Result<String> {
        self.edit(|doc| doc.add_note(name, color, preset))
    }

    pub fn update_note(
        &self,
        id: &str,
        name: Option<&str>,
        color: Option<&str>,
        preset: Option<&str>,
    ) -> Result<()> {
        self.edit(|doc| doc.update_note(id, name, color, preset))
    }

    pub fn save_note(&self, id: &str, text: &str, version: &str) -> Result<SavedNote> {
        self.edit(|doc| doc.save_note(id, text, version))
    }

    pub fn delete_note(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.delete_note(id))
    }

    pub fn restore_note(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.restore_note(id))
    }

    pub fn purge_note(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.purge_note(id))
    }

    /// See [`TaskDoc::set_repeat`].
    pub fn set_repeat(&self, id: &str, from: Option<&str>, rule: &str) -> Result<String> {
        let from = from
            .map(str::parse)
            .transpose()
            .map_err(|_| crate::error::fail(crate::ErrorCode::InvalidDate, "not a date"))?;
        self.edit(|doc| doc.set_repeat(id, from, rule))
    }

    pub fn set_reminder(&self, id: &str, remind: &str) -> Result<()> {
        self.edit(|doc| doc.set_reminder(id, remind))
    }

    /// Leave out one date of a series.
    pub fn cancel_occurrence(&self, id: &str, date: &str) -> Result<()> {
        let date = parse_date(date)?;
        self.edit(|doc| doc.set_cancelled(id, date, true))
    }

    /// Bring a cancelled date back, with any changes it had.
    pub fn restore_occurrence(&self, id: &str, date: &str) -> Result<()> {
        let date = parse_date(date)?;
        self.edit(|doc| doc.set_cancelled(id, date, false))
    }

    pub fn edit_occurrence(&self, id: &str, date: &str, change: &Change<'_>) -> Result<()> {
        let date = parse_date(date)?;
        self.edit(|doc| doc.edit_occurrence(id, date, change))
    }

    /// Make one date follow the series again.
    pub fn reset_occurrence(&self, id: &str, date: &str) -> Result<()> {
        let date = parse_date(date)?;
        self.edit(|doc| doc.reset_occurrence(id, date))
    }

    pub fn cancelled_occurrences(&self, id: &str) -> Result<Vec<Item>> {
        self.doc().doc.cancelled_occurrences(id)
    }

    pub fn set_occurrence_done(&self, id: &str, date: &str, done: bool) -> Result<()> {
        let date = parse_date(date)?;
        self.edit(|doc| doc.set_occurrence_done(id, date, done))
    }

    pub fn set_task_done(&self, id: &str, done: bool) -> Result<()> {
        self.edit(|doc| doc.set_done(id, done))
    }

    pub fn delete_task(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.trash(id))
    }

    /// See [`TaskDoc::trashed`].
    pub fn trashed(&self) -> Vec<Trashed> {
        self.doc().doc.trashed()
    }

    pub fn notify_on_start(&self) -> bool {
        self.doc().doc.notify_on_start()
    }

    pub fn set_notify_on_start(&self, on: bool) -> Result<()> {
        self.edit(|doc| doc.set_notify_on_start(on))
    }

    pub fn trash_days(&self) -> u32 {
        self.doc().doc.trash_days()
    }

    pub fn set_trash_days(&self, days: u32) -> Result<()> {
        self.edit(|doc| doc.set_trash_days(days))
    }

    /// Remove what has been deleted for too long, if there is any.
    pub fn empty_expired(&self) -> Result<()> {
        if !self.doc().doc.has_expired() {
            return Ok(());
        }
        self.edit(|doc| doc.empty_expired(crate::now_ms()))
    }

    pub fn restore_item(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.untrash(id))
    }

    /// See [`TaskDoc::empty_trash`].
    pub fn empty_trash(&self, notes: bool) -> Result<()> {
        self.edit(|doc| doc.empty_trash(notes))
    }

    pub fn purge_item(&self, id: &str) -> Result<()> {
        self.edit(|doc| doc.purge(id))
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

    fn read_doc(&self, path: &Path) -> Result<TaskDoc> {
        TaskDoc::load(&self.vault.open_sealed(&std::fs::read(path)?)?)
    }

    /// Write the document, first merging whatever another process wrote.
    fn persist(&self, state: &mut DocState) -> Result<()> {
        let _lock = self.store.lock()?;
        let path = self.store.path(DOC_FILE);
        if stamp(&path) != state.stamp && path.exists() {
            state.doc.merge(&mut self.read_doc(&path)?)?;
        }
        crate::store::write_private(&path, &self.vault.seal(&state.doc.save())?)?;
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
            let mut on_disk = self.read_doc(&path)?;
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
        let peer = self.peer(id).ok_or_else(|| {
            fail(
                ErrorCode::UnknownPeer,
                format!("no paired peer with id {id}"),
            )
        })?;
        let target = Fingerprint::from_hex(&peer.fingerprint)?;
        let mut revocation = Revocation::sign(&self.identity, target, crate::now_ms())?;
        revocation.id = Some(peer.id);
        revocation.name = Some(peer.name);
        {
            let mut state = self.doc();
            state.doc.add_revocation(&revocation)?;
            self.persist(&mut state)?;
        }
        self.notify_changed();
        Ok(())
    }

    pub fn this_device_revoked(&self) -> bool {
        self.is_revoked(self.identity.fingerprint)
    }

    /// Every revoked device, oldest revocation first.
    pub fn revoked_devices(&self) -> Vec<RevokedDevice> {
        let entries = self.doc().doc.revocations();
        let fingerprints: Vec<Fingerprint> = self.revoked_set().iter().copied().collect();
        let mut devices: Vec<RevokedDevice> = fingerprints
            .into_iter()
            .map(|fp| self.describe_revoked(fp, &entries))
            .collect();
        devices.sort_by(|a, b| (a.revoked_at, &a.id).cmp(&(b.revoked_at, &b.id)));
        devices
    }

    /// What the document says about one revoked device.
    fn describe_revoked(&self, fp: Fingerprint, entries: &[Revocation]) -> RevokedDevice {
        let hex = fp.to_hex();
        // Several devices may have revoked it: the first one counts.
        let found = entries
            .iter()
            .filter_map(|e| {
                let (target, signer) = e.verify().ok()?;
                (target == fp).then_some((e, signer))
            })
            .min_by_key(|(e, signer)| (e.revoked_at, signer.clone()));
        let this_device = fp == self.identity.fingerprint;
        RevokedDevice {
            id: match found.as_ref().and_then(|(e, _)| e.id.clone()) {
                _ if this_device => self.identity.device_id.clone(),
                Some(id) => id,
                None => hex,
            },
            name: found.as_ref().and_then(|(e, _)| e.name.clone()),
            revoked_at: found.as_ref().map(|(e, _)| e.revoked_at),
            revoked_by: found.map(|(_, signer)| signer),
            this_device,
        }
    }

    /// Act on revocations in the document that we have not seen yet.
    fn apply_revocations(&self) {
        let entries = self.doc().doc.revocations();
        let mut new: Vec<Fingerprint> = Vec::new();
        for entry in &entries {
            match entry.verify() {
                Ok((target, _)) if !self.is_revoked(target) && !new.contains(&target) => {
                    new.push(target)
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("ignoring a revocation: {e:#}"),
            }
        }
        if new.is_empty() {
            return;
        }
        self.revoked_set().extend(new.iter().copied());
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
        let gone = removed.unwrap_or_else(|e| {
            // Still refused: the in-memory set is checked on every connection.
            self.emit(Event::Error {
                code: ErrorCode::Storage,
                message: format!("saving revocation: {e:#}"),
            });
            Vec::new()
        });
        self.remember_to_tell(&gone);
        for (fp, hex) in new.iter().zip(&hex) {
            let device = self.describe_revoked(*fp, &entries);
            let known = gone.iter().find(|p| &p.fingerprint == hex);
            self.emit(Event::Revoked {
                name: known
                    .map(|p| p.name.clone())
                    .or(device.name)
                    .unwrap_or_else(|| device.id.clone()),
                peer_id: device.id,
                this_device: device.this_device,
            });
        }
        self.emit(Event::PeersChanged);
    }

    // --- telling the revoked device ---------------------------------------

    fn remember_to_tell(&self, gone: &[TrustedPeer]) {
        if gone.is_empty() {
            return;
        }
        let since = crate::now_ms();
        let saved = self.store.update_to_tell(|all| {
            all.extend(gone.iter().map(|peer| ToTell {
                peer: peer.clone(),
                since,
            }));
        });
        if let Err(e) = saved {
            // Only the notice is lost: the device is refused either way.
            tracing::warn!("cannot note whom to tell of a revocation: {e:#}");
        }
    }

    /// Revoked devices still to be told. Given up on after a while.
    pub(crate) fn to_tell(&self) -> Vec<TrustedPeer> {
        let all = self.store.to_tell().unwrap_or_else(|e| {
            tracing::warn!("cannot read whom to tell of a revocation: {e:#}");
            Vec::new()
        });
        let now = crate::now_ms();
        all.into_iter()
            .filter(|t| now.saturating_sub(t.since) < TELL_FOR_MS)
            .map(|t| t.peer)
            .collect()
    }

    pub(crate) fn told(&self, id: &str) -> Result<()> {
        self.store
            .update_to_tell(|all| all.retain(|t| t.peer.id != id))
    }

    /// The signed entry that revokes this certificate.
    pub(crate) fn revocation_of(&self, target: Fingerprint) -> Option<Revocation> {
        let entries = self.doc().doc.revocations();
        entries
            .into_iter()
            .find(|e| e.verify().is_ok_and(|(t, _)| t == target))
    }

    /// Another device says this one is revoked. The caller must have checked
    /// that it is a paired one: such a device could write the same entry into
    /// the shared document.
    pub(crate) fn accept_revocation_notice(&self, revocation: &Revocation) -> Result<()> {
        let (target, _) = revocation.verify()?;
        if target != self.identity.fingerprint {
            anyhow::bail!("a revocation notice for another device");
        }
        if self.this_device_revoked() {
            return Ok(());
        }
        {
            let mut state = self.doc();
            state.doc.add_revocation(revocation)?;
            self.persist(&mut state)?;
        }
        self.notify_changed();
        Ok(())
    }

    // --- peers ------------------------------------------------------------

    pub fn peers(&self) -> Vec<TrustedPeer> {
        match self.store.peers() {
            Ok(p) => p,
            Err(e) => {
                self.emit(Event::Error {
                    code: code_of(&e),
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
            return Err(fail(
                ErrorCode::PeerRevoked,
                format!("{} has been revoked", peer.name),
            ));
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
        let found = self.store.update_peers(|peers| {
            let before = peers.len();
            peers.retain(|p| p.id != id);
            peers.len() < before
        })?;
        if !found {
            return Err(unknown_peer(id));
        }
        self.emit(Event::PeersChanged);
        Ok(())
    }

    /// Add an address (`host`, `ip` or `host:port`) to try for a peer.
    pub fn add_manual_address(&self, peer_id: &str, address: &str) -> Result<()> {
        let address = address.trim().to_string();
        crate::discovery::parse_host_port(&address, 1)
            .map_err(recode(ErrorCode::InvalidAddress))?;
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
            return Err(fail(
                ErrorCode::UnknownPeer,
                format!("no paired peer with id {peer_id}"),
            ));
        }
        self.emit(Event::PeersChanged);
        Ok(())
    }

    pub fn remove_manual_address(&self, peer_id: &str, address: &str) -> Result<()> {
        if self.peer(peer_id).is_none() {
            return Err(unknown_peer(peer_id));
        }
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
    pub(crate) fn start_pairing_window(&self, ttl: Duration) -> Result<[u8; 16]> {
        let mut secret = [0u8; 16];
        getrandom::fill(&mut secret).map_err(|e| anyhow!("random: {e}"))?;
        let _lock = self.store.lock()?;
        self.store.set_pending_pairing(Some(&PendingPairing {
            secret,
            expires_at: crate::now_ms() + ttl.as_millis() as u64,
            failures: 0,
        }))?;
        Ok(secret)
    }

    /// True while a pairing code is waiting to be used.
    pub fn pairing_window_open(&self) -> bool {
        matches!(self.store.pending_pairing(), Ok(Some(_)))
    }

    /// When the open pairing window closes by itself, in Unix milliseconds.
    pub(crate) fn pairing_expiry(&self) -> Option<u64> {
        let pending = self.store.pending_pairing().ok().flatten();
        pending.map(|p| p.expires_at)
    }

    pub fn cancel_pairing(&self) -> Result<()> {
        let open = {
            let _lock = self.store.lock()?;
            let open = self.store.pending_pairing()?.is_some();
            self.store.set_pending_pairing(None)?;
            open
        };
        if open {
            self.emit(Event::PairingEnded {
                reason: PairingEnd::Cancelled,
            });
        }
        Ok(())
    }
}

fn unknown_peer(id: &str) -> anyhow::Error {
    fail(
        ErrorCode::UnknownPeer,
        format!("no paired peer with id {id}"),
    )
}

fn date_range(from: &str, to: &str) -> Result<DateRange> {
    Ok(DateRange {
        from: parse_date(from)?,
        to: parse_date(to)?,
    })
}

fn parse_date(date: &str) -> Result<jiff::civil::Date> {
    date.parse().with_context(|| {
        coded(
            ErrorCode::InvalidDate,
            format!("not a date (YYYY-MM-DD): {date:?}"),
        )
    })
}

fn stamp(path: &Path) -> FileStamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;

    const SECRET: &str = "very secret homework";

    fn open(dir: &Path, store: &Arc<MemoryStore>) -> Result<Device> {
        Device::open_with(dir, "x", Some(store.clone()))
    }

    fn add_secret(device: &Device) {
        device
            .add_task(NewTask {
                title: SECRET,
                ..NewTask::default()
            })
            .unwrap();
    }

    fn doc_bytes(dir: &Path) -> Vec<u8> {
        std::fs::read(dir.join(DOC_FILE)).unwrap()
    }

    fn contains_secret(bytes: &[u8]) -> bool {
        bytes.windows(SECRET.len()).any(|w| w == SECRET.as_bytes())
    }

    #[test]
    fn the_document_is_encrypted_at_rest() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = Arc::new(MemoryStore::default());
        let device = open(dir.path(), &store).unwrap();
        add_secret(&device);
        assert_eq!(device.data_key_location(), "test keystore");
        assert!(device.data_key_warning().is_none());
        let bytes = doc_bytes(dir.path());
        assert!(is_encrypted(&bytes) && !contains_secret(&bytes));
        assert!(!dir.path().join("data.key").exists());
        drop(device);
        assert_eq!(open(dir.path(), &store).unwrap().tasks()[0].title, SECRET);
    }

    #[test]
    fn a_locked_keystore_leaves_the_data_alone() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = Arc::new(MemoryStore::default());
        add_secret(&open(dir.path(), &store).unwrap());
        let before = doc_bytes(dir.path());

        // The whole keystore, and then only the data key.
        for suffix in ["", ".data"] {
            *store.locked.lock().unwrap() = Some(suffix.into());
            let error = format!("{:#}", open(dir.path(), &store).err().unwrap());
            assert!(error.contains("unlock the test keystore"), "{error}");
            let code = code_of(&open(dir.path(), &store).err().unwrap());
            assert_eq!(code, ErrorCode::KeystoreUnavailable);
            assert_eq!(doc_bytes(dir.path()), before);
            assert!(!dir.path().join("data.key").exists());
        }

        *store.locked.lock().unwrap() = None;
        assert_eq!(open(dir.path(), &store).unwrap().tasks()[0].title, SECRET);
    }

    #[test]
    fn a_lost_key_or_damaged_file_is_not_overwritten() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = Arc::new(MemoryStore::default());
        add_secret(&open(dir.path(), &store).unwrap());
        let good = doc_bytes(dir.path());

        let mut damaged = good.clone();
        *damaged.last_mut().unwrap() ^= 1;
        std::fs::write(dir.path().join(DOC_FILE), &damaged).unwrap();
        let code = code_of(&open(dir.path(), &store).err().unwrap());
        assert_eq!(code, ErrorCode::DataDamaged);
        assert_eq!(doc_bytes(dir.path()), damaged);

        std::fs::write(dir.path().join(DOC_FILE), &good).unwrap();
        store
            .secrets
            .lock()
            .unwrap()
            .retain(|account, _| !account.ends_with(".data"));
        let code = code_of(&open(dir.path(), &store).err().unwrap());
        assert_eq!(code, ErrorCode::KeyMissing);
        assert_eq!(doc_bytes(dir.path()), good);
    }

    #[test]
    fn without_a_keystore_the_key_is_a_file_until_there_is_one() {
        let dir = tempfile::TempDir::new().unwrap();
        let device = Device::open(dir.path(), "x").unwrap();
        add_secret(&device);
        assert!(device.data_key_warning().is_some());
        assert!(dir.path().join("data.key").exists());
        assert!(!contains_secret(&doc_bytes(dir.path())));
        drop(device);

        let store = Arc::new(MemoryStore::default());
        let device = open(dir.path(), &store).unwrap();
        assert!(device.data_key_warning().is_none());
        assert!(!dir.path().join("data.key").exists());
        assert_eq!(device.tasks()[0].title, SECRET);
    }

    #[test]
    fn an_unencrypted_document_is_encrypted_on_opening() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut old = TaskDoc::new();
        old.add(NewTask {
            title: SECRET,
            ..NewTask::default()
        })
        .unwrap();
        std::fs::write(dir.path().join(DOC_FILE), old.save()).unwrap();

        let device = Device::open(dir.path(), "x").unwrap();

        assert_eq!(device.tasks()[0].title, SECRET);
        assert!(!contains_secret(&doc_bytes(dir.path())));
    }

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
