//! The core of this process: the opened data and its networking, started once
//! and shared. It needs no window, so that on Android the sync service can start
//! it too; a window attaches to it when there is one.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use schoolsync_core::{
    AppError, Device, ErrorCode, Event, Node, NodeOptions, secrets, secrets::SecretStore,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, async_runtime};

const LOG_LINES: usize = 300;

/// Event channels to the web view. Exported to the UI's types.
pub(crate) const CORE_EVENT: &str = "core-event";
pub(crate) const LOG_EVENT: &str = "log";

#[cfg_attr(feature = "typegen", derive(specta::Type))]
#[derive(Clone, Serialize)]
pub(crate) struct LogLine {
    /// Unix milliseconds.
    time: u64,
    message: String,
    error: bool,
}

pub(crate) type Log = Arc<Mutex<VecDeque<LogLine>>>;

/// The opened data and, unless it could not start, networking.
pub(crate) struct Running {
    pub(crate) device: Arc<Device>,
    /// `Err` if networking could not start, e.g. the port is taken. Tasks
    /// still work then.
    pub(crate) node: Result<Node, AppError>,
}

impl Running {
    pub(crate) fn node(&self) -> Result<&Node, AppError> {
        self.node.as_ref().map_err(Clone::clone)
    }
}

/// The one of this process.
pub(crate) static HOST: LazyLock<Host> = LazyLock::new(|| Host::new(secrets::os_store));

pub(crate) struct Host {
    pub(crate) log: Log,
    /// The window's side, to tell it what happens. None while there was none.
    window: Arc<OnceLock<AppHandle>>,
    core: async_runtime::Mutex<Option<Arc<Running>>>,
    /// Whether the data is open, for a caller that cannot wait.
    up: AtomicBool,
    secrets: fn() -> Option<Arc<dyn SecretStore>>,
}

impl Host {
    fn new(secrets: fn() -> Option<Arc<dyn SecretStore>>) -> Self {
        Self {
            log: Default::default(),
            window: Default::default(),
            core: Default::default(),
            up: AtomicBool::new(false),
            secrets,
        }
    }

    /// Send events to this app's window from now on.
    pub(crate) fn show_in(&self, app: AppHandle) {
        let _ = self.window.set(app);
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn up(&self) -> bool {
        self.up.load(Ordering::Relaxed)
    }

    /// The running core, after starting what does not run yet: the data in
    /// `data_dir`, or only the networking if that failed the last time.
    pub(crate) async fn core(&self, data_dir: PathBuf) -> Result<Arc<Running>, AppError> {
        self.core_with(data_dir, self.secrets).await
    }

    /// [`Host::core`] with the keystore from `secrets`, which is only asked for
    /// if the data is not open yet.
    pub(crate) async fn core_with(
        &self,
        data_dir: PathBuf,
        secrets: impl FnOnce() -> Option<Arc<dyn SecretStore>> + Send + 'static,
    ) -> Result<Arc<Running>, AppError> {
        let mut core = self.core.lock().await;
        let device = match &*core {
            Some(running) if running.node.is_ok() => return Ok(running.clone()),
            Some(running) => running.device.clone(),
            None => self.open(data_dir, secrets).await?,
        };
        let node = Node::start(device.clone(), NodeOptions::default())
            .await
            .map_err(|e| AppError::new(ErrorCode::NetworkUnavailable, format!("{e:#}")));
        if let Err(e) = &node {
            add_log(&self.log, format!("networking disabled: {e}"), true);
        }
        let running = Arc::new(Running { device, node });
        *core = Some(running.clone());
        self.up.store(true, Ordering::Relaxed);
        Ok(running)
    }

    /// Open the data directory and start what follows its events.
    async fn open(
        &self,
        data_dir: PathBuf,
        secrets: impl FnOnce() -> Option<Arc<dyn SecretStore>> + Send + 'static,
    ) -> Result<Arc<Device>, AppError> {
        // Unlocking a keystore can wait for the user.
        let opened = async_runtime::spawn_blocking(move || -> anyhow::Result<Arc<Device>> {
            let device = Arc::new(Device::open_with(&data_dir, &default_name(), secrets())?);
            // The environment variable allows a second instance on one machine.
            if let Some(port) = std::env::var("SCHOOLAPP_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
            {
                device.update_settings(|s| s.port = port)?;
            }
            Ok(device)
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
        match opened {
            Ok(device) => {
                forward_events(self.window.clone(), &device, self.log.clone());
                #[cfg(target_os = "android")]
                crate::reminders::start(device.clone(), self.log.clone());
                let keys = format!(
                    "private key: {}; data key: {}",
                    device.key_location(),
                    device.data_key_location()
                );
                add_log(&self.log, keys, false);
                Ok(device)
            }
            Err(e) => {
                add_log(&self.log, format!("cannot open the data: {e:#}"), true);
                Err(e.into())
            }
        }
    }
}

/// Keep a log and forward every core event to the window, if there is one.
fn forward_events(window: Arc<OnceLock<AppHandle>>, device: &Device, log: Log) {
    let mut events = device.subscribe();
    async_runtime::spawn(async move {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            let event = match events.recv().await {
                Ok(e) => e,
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            };
            let silent = matches!(event, Event::TasksChanged | Event::PeersChanged);
            if !silent {
                let line = LogLine {
                    time: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0),
                    message: event.to_string(),
                    error: matches!(event, Event::Error { .. }),
                };
                if let Ok(mut log) = log.lock() {
                    if log.len() == LOG_LINES {
                        log.pop_front();
                    }
                    log.push_back(line.clone());
                }
                if let Some(app) = window.get() {
                    let _ = app.emit(LOG_EVENT, line);
                }
            }
            if let Some(app) = window.get() {
                let _ = app.emit(CORE_EVENT, event);
            }
        }
    });
}

fn default_name() -> String {
    if cfg!(target_os = "android") {
        return "Android device".into();
    }
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Desktop".into())
}

pub(crate) fn add_log(log: &Mutex<VecDeque<LogLine>>, message: String, error: bool) {
    if let Ok(mut log) = log.lock() {
        // Time 0: written during startup.
        log.push_back(LogLine {
            time: 0,
            message,
            error,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_is_started_once_and_shared() {
        // Not the real keystore of whoever runs the test.
        let host = Host::new(|| None);
        let dir = std::env::temp_dir().join(format!("homeroom-host-{}", std::process::id()));
        async_runtime::block_on(async {
            assert!(!host.up());
            let (first, second) = tokio::join!(host.core(dir.clone()), host.core(dir.clone()));
            let (first, second) = (first.ok().unwrap(), second.ok().unwrap());
            assert!(Arc::ptr_eq(&first.device, &second.device));
            assert!(host.up());
        });
        let _ = std::fs::remove_dir_all(dir);
    }
}
