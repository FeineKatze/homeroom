//! Files in the data directory.
//!
//! Several processes may share one data directory (a running `homeroom-cli run`
//! plus a `homeroom-cli add-task`), so every read-modify-write happens under an
//! exclusive file lock and files are replaced atomically.

use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    DEFAULT_PORT,
    addr::{ConnPath, is_tailnet},
    discovery::DiscoveryMode,
};

pub(crate) const DOC_FILE: &str = "tasks.automerge";
const SETTINGS_FILE: &str = "settings.json";
const PEERS_FILE: &str = "peers.json";
const PAIRING_FILE: &str = "pairing.json";
const REVOKED_FILE: &str = "revoked.json";
const TO_TELL_FILE: &str = "to-tell.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Display name shown to paired peers.
    pub name: String,
    /// UDP port to listen on.
    pub port: u16,
    pub discovery: DiscoveryMode,
    /// WebUntis, if set up. The password is in the keystore.
    pub untis: Option<crate::untis::UntisConfig>,
    /// The WebUntis extra. Not chosen yet: on where there is a login already.
    pub untis_on: Option<bool>,
    /// Reminders that ring without the UI (Android).
    pub reminders: crate::reminders::ReminderSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "unnamed device".into(),
            port: DEFAULT_PORT,
            discovery: DiscoveryMode::Auto,
            untis: None,
            untis_on: None,
            reminders: Default::default(),
        }
    }
}

/// An address a peer reported for itself.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAddr {
    pub addr: SocketAddr,
    pub tailnet: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrustedPeer {
    pub id: String,
    pub name: String,
    /// Hex SHA-256 of the peer's certificate.
    pub fingerprint: String,
    /// The port the peer listens on.
    pub port: u16,
    /// Addresses from the most recent exchange.
    #[serde(default)]
    pub addresses: Vec<StoredAddr>,
    /// Added by the user, as `host` or `host:port`.
    #[serde(default)]
    pub manual_addresses: Vec<String>,
    /// Unix milliseconds.
    #[serde(default)]
    pub last_sync: Option<u64>,
    #[serde(default)]
    pub last_path: Option<ConnPath>,
    #[serde(default)]
    pub last_addr: Option<String>,
}

/// A revoked device, with what it takes to reach it once more.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToTell {
    pub peer: TrustedPeer,
    /// Unix milliseconds.
    pub since: u64,
}

impl TrustedPeer {
    /// When pairing again, keep what the old entry knew that the new one
    /// cannot: typed addresses, and tailnet addresses if Tailscale happens to
    /// be off right now.
    pub(crate) fn keep_knowledge_of(&mut self, old: &TrustedPeer) {
        self.manual_addresses = old.manual_addresses.clone();
        let ips: Vec<IpAddr> = self.addresses.iter().map(|a| a.addr.ip()).collect();
        self.addresses = old.addresses.clone();
        self.update_addresses(&ips, self.port);
    }

    /// Replace the stored addresses with a fresh list from the peer.
    ///
    /// Old tailnet addresses are kept if the new list has none: the peer may
    /// just have Tailscale switched off right now, and those are exactly the
    /// addresses we need later when LAN discovery fails.
    pub fn update_addresses(&mut self, ips: &[IpAddr], port: u16) {
        let mut fresh: Vec<StoredAddr> = ips
            .iter()
            .map(|ip| StoredAddr {
                addr: SocketAddr::new(*ip, port),
                tailnet: is_tailnet(*ip),
            })
            .collect();
        if !fresh.iter().any(|a| a.tailnet) {
            fresh.extend(
                self.addresses
                    .iter()
                    .filter(|a| a.tailnet)
                    .map(|a| StoredAddr {
                        addr: SocketAddr::new(a.addr.ip(), port),
                        tailnet: true,
                    }),
            );
        }
        self.addresses = fresh;
        self.port = port;
    }
}

/// A pairing code that has been shown but not used yet.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct PendingPairing {
    pub secret: [u8; 16],
    pub expires_at: u64,
    pub failures: u32,
}

pub(crate) struct Store {
    dir: PathBuf,
}

/// Holds the data directory lock until dropped.
pub(crate) struct Lock(#[allow(dead_code)] File);

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        Ok(Self { dir: dir.into() })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub fn lock(&self) -> Result<Lock> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.path("lock"))?;
        match file.lock() {
            Ok(()) => {}
            // Some platforms have no file locks in std. They are mobile
            // platforms where only one process uses the directory.
            Err(e) if e.kind() == ErrorKind::Unsupported => {}
            Err(e) => return Err(e).context("locking data directory"),
        }
        Ok(Lock(file))
    }

    fn read_json<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        match fs::read(self.path(name)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes).with_context(|| {
                crate::error::coded(
                    crate::error::ErrorCode::DataDamaged,
                    format!("parsing {name}"),
                )
            })?)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {name}")),
        }
    }

    fn write_json<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        write_private(&self.path(name), &serde_json::to_vec_pretty(value)?)
    }

    pub fn settings(&self) -> Result<Option<Settings>> {
        self.read_json(SETTINGS_FILE)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.write_json(SETTINGS_FILE, settings)
    }

    /// Move damaged settings out of the way, so that they can still be looked at.
    pub fn set_settings_aside(&self) -> Result<()> {
        let from = self.path(SETTINGS_FILE);
        let to = self.path("settings.json.damaged");
        fs::rename(&from, &to).with_context(|| format!("moving {} aside", from.display()))
    }

    pub fn peers(&self) -> Result<Vec<TrustedPeer>> {
        Ok(self.read_json(PEERS_FILE)?.unwrap_or_default())
    }

    pub fn update_peers<R>(&self, f: impl FnOnce(&mut Vec<TrustedPeer>) -> R) -> Result<R> {
        let _lock = self.lock()?;
        let mut peers = self.peers()?;
        let result = f(&mut peers);
        self.write_json(PEERS_FILE, &peers)?;
        Ok(result)
    }

    /// Fingerprints revoked so far. Kept apart from the document, so that
    /// removing an entry there cannot undo a revocation.
    pub fn revoked(&self) -> Result<BTreeSet<String>> {
        Ok(self.read_json(REVOKED_FILE)?.unwrap_or_default())
    }

    pub fn add_revoked(&self, fingerprints: &[String]) -> Result<()> {
        let _lock = self.lock()?;
        let mut all = self.revoked()?;
        all.extend(fingerprints.iter().cloned());
        self.write_json(REVOKED_FILE, &all)
    }

    /// Devices revoked but not yet told so. Local, never synced.
    pub fn to_tell(&self) -> Result<Vec<ToTell>> {
        Ok(self.read_json(TO_TELL_FILE)?.unwrap_or_default())
    }

    pub fn update_to_tell(&self, f: impl FnOnce(&mut Vec<ToTell>)) -> Result<()> {
        let _lock = self.lock()?;
        let mut all = self.to_tell()?;
        f(&mut all);
        self.write_json(TO_TELL_FILE, &all)
    }

    pub fn pending_pairing(&self) -> Result<Option<PendingPairing>> {
        Ok(self
            .read_json::<PendingPairing>(PAIRING_FILE)?
            .filter(|p| p.expires_at > crate::now_ms()))
    }

    /// The caller must hold the lock.
    pub fn set_pending_pairing(&self, pending: Option<&PendingPairing>) -> Result<()> {
        match pending {
            Some(p) => self.write_json(PAIRING_FILE, p),
            None => match fs::remove_file(self.path(PAIRING_FILE)) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            },
        }
    }
}

/// Atomically replace `path`, readable by the owner only.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp{}", std::process::id()));
    let tmp = PathBuf::from(tmp);

    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let write = || -> std::io::Result<()> {
        let mut file = options.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    };
    write().with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(ips: &[&str]) -> TrustedPeer {
        let mut p = TrustedPeer {
            id: "p".into(),
            name: "phone".into(),
            fingerprint: String::new(),
            port: 47600,
            addresses: Vec::new(),
            manual_addresses: Vec::new(),
            last_sync: None,
            last_path: None,
            last_addr: None,
        };
        let ips: Vec<IpAddr> = ips.iter().map(|i| i.parse().unwrap()).collect();
        p.update_addresses(&ips, 47600);
        p
    }

    fn addrs(p: &TrustedPeer) -> Vec<String> {
        p.addresses
            .iter()
            .map(|a| a.addr.ip().to_string())
            .collect()
    }

    #[test]
    fn pairing_again_keeps_tailnet_and_manual_addresses() {
        let mut old = peer(&["192.168.1.2", "100.64.0.7"]);
        old.manual_addresses.push("10.0.0.9".into());

        let mut again = peer(&["10.42.0.5"]);
        again.keep_knowledge_of(&old);

        assert_eq!(addrs(&again), ["10.42.0.5", "100.64.0.7"]);
        assert_eq!(again.manual_addresses, ["10.0.0.9"]);
    }

    #[test]
    fn newer_tailnet_addresses_replace_old_ones() {
        let old = peer(&["100.64.0.7"]);
        let mut again = peer(&["100.64.0.8"]);
        again.keep_knowledge_of(&old);
        assert_eq!(addrs(&again), ["100.64.0.8"]);
    }
}
