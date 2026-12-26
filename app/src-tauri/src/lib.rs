//! Tauri shell around `schoolsync-core`: commands in, events out. No logic of
//! its own.

use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
};

mod background;
mod host;
mod locale;
mod reminders;
#[cfg(desktop)]
mod tray;

use schoolsync_core::{
    AppError, CalendarPreview, Change, ColorPreset, DiscoveryMode, ErrorCode, ImportGroup,
    ImportOptions, Imported, Item, ItemPage, NewEvent, NewTask, Node, Note, NoteInfo, PageRequest,
    PeerStatus, RevokedDevice, SavedNote, StoredItem, TaskStatus, Trashed, When,
    untis::{Identity, UntisConfig, UntisOffer, UntisWeek, WeekTable},
};
use serde::Serialize;

#[cfg(target_os = "android")]
use crate::host::add_log;
use crate::host::{HOST, LogLine, Running};
use tauri::{AppHandle, Manager, State, async_runtime};

/// Every command, listed once for the app and for the type export.
macro_rules! commands {
    ($($with:tt)+) => {
        $($with)+![
            snapshot,
            list_tasks,
            list_events,
            log_lines,
            list_notes,
            get_note,
            add_note,
            update_note,
            save_note,
            delete_note,
            restore_note,
            purge_note,
            set_repeat,
            set_reminder,
            list_trash,
            restore_item,
            purge_item,
            get_notify_on_start,
            set_notify_on_start,
            preview_calendar,
            import_calendar,
            list_imports,
            delete_import,
            undo_import,
            refresh_import,
            erase_all,
            empty_trash,
            get_trash_days,
            set_trash_days,
            list_presets,
            add_preset,
            update_preset,
            delete_preset,
            add_task,
            add_event,
            delete_event,
            set_task_done,
            set_occurrence_done,
            skip_occurrence,
            restore_occurrence,
            edit_occurrence,
            reset_occurrence,
            cancelled_occurrences,
            get_item,
            update_task,
            update_event,
            delete_task,
            start_pairing,
            cancel_pairing,
            pair,
            cancel_pair,
            set_discovery,
            set_name,
            get_untis,
            connect_untis,
            disconnect_untis,
            untis_cached_week,
            untis_week,
            add_untis_presets,
            send_untis,
            untis_offer,
            answer_untis_offer,
            add_address,
            remove_address,
            remove_peer,
            revoke_peer,
            revoked_devices,
            refresh,
            format_locale,
            set_keep_running,
            notification_icon,
            autostart,
            show_window,
            background::background_sync,
            background::open_app_settings,
            set_reminder_options,
            startup_status,
            retry_startup,
        ]
    };
}

#[cfg(feature = "typegen")]
#[cfg_attr(not(test), allow(dead_code))]
mod bindings;

struct AppState {
    /// `Err` if the data could not be opened: every command that needs it then
    /// fails with the reason, until `retry_startup` succeeds.
    running: RwLock<Result<Arc<Running>, AppError>>,
    /// One retry at a time.
    retrying: async_runtime::Mutex<()>,
    log: host::Log,
}

impl AppState {
    fn running(&self) -> Result<Arc<Running>, AppError> {
        self.running
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn set_running(&self, running: Result<Arc<Running>, AppError>) {
        *self.running.write().unwrap_or_else(|e| e.into_inner()) = running;
    }

    fn status(&self) -> StartupStatus {
        match self.running() {
            Ok(r) => StartupStatus {
                ready: true,
                error: None,
                network_error: r.node.as_ref().err().cloned(),
            },
            Err(e) => StartupStatus {
                ready: false,
                error: Some(e),
                network_error: None,
            },
        }
    }
}

#[cfg_attr(feature = "typegen", derive(specta::Type))]
#[derive(Serialize)]
struct StartupStatus {
    /// The data is open. If not, `error` says why.
    ready: bool,
    error: Option<AppError>,
    /// Set if the data is open but networking is off.
    network_error: Option<AppError>,
}

#[cfg_attr(feature = "typegen", derive(specta::Type))]
#[derive(Serialize)]
struct Snapshot {
    device_id: String,
    name: String,
    port: u16,
    discovery: DiscoveryMode,
    peers: Vec<PeerStatus>,
    pairing_active: bool,
    /// Another device revoked this one: nothing will sync with it again.
    this_device_revoked: bool,
    network_error: Option<AppError>,
    key_warning: Option<&'static str>,
    /// The settings file was damaged: standard settings are in use.
    settings_reset: bool,
}

#[cfg_attr(feature = "typegen", derive(specta::Type))]
#[derive(Serialize)]
struct PairingOffer {
    code: String,
    /// QR code as an SVG document; empty on mobile.
    qr_svg: String,
}

fn text(e: anyhow::Error) -> AppError {
    e.into()
}

#[tauri::command]
fn format_locale() -> Option<String> {
    locale::format_locale()
}

#[tauri::command]
fn snapshot(state: State<'_, AppState>) -> Result<Snapshot, AppError> {
    let running = state.running()?;
    let settings = running.device.settings();
    Ok(Snapshot {
        device_id: running.device.id().to_string(),
        name: settings.name,
        port: settings.port,
        discovery: settings.discovery,
        peers: running.node.as_ref().map(Node::peers).unwrap_or_default(),
        pairing_active: running.device.pairing_window_open(),
        this_device_revoked: running.device.this_device_revoked(),
        key_warning: running.device.data_key_warning(),
        settings_reset: running.device.settings_were_reset(),
        network_error: running.node.as_ref().err().cloned(),
    })
}

/// A page of tasks: those due from `from` to `to`, or without both, the ones
/// current on `today`.
#[tauri::command]
fn list_tasks(
    state: State<'_, AppState>,
    today: String,
    from: Option<String>,
    to: Option<String>,
    status: TaskStatus,
    offset: u32,
    limit: u32,
) -> Result<ItemPage, AppError> {
    let running = state.running()?;
    let range = match (from.as_deref(), to.as_deref()) {
        (Some(from), Some(to)) => Some((from, to)),
        (None, None) => None,
        _ => {
            return Err(AppError::new(
                ErrorCode::InvalidRange,
                "give both from and to, or neither",
            ));
        }
    };
    running
        .device
        .list_tasks(&today, range, status, PageRequest { offset, limit })
        .map_err(text)
}

/// A page of the events between two dates.
#[tauri::command]
fn list_events(
    state: State<'_, AppState>,
    from: String,
    to: String,
    offset: u32,
    limit: u32,
) -> Result<ItemPage, AppError> {
    let running = state.running()?;
    running
        .device
        .list_events(&from, &to, PageRequest { offset, limit })
        .map_err(text)
}

#[tauri::command]
fn log_lines(state: State<'_, AppState>) -> Vec<LogLine> {
    state
        .log
        .lock()
        .map(|l| l.iter().cloned().collect())
        .unwrap_or_default()
}

#[tauri::command]
fn list_notes(state: State<'_, AppState>, deleted: bool) -> Result<Vec<NoteInfo>, AppError> {
    Ok(state.running()?.device.notes(deleted))
}

#[tauri::command]
fn get_note(state: State<'_, AppState>, id: String) -> Result<Note, AppError> {
    state.running()?.device.note(&id).map_err(text)
}

/// Returns the new note's id.
#[tauri::command]
fn add_note(
    state: State<'_, AppState>,
    name: Option<String>,
    color: Option<String>,
    preset: Option<String>,
) -> Result<String, AppError> {
    let running = state.running()?;
    running
        .device
        .add_note(name.as_deref(), color.as_deref(), preset.as_deref())
        .map_err(text)
}

#[tauri::command]
fn update_note(
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    color: Option<String>,
    preset: Option<String>,
) -> Result<(), AppError> {
    let running = state.running()?;
    running
        .device
        .update_note(&id, name.as_deref(), color.as_deref(), preset.as_deref())
        .map_err(text)
}

/// `version` is the one the new text was written against.
#[tauri::command]
fn save_note(
    state: State<'_, AppState>,
    id: String,
    content: String,
    version: String,
) -> Result<SavedNote, AppError> {
    let running = state.running()?;
    running
        .device
        .save_note(&id, &content, &version)
        .map_err(text)
}

#[tauri::command]
fn delete_note(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.delete_note(&id).map_err(text)
}

#[tauri::command]
fn restore_note(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.restore_note(&id).map_err(text)
}

#[tauri::command]
fn purge_note(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.purge_note(&id).map_err(text)
}

/// Returns the id of the record that has `date` afterwards.
#[tauri::command]
fn set_repeat(
    state: State<'_, AppState>,
    id: String,
    date: Option<String>,
    rrule: String,
) -> Result<String, AppError> {
    let running = state.running()?;
    running
        .device
        .set_repeat(&id, date.as_deref(), &rrule)
        .map_err(text)
}

#[tauri::command]
fn set_reminder(state: State<'_, AppState>, id: String, remind: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_reminder(&id, &remind).map_err(text)
}

#[tauri::command]
fn list_trash(state: State<'_, AppState>) -> Result<Vec<Trashed>, AppError> {
    let running = state.running()?;
    // Asked for on every reload, which makes it the moment to clear out. Data
    // from a newer app cannot be changed, and is just listed.
    let _ = running.device.empty_expired();
    Ok(running.device.trashed())
}

#[tauri::command]
fn restore_item(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.restore_item(&id).map_err(text)
}

/// For good; only what is in "Recently deleted".
#[tauri::command]
fn purge_item(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.purge_item(&id).map_err(text)
}

/// In days; 0 for never. Shared by all devices.
#[tauri::command]
fn set_keep_running(app: AppHandle, on: bool, open: String, quit: String) -> bool {
    #[cfg(desktop)]
    return tray::keep_running(&app, on, &open, &quit);
    #[cfg(mobile)]
    {
        let _ = (app, on, open, quit);
        false
    }
}

/// Whether the app starts when the user logs in, after changing that if asked
/// to. It then starts with `--hidden`. Always `false` on Android.
#[tauri::command]
fn autostart(app: AppHandle, set: Option<bool>) -> bool {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let manager = app.autolaunch();
        // What is true afterwards says whether it worked.
        match set {
            Some(true) => drop(manager.enable()),
            Some(false) => drop(manager.disable()),
            None => {}
        }
        manager.is_enabled().unwrap_or(false)
    }
    #[cfg(mobile)]
    {
        let _ = (app, set);
        false
    }
}

/// Tell the core whether this device reminds and how dates are written, which
/// it needs to ring reminders without the UI (Android).
#[tauri::command]
fn set_reminder_options(
    state: State<'_, AppState>,
    on: bool,
    date_format: String,
) -> Result<(), AppError> {
    let running = state.running()?;
    running
        .device
        .update_settings(|s| {
            s.reminders.on = on;
            s.reminders.date_format = date_format;
        })
        .map_err(text)?;
    reminders::WAKE.notify_one();
    Ok(())
}

/// For a start with `--hidden` that is not going to stay in the tray.
#[tauri::command]
fn show_window(app: AppHandle) {
    #[cfg(desktop)]
    tray::show(&app);
    #[cfg(mobile)]
    let _ = app;
}

/// A picture for notifications on Linux, which otherwise look for an installed
/// icon of the program's name. `None` elsewhere.
#[tauri::command]
fn notification_icon(app: AppHandle) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let dir = app.path().app_cache_dir().ok()?;
    let file = dir.join("notification.png");
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::write(&file, include_bytes!("../icons/128x128.png")).ok()?;
    file.into_os_string().into_string().ok()
}

#[tauri::command]
fn get_notify_on_start(state: State<'_, AppState>) -> Result<bool, AppError> {
    Ok(state.running()?.device.notify_on_start())
}

#[tauri::command]
fn set_notify_on_start(state: State<'_, AppState>, on: bool) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_notify_on_start(on).map_err(text)
}

#[tauri::command]
fn get_trash_days(state: State<'_, AppState>) -> Result<u32, AppError> {
    Ok(state.running()?.device.trash_days())
}

#[tauri::command]
fn set_trash_days(state: State<'_, AppState>, days: u32) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_trash_days(days).map_err(text)
}

#[tauri::command]
fn list_presets(state: State<'_, AppState>) -> Result<Vec<ColorPreset>, AppError> {
    Ok(state.running()?.device.presets())
}

/// Returns the new preset's id.
#[tauri::command]
fn add_preset(
    state: State<'_, AppState>,
    name: Option<String>,
    color: String,
) -> Result<String, AppError> {
    let running = state.running()?;
    let preset = running.device.add_preset(name.as_deref(), &color);
    preset.map(|p| p.id).map_err(text)
}

#[tauri::command]
fn update_preset(
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> Result<(), AppError> {
    let running = state.running()?;
    running
        .device
        .update_preset(&id, name.as_deref(), color.as_deref())
        .map_err(text)
}

#[tauri::command]
fn delete_preset(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.delete_preset(&id).map_err(text)
}

/// `due` is wall-clock time in zone `tz`, as the date and time inputs give it.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn add_task(
    state: State<'_, AppState>,
    title: String,
    due: Option<String>,
    rrule: Option<String>,
    tz: String,
    color: Option<String>,
    description: Option<String>,
    preset: Option<String>,
) -> Result<String, AppError> {
    let running = state.running()?;
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::new(ErrorCode::EmptyTitle, "a task needs a title"));
    }
    let due = due
        .filter(|d| !d.is_empty())
        .map(|d| When::parse(&d, Some(&tz)))
        .transpose()
        .map_err(text)?;
    running
        .device
        .add_task(NewTask {
            color: color.as_deref(),
            preset: preset.as_deref(),
            description: description.as_deref(),
            title,
            due,
            rrule: rrule.as_deref().filter(|r| !r.is_empty()),
        })
        .map(|task| task.id)
        .map_err(text)
}

// One argument per field, as the UI passes them.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn add_event(
    state: State<'_, AppState>,
    title: String,
    start: String,
    end: Option<String>,
    rrule: Option<String>,
    tz: String,
    color: Option<String>,
    description: Option<String>,
    preset: Option<String>,
) -> Result<String, AppError> {
    let running = state.running()?;
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::new(
            ErrorCode::EmptyTitle,
            "an event needs a title",
        ));
    }
    let parse = |s: &str| When::parse(s, Some(&tz)).map_err(text);
    let end = end.filter(|e| !e.is_empty());
    running
        .device
        .add_event(NewEvent {
            color: color.as_deref(),
            preset: preset.as_deref(),
            description: description.as_deref(),
            title,
            start: parse(&start)?,
            end: end.as_deref().map(parse).transpose()?,
            rrule: rrule.as_deref().filter(|r| !r.is_empty()),
        })
        .map(|event| event.id)
        .map_err(text)
}

#[tauri::command]
fn delete_event(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.delete_event(&id).map_err(text)
}

#[tauri::command]
fn set_occurrence_done(
    state: State<'_, AppState>,
    id: String,
    date: String,
    done: bool,
) -> Result<(), AppError> {
    let running = state.running()?;
    running
        .device
        .set_occurrence_done(&id, &date, done)
        .map_err(text)
}

/// Leave out one date of a repeating task or event.
#[tauri::command]
fn skip_occurrence(state: State<'_, AppState>, id: String, date: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.cancel_occurrence(&id, &date).map_err(text)
}

/// Bring a skipped date back.
#[tauri::command]
fn restore_occurrence(
    state: State<'_, AppState>,
    id: String,
    date: String,
) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.restore_occurrence(&id, &date).map_err(text)
}

/// Move or rename one date. `null` leaves a field alone.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn edit_occurrence(
    state: State<'_, AppState>,
    id: String,
    date: String,
    title: Option<String>,
    start: Option<String>,
    end: Option<String>,
    tz: Option<String>,
    color: Option<String>,
    preset: Option<String>,
    description: Option<String>,
) -> Result<(), AppError> {
    let running = state.running()?;
    let change = Change {
        color: color.as_deref(),
        preset: preset.as_deref(),
        description: description.as_deref(),
        title: title.as_deref(),
        start: start.as_deref(),
        end: end.as_deref(),
        tz: tz.as_deref(),
    };
    running
        .device
        .edit_occurrence(&id, &date, &change)
        .map_err(text)
}

/// Make one date follow its series again.
#[tauri::command]
fn reset_occurrence(state: State<'_, AppState>, id: String, date: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.reset_occurrence(&id, &date).map_err(text)
}

#[tauri::command]
fn cancelled_occurrences(state: State<'_, AppState>, id: String) -> Result<Vec<Item>, AppError> {
    let running = state.running()?;
    running.device.cancelled_occurrences(&id).map_err(text)
}

/// A task or event as stored, to fill an edit form.
#[tauri::command]
fn get_item(state: State<'_, AppState>, id: String) -> Result<StoredItem, AppError> {
    let running = state.running()?;
    running.device.item(&id).map_err(text)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn update_task(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    due: Option<String>,
    tz: Option<String>,
    color: Option<String>,
    description: Option<String>,
    preset: Option<String>,
) -> Result<(), AppError> {
    let running = state.running()?;
    let change = Change {
        color: color.as_deref(),
        preset: preset.as_deref(),
        description: description.as_deref(),
        title: title.as_deref(),
        start: due.as_deref(),
        end: None,
        tz: tz.as_deref(),
    };
    running.device.update_task(&id, &change).map_err(text)
}

// One argument per field, as the UI passes them.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn update_event(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    start: Option<String>,
    end: Option<String>,
    tz: Option<String>,
    color: Option<String>,
    description: Option<String>,
    preset: Option<String>,
) -> Result<(), AppError> {
    let running = state.running()?;
    let change = Change {
        color: color.as_deref(),
        preset: preset.as_deref(),
        description: description.as_deref(),
        title: title.as_deref(),
        start: start.as_deref(),
        end: end.as_deref(),
        tz: tz.as_deref(),
    };
    running.device.update_event(&id, &change).map_err(text)
}

#[tauri::command]
fn set_task_done(state: State<'_, AppState>, id: String, done: bool) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_task_done(&id, done).map_err(text)
}

#[tauri::command]
fn delete_task(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.delete_task(&id).map_err(text)
}

#[tauri::command]
fn start_pairing(state: State<'_, AppState>) -> Result<PairingOffer, AppError> {
    let running = state.running()?;
    let code = running.node()?.pairing_code().map_err(text)?;
    let qr_svg = if cfg!(mobile) {
        String::new()
    } else {
        qrcode::QrCode::new(code.as_bytes())
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .build()
    };
    Ok(PairingOffer { code, qr_svg })
}

#[tauri::command]
fn cancel_pairing(state: State<'_, AppState>) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.cancel_pairing().map_err(text)
}

#[tauri::command]
async fn pair(state: State<'_, AppState>, code: String) -> Result<String, AppError> {
    let running = state.running()?;
    let peer = running.node()?.pair(&code).await.map_err(text)?;
    Ok(peer.name)
}

/// Give up on a `pair` still under way; it then fails with `pairing_cancelled`.
#[tauri::command]
fn cancel_pair(state: State<'_, AppState>) -> Result<(), AppError> {
    let running = state.running()?;
    running.node()?.cancel_pair();
    Ok(())
}

#[tauri::command]
fn set_discovery(state: State<'_, AppState>, mode: DiscoveryMode) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_discovery_mode(mode).map_err(text)?;
    refresh(state);
    Ok(())
}

/// The WebUntis settings, `null` if it is not set up. The password is not part of them.
#[tauri::command]
fn get_untis(state: State<'_, AppState>) -> Result<Option<UntisConfig>, AppError> {
    Ok(state.running()?.device.untis_config())
}

/// Log in to check the settings; if that works, keep them and the password.
/// Talks to the network, so it can take a while.
#[tauri::command]
async fn connect_untis(
    state: State<'_, AppState>,
    server: String,
    school: String,
    user: String,
    password: String,
) -> Result<Identity, AppError> {
    let device = state.running()?.device.clone();
    let config = UntisConfig {
        server,
        school,
        user,
    };
    blocking(move || device.untis_connect(config, &password)).await
}

/// Forget the WebUntis settings, the password and the saved weeks.
#[tauri::command]
async fn disconnect_untis(state: State<'_, AppState>) -> Result<(), AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.untis_disconnect()).await
}

/// The week with `day` as it was fetched last; no network. `null` if never.
#[tauri::command]
fn untis_cached_week(
    state: State<'_, AppState>,
    day: String,
    whole_class: bool,
) -> Result<Option<WeekTable>, AppError> {
    state
        .running()?
        .device
        .untis_cached_week(&day, whole_class)
        .map_err(text)
}

/// The week with `day` (`YYYY-MM-DD`), Monday to Friday. Falls back to the saved
/// week, marked `stale`, if WebUntis cannot be reached.
#[tauri::command]
async fn untis_week(
    state: State<'_, AppState>,
    day: String,
    whole_class: bool,
) -> Result<UntisWeek, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.untis_week(&day, whole_class)).await
}

/// What a calendar (`.ics`) would add: pasted as text, or an `https://` or
/// `webcal://` link to one. Nothing is saved.
#[tauri::command]
async fn preview_calendar(
    state: State<'_, AppState>,
    source: String,
) -> Result<CalendarPreview, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.preview_calendar(&source)).await
}

/// Add the calendar of a preview, given its `text`.
#[tauri::command]
async fn import_calendar(
    state: State<'_, AppState>,
    text: String,
    options: ImportOptions,
) -> Result<Imported, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.import_calendar(&text, &options)).await
}

/// The calendars something was imported from.
#[tauri::command]
fn list_imports(state: State<'_, AppState>) -> Result<Vec<ImportGroup>, AppError> {
    Ok(state.running()?.device.imports())
}

/// Download a calendar imported from a link again, and add what is new.
#[tauri::command]
async fn refresh_import(state: State<'_, AppState>, id: String) -> Result<Imported, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.refresh_import(&id)).await
}

/// Remove everything imported from one calendar, for good.
#[tauri::command]
async fn delete_import(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.delete_import(&id)).await
}

/// Remove what one import added, given the `ids` it returned.
#[tauri::command]
async fn undo_import(state: State<'_, AppState>, ids: Vec<String>) -> Result<(), AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.undo_import(&ids)).await
}

/// Remove all tasks, events, notes and color presets for good, on this and,
/// once synced, every paired device. Devices, settings and logins stay.
#[tauri::command]
async fn erase_all(state: State<'_, AppState>) -> Result<(), AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.erase_all()).await
}

/// Remove for good everything in "Recently deleted": that of the notes, or that
/// of tasks and events.
#[tauri::command]
async fn empty_trash(state: State<'_, AppState>, notes: bool) -> Result<(), AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.empty_trash(notes)).await
}

/// Add a color preset for each of one's own WebUntis subjects that has none yet.
/// Returns how many were added.
#[tauri::command]
async fn add_untis_presets(state: State<'_, AppState>) -> Result<u32, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.untis_add_subject_presets()).await
}

/// Offer this device's WebUntis login to a connected device. Returns once it was
/// accepted there and that device logged in; can take a couple of minutes.
#[tauri::command]
async fn send_untis(state: State<'_, AppState>, peer_id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.node()?.send_untis(&peer_id).await.map_err(text)
}

/// The login another device offers, waiting for an answer, or `null`.
#[tauri::command]
fn untis_offer(state: State<'_, AppState>) -> Result<Option<UntisOffer>, AppError> {
    let running = state.running()?;
    Ok(running.device.untis_offer())
}

/// Take over an offered login (logs in, so it can take a while), or decline it.
#[tauri::command]
async fn answer_untis_offer(
    state: State<'_, AppState>,
    id: u32,
    accept: bool,
) -> Result<(), AppError> {
    let running = state.running()?;
    let device = running.device.clone();
    blocking(move || device.untis_answer(id, accept)).await
}

/// Run something that waits for the network off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<T, AppError> {
    async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?
        .map_err(text)
}

#[tauri::command]
fn set_name(state: State<'_, AppState>, name: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_name(&name).map_err(text)
}

#[tauri::command]
fn add_address(
    state: State<'_, AppState>,
    peer_id: String,
    address: String,
) -> Result<(), AppError> {
    let running = state.running()?;
    running
        .device
        .add_manual_address(&peer_id, &address)
        .map_err(text)?;
    refresh(state);
    Ok(())
}

#[tauri::command]
fn remove_address(
    state: State<'_, AppState>,
    peer_id: String,
    address: String,
) -> Result<(), AppError> {
    let running = state.running()?;
    running
        .device
        .remove_manual_address(&peer_id, &address)
        .map_err(text)
}

#[tauri::command]
fn remove_peer(state: State<'_, AppState>, peer_id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.remove_peer(&peer_id).map_err(text)
}

#[tauri::command]
fn revoke_peer(state: State<'_, AppState>, peer_id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.revoke_peer(&peer_id).map_err(text)
}

#[tauri::command]
fn revoked_devices(state: State<'_, AppState>) -> Result<Vec<RevokedDevice>, AppError> {
    let running = state.running()?;
    Ok(running.device.revoked_devices())
}

/// Whether the app could open its data, and why not.
#[tauri::command]
fn startup_status(state: State<'_, AppState>) -> StartupStatus {
    state.status()
}

/// Try again what failed at startup: opening the data, or networking.
#[tauri::command]
async fn retry_startup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartupStatus, AppError> {
    let _one = state.retrying.lock().await;
    if state.running().is_ok_and(|r| r.node.is_ok()) {
        return Ok(state.status());
    }
    state.set_running(start_core(&app).await);
    Ok(state.status())
}

/// The core of this process, started if it does not run yet.
async fn start_core(app: &AppHandle) -> Result<Arc<Running>, AppError> {
    // The environment variable allows a second instance on one machine.
    let data_dir = match std::env::var_os("SCHOOLAPP_DATA_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => app
            .path()
            .app_data_dir()
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?,
    };
    HOST.core(data_dir).await
}

/// Retry unreachable peers now.
#[tauri::command]
fn refresh(state: State<'_, AppState>) {
    if let Ok(running) = state.running()
        && let Ok(node) = &running.node
    {
        // `refresh` only touches in-memory timers.
        node.refresh();
    }
}

/// Never fails: the UI has to load to say what is wrong.
fn setup(app: &mut tauri::App) {
    HOST.show_in(app.handle().clone());
    let running = async_runtime::block_on(start_core(app.handle()));
    app.manage(AppState {
        running: RwLock::new(running),
        retrying: Default::default(),
        log: HOST.log.clone(),
    });
}

/// Swiping the app away destroys its window, and Tauri would then end the
/// process. With background sync on it stays instead, so that the service can
/// go on, and gets a new window when the app is opened again.
#[cfg(target_os = "android")]
fn stay_without_window(app: &AppHandle, event: tauri::RunEvent) {
    match event {
        tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } if background::enabled() => api.prevent_exit(),
        tauri::RunEvent::ActivityRequested { activity_id, .. } => {
            let made = app.config().app.windows.first().map(|config| {
                tauri::WebviewWindowBuilder::from_config(app, config)
                    .and_then(|w| w.activity_id(activity_id).build())
            });
            if let Some(Err(e)) = made {
                let log = &app.state::<AppState>().log;
                add_log(log, format!("cannot open the window again: {e}"), true);
            }
        }
        _ => {}
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,schoolsync_core=info".into()),
        )
        .try_init();

    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = {
        // Starting it again shows the running one. Not with a data folder of its
        // own, which is how a second copy is run on purpose.
        let builder = if std::env::var_os("SCHOOLAPP_DATA_DIR").is_none() {
            builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
                tray::show(app)
            }))
        } else {
            builder
        };
        builder
            .on_window_event(tray::on_window_event)
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                Some(vec!["--hidden"]),
            ))
    };
    #[cfg_attr(mobile, allow(unused_mut))]
    let mut context = tauri::generate_context!();
    // Started at login: no window until the UI knows whether it stays in the tray.
    #[cfg(desktop)]
    if std::env::args().any(|a| a == "--hidden") {
        for window in &mut context.config_mut().app.windows {
            window.visible = false;
        }
    }
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(background::init())
        .setup(|app| {
            setup(app);
            Ok(())
        })
        .invoke_handler(commands!(tauri::generate_handler))
        .build(context)
        .expect("error while running the app")
        .run(|_app, _event| {
            #[cfg(target_os = "android")]
            stay_without_window(_app, _event);
        });
}
