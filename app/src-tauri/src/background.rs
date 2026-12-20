//! Android: syncing in the background. The setting and the service live in
//! Kotlin (`SyncPlugin`, `SyncService`), so that the service can read the setting
//! without the web view. This is the Rust side: the commands, and what the
//! service needs to know of the process.

use std::{
    ffi::c_void,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use tauri::{
    AppHandle, Wry,
    plugin::{Builder, TauriPlugin},
};

use crate::Running;

/// Set from the setting once it is known, so that a swipe away only keeps the
/// process alive while there is something to do.
static ENABLED: AtomicBool = AtomicBool::new(false);
static CORE: OnceLock<Arc<Running>> = OnceLock::new();

/// Whether the process is to stay alive without a window.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Remember that the core runs in this process, which the service asks.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn watch(running: Arc<Running>) {
    let _ = CORE.set(running);
}

/// Called from `SyncService`: 1 while the core runs in this process.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_SyncService_coreRunning(
    _env: *mut c_void,
    _this: *mut c_void,
) -> i64 {
    i64::from(CORE.get().is_some())
}

#[cfg(target_os = "android")]
struct SyncHandle(tauri::plugin::PluginHandle<Wry>);

/// Registers the Kotlin side. There are no commands of its own: the UI uses the
/// ones of the app below.
pub fn init() -> TauriPlugin<Wry> {
    Builder::new("sync")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle =
                    _api.register_android_plugin("io.github.feinekatze.schoolapp", "SyncPlugin")?;
                _app.manage(SyncHandle(handle));
            }
            Ok(())
        })
        .build()
}

/// Whether the app syncs in the background, after changing that if `set` is not
/// `None`. The strings are for the permanent notification. Always `false` on a
/// computer.
#[tauri::command]
pub async fn background_sync(
    app: AppHandle,
    set: Option<bool>,
    title: String,
    text: String,
    stop: String,
) -> bool {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;

        #[derive(serde::Serialize)]
        struct Args {
            set: Option<bool>,
            title: String,
            text: String,
            stop: String,
        }
        #[derive(serde::Deserialize)]
        struct Reply {
            enabled: bool,
        }
        let reply = app.state::<SyncHandle>().0.run_mobile_plugin::<Reply>(
            "backgroundSync",
            Args {
                set,
                title,
                text,
                stop,
            },
        );
        let on = reply.map(|r| r.enabled).unwrap_or(false);
        ENABLED.store(on, Ordering::Relaxed);
        on
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, set, title, text, stop);
        false
    }
}

/// Ask the Kotlin side to do something. Fails away from Android.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn plugin_call(
    app: &AppHandle,
    command: &str,
    args: impl serde::Serialize,
) -> anyhow::Result<()> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        app.state::<SyncHandle>()
            .0
            .run_mobile_plugin::<()>(command, args)
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, command, args);
        Err(anyhow::anyhow!("only Android has alarms"))
    }
}

/// Opens this app's page in the phone's settings, where the battery use is set.
#[tauri::command]
pub async fn open_app_settings(app: AppHandle) {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let _ = app
            .state::<SyncHandle>()
            .0
            .run_mobile_plugin::<()>("openAppSettings", ());
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
}
