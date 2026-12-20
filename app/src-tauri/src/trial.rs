//! Trial for Android background sync (docs/plans/background-and-notifications.md):
//! lets `SyncService` see whether the core is still running. To be replaced by the
//! real thing, or removed.

use std::{
    ffi::c_void,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use schoolsync_core::{Node, PeerStatus};
use tauri::async_runtime;

use crate::Running;

static CORE: OnceLock<Arc<Running>> = OnceLock::new();
/// Counted by the core's own runtime, so it stands still when that does.
static SECONDS: AtomicI64 = AtomicI64::new(0);

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn watch(running: Arc<Running>) {
    if CORE.set(running).is_ok() {
        async_runtime::spawn(async {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                SECONDS.fetch_add(1, Ordering::Relaxed);
            }
        });
    }
}

fn peers() -> Vec<PeerStatus> {
    CORE.get()
        .and_then(|r| r.node.as_ref().ok())
        .map(Node::peers)
        .unwrap_or_default()
}

// Called from Kotlin. Only numbers cross over, which needs no JNI library.

/// Seconds the core has run, or -1 if this process never started it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_SyncService_coreSeconds(
    _env: *mut c_void,
    _this: *mut c_void,
) -> i64 {
    match CORE.get() {
        Some(_) => SECONDS.load(Ordering::Relaxed),
        None => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_SyncService_devicesOnline(
    _env: *mut c_void,
    _this: *mut c_void,
) -> i64 {
    peers().iter().filter(|p| p.online).count() as i64
}

/// Unix milliseconds of the newest sync with any device, or 0.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_SyncService_lastSync(
    _env: *mut c_void,
    _this: *mut c_void,
) -> i64 {
    peers()
        .iter()
        .filter_map(|p| p.last_sync)
        .max()
        .unwrap_or(0) as i64
}
