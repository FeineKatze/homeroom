//! WebUntis as a part of the device: the settings, the password in the keystore,
//! the cache next to the data, and one logged in client for the session.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::Result;
use serde::Serialize;

use super::cache::Cache;
use super::credentials;
use super::model::{Identity, UntisConfig, WeekTable};
use super::share::Pending;
use super::transport::{Https, Transport};
use super::{Untis, monday_of};
use crate::Device;
use crate::error::{ErrorCode, code_of, fail};

type Client = Untis<Arc<dyn Transport>>;

const CACHE_FILE: &str = "untis.cache";

/// What a device keeps for WebUntis in memory.
#[derive(Default)]
pub struct DeviceUntis {
    client: Mutex<Option<Arc<Client>>>,
    /// One writer of the cache file at a time.
    cache: Mutex<()>,
    transport: OnceLock<Arc<dyn Transport>>,
    /// A login another device offers.
    pub(super) offer: Mutex<Option<Pending>>,
    offers: AtomicU32,
}

impl DeviceUntis {
    pub(super) fn next_offer(&self) -> u32 {
        self.offers.fetch_add(1, Ordering::Relaxed) + 1
    }
}

/// A week, and whether it is old: WebUntis could not be reached and this is
/// what was fetched before.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UntisWeek {
    pub table: WeekTable,
    pub stale: bool,
}

impl Device {
    fn untis_transport(&self) -> Arc<dyn Transport> {
        self.untis
            .transport
            .get_or_init(|| Arc::new(Https::new()))
            .clone()
    }

    /// Tests talk to a fake instead.
    #[cfg(test)]
    pub(crate) fn use_untis_transport(&self, transport: Arc<dyn Transport>) {
        assert!(self.untis.transport.set(transport).is_ok());
    }

    /// The settings, if WebUntis is set up (the password is not part of them).
    pub fn untis_config(&self) -> Option<UntisConfig> {
        self.settings().untis
    }

    /// Log in to check the settings, and keep them (and the password, in the
    /// keystore) if they work.
    pub fn untis_connect(&self, config: UntisConfig, password: &str) -> Result<Identity> {
        if password.is_empty() {
            return Err(fail(ErrorCode::InvalidInput, "the password is needed"));
        }
        let config = UntisConfig {
            server: config.server.trim().to_string(),
            school: config.school.trim().to_string(),
            user: config.user.trim().to_string(),
        };
        let client = Untis::new(self.untis_transport(), config.clone(), password.to_string())?;
        let identity = client.connect()?;
        if let Err(e) = credentials::store_password(self.secrets.as_deref(), self.id(), password) {
            client.disconnect();
            return Err(e);
        }
        self.update_settings(|s| s.untis = Some(config))?;
        // Another account's weeks must not show up.
        self.untis_clear_cache();
        *self.untis.client.lock().unwrap() = Some(Arc::new(client));
        Ok(identity)
    }

    /// Forget the settings, the password and what was fetched.
    pub fn untis_disconnect(&self) -> Result<()> {
        if let Some(client) = self.untis.client.lock().unwrap().take() {
            client.disconnect();
        }
        // Without a keystore there is no password to forget.
        if let Err(e) = credentials::forget_password(self.secrets.as_deref(), self.id()) {
            tracing::debug!("forgetting the WebUntis password: {e:#}");
        }
        self.update_settings(|s| s.untis = None)?;
        self.untis_clear_cache();
        Ok(())
    }

    fn untis_client(&self) -> Result<Arc<Client>> {
        let mut slot = self.untis.client.lock().unwrap();
        if let Some(client) = &*slot {
            return Ok(client.clone());
        }
        let not_set_up = || fail(ErrorCode::UntisNotSetUp, "WebUntis is not set up");
        let config = self.settings().untis.ok_or_else(not_set_up)?;
        let password = self.untis_password()?;
        let client = Arc::new(Untis::new(self.untis_transport(), config, password)?);
        *slot = Some(client.clone());
        Ok(client)
    }

    pub(super) fn untis_password(&self) -> Result<String> {
        credentials::load_password(self.secrets.as_deref(), self.id())?.ok_or_else(|| {
            fail(
                ErrorCode::UntisNotSetUp,
                "the WebUntis password is gone: set it up again",
            )
        })
    }

    fn untis_cache_path(&self) -> std::path::PathBuf {
        self.store.dir().join(CACHE_FILE)
    }

    fn untis_clear_cache(&self) {
        let _writing = self.untis.cache.lock().unwrap();
        Cache::clear(&self.untis_cache_path());
    }

    /// The cache, or an empty one if it cannot be read: it only costs a fetch.
    fn untis_load_cache(&self) -> Cache {
        let path = self.untis_cache_path();
        Cache::load(&path, &self.vault).unwrap_or_else(|e| {
            tracing::warn!("dropping the WebUntis cache: {e:#}");
            Cache::clear(&path);
            Cache::default()
        })
    }

    /// The week as it was fetched last, with no network. `None` if never.
    pub fn untis_cached_week(&self, day: &str, whole_class: bool) -> Result<Option<WeekTable>> {
        let monday = monday_of(day)?.to_string();
        let _reading = self.untis.cache.lock().unwrap();
        Ok(self.untis_load_cache().get(&monday, whole_class).cloned())
    }

    /// The week from WebUntis (and kept for offline). If WebUntis cannot be
    /// reached, the cached week, marked `stale`, if there is one.
    ///
    /// Blocks while it talks to the network.
    pub fn untis_week(&self, day: &str, whole_class: bool) -> Result<UntisWeek> {
        let client = self.untis_client()?;
        match client.week(day, whole_class) {
            Ok(table) => {
                let _writing = self.untis.cache.lock().unwrap();
                let mut cache = self.untis_load_cache();
                cache.put(table.clone(), whole_class);
                if let Err(e) = cache.save(&self.untis_cache_path(), &self.vault) {
                    tracing::warn!("saving the WebUntis cache: {e:#}");
                }
                Ok(UntisWeek {
                    table,
                    stale: false,
                })
            }
            Err(e) if code_of(&e) == ErrorCode::UntisUnavailable => {
                match self.untis_cached_week(day, whole_class)? {
                    Some(table) => Ok(UntisWeek { table, stale: true }),
                    None => Err(e),
                }
            }
            Err(e) => Err(e),
        }
    }
}
