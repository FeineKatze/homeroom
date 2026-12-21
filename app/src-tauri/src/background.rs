//! Android: syncing in the background. The setting and the service live in
//! Kotlin (`SyncPlugin`, `SyncService`), so that the service can read the setting
//! without the web view. This is the Rust side: the commands, and what the
//! service needs to know of the process.

use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
};

use tauri::{
    AppHandle, Wry,
    plugin::{Builder, TauriPlugin},
};

use crate::host::HOST;

/// Set from the setting once it is known, so that a swipe away only keeps the
/// process alive while there is something to do.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Whether the process is to stay alive without a window.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Called from `SyncService`: 1 while the core runs in this process.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_SyncService_coreRunning(
    _env: *mut c_void,
    _this: *mut c_void,
) -> i64 {
    i64::from(HOST.up())
}

/// Called from `SyncService` in a process that Android started without a window:
/// start the core for the data in `data_dir`. `false` if it cannot be.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_SyncService_startCore<'a>(
    mut env: jni::JNIEnv<'a>,
    _this: jni::objects::JObject<'a>,
    context: jni::objects::JObject<'a>,
    data_dir: jni::objects::JString<'a>,
) -> jni::sys::jboolean {
    u8::from(start_without_window(&mut env, &context, &data_dir).is_some())
}

#[cfg(target_os = "android")]
fn start_without_window(
    env: &mut jni::JNIEnv,
    context: &jni::objects::JObject,
    data_dir: &jni::objects::JString,
) -> Option<()> {
    // Where a window has set up the context, the window starts the core.
    if HOST.up() || std::panic::catch_unwind(ndk_context::android_context).is_ok() {
        return Some(());
    }
    let data_dir = std::path::PathBuf::from(String::from(env.get_string(data_dir).ok()?));
    // Only the app sets up new data, not a service.
    if !data_dir.join("settings.json").exists() {
        return None;
    }
    let vm = env.get_java_vm().ok()?.get_java_vm_pointer();
    let context = env.new_global_ref(context).ok()?;
    // The keystore needs the context while it is opened, and then holds its own.
    // It has to be given back: opening a window sets it again, which panics if
    // it is still set. No window can come in between, as both this and the
    // start of one run on the main thread.
    // SAFETY: the VM lives as long as the process, and the reference until after
    // the release.
    unsafe {
        ndk_context::initialize_android_context(vm.cast(), context.as_obj().as_raw().cast());
    }
    let store = schoolsync_core::secrets::os_store();
    // SAFETY: set just above.
    unsafe { ndk_context::release_android_context() };
    ENABLED.store(true, Ordering::Relaxed);
    tauri::async_runtime::spawn(async move {
        // A failure is in the debug log; the service notices and stops.
        let _ = HOST.core_with(data_dir, move || store).await;
    });
    Some(())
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
