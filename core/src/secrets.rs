//! Where the identity's private key and the data key live.
//!
//! Linux uses the Secret Service (GNOME Keyring, KWallet, KeePassXC), Windows
//! the Credential Manager, Android a Keystore-encrypted preference file.

use std::sync::Arc;

use anyhow::{Result, anyhow};

/// Secrets are stored under this service name, one account per device ID.
const SERVICE: &str = "io.github.feinekatze.homeroom";

pub trait SecretStore: Send + Sync {
    fn name(&self) -> &str;
    /// `Ok(None)` means the store works but has no such secret.
    fn get(&self, account: &str) -> Result<Option<Vec<u8>>>;
    fn set(&self, account: &str, secret: &[u8]) -> Result<()>;
}

/// The platform's keystore. If there is none, every operation fails with the
/// reason, and new identities fall back to a file.
///
/// Setting `HOMEROOM_KEYSTORE=file` skips the keystore.
pub fn os_store() -> Option<Arc<dyn SecretStore>> {
    if std::env::var_os("HOMEROOM_KEYSTORE").is_some_and(|v| v == "file") {
        return None;
    }
    Some(match platform() {
        Ok(store) => Arc::new(Keyring(store)),
        Err(e) => Arc::new(Unavailable(format!("{e:#}"))),
    })
}

struct Keyring(Arc<keyring_core::CredentialStore>);

impl Keyring {
    fn entry(&self, account: &str) -> Result<keyring_core::Entry> {
        Ok(self.0.build(SERVICE, account, None)?)
    }
}

impl SecretStore for Keyring {
    fn name(&self) -> &str {
        "OS keystore"
    }

    fn get(&self, account: &str) -> Result<Option<Vec<u8>>> {
        match self.entry(account)?.get_secret() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, account: &str, secret: &[u8]) -> Result<()> {
        Ok(self.entry(account)?.set_secret(secret)?)
    }
}

struct Unavailable(String);

impl SecretStore for Unavailable {
    fn name(&self) -> &str {
        "OS keystore"
    }

    fn get(&self, _: &str) -> Result<Option<Vec<u8>>> {
        Err(anyhow!("no keystore: {}", self.0))
    }

    fn set(&self, _: &str, _: &[u8]) -> Result<()> {
        Err(anyhow!("no keystore: {}", self.0))
    }
}

#[cfg(target_os = "linux")]
fn platform() -> Result<Arc<keyring_core::CredentialStore>> {
    Ok(dbus_secret_service_keyring_store::Store::new()?)
}

#[cfg(windows)]
fn platform() -> Result<Arc<keyring_core::CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(target_os = "android")]
fn platform() -> Result<Arc<keyring_core::CredentialStore>> {
    // Uses the context that Tauri registers. It panics if nothing did, as
    // would be the case in another kind of host app.
    let store = std::panic::catch_unwind(android_native_keyring_store::Store::new)
        .map_err(|_| anyhow!("the Android context is not initialised"))??;
    Ok(store)
}

#[cfg(not(any(target_os = "linux", windows, target_os = "android")))]
fn platform() -> Result<Arc<keyring_core::CredentialStore>> {
    Err(anyhow!("not supported on this platform yet"))
}

/// In-memory stand-in, so tests never touch the real keystore.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct MemoryStore {
    pub secrets: std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>,
    pub broken: std::sync::atomic::AtomicBool,
    /// Only accounts ending in this are locked.
    pub locked: std::sync::Mutex<Option<String>>,
}

#[cfg(test)]
impl MemoryStore {
    fn check(&self, account: &str) -> Result<()> {
        let locked = self.locked.lock().unwrap();
        if self.broken.load(std::sync::atomic::Ordering::Relaxed)
            || locked
                .as_ref()
                .is_some_and(|s| account.ends_with(s.as_str()))
        {
            return Err(anyhow!("locked"));
        }
        Ok(())
    }
}

#[cfg(test)]
impl SecretStore for MemoryStore {
    fn name(&self) -> &str {
        "test keystore"
    }

    fn get(&self, account: &str) -> Result<Option<Vec<u8>>> {
        self.check(account)?;
        Ok(self.secrets.lock().unwrap().get(account).cloned())
    }

    fn set(&self, account: &str, secret: &[u8]) -> Result<()> {
        self.check(account)?;
        self.secrets
            .lock()
            .unwrap()
            .insert(account.into(), secret.to_vec());
        Ok(())
    }
}
