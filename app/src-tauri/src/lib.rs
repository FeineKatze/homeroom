//! Tauri shell around `schoolsync-core`: commands in, events out. No logic of
//! its own.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
};

mod locale;

use schoolsync_core::{
    AppError, Change, Device, DiscoveryMode, ErrorCode, Event, Item, NewEvent, NewTask, Node,
    NodeOptions, PeerStatus, RevokedDevice, StoredItem, When, secrets,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, async_runtime};

/// Every command, listed once for the app and for the type export.
macro_rules! commands {
    ($($with:tt)+) => {
        $($with)+![
            snapshot,
            log_lines,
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
            set_discovery,
            set_name,
            add_address,
            remove_address,
            remove_peer,
            revoke_peer,
            revoked_devices,
            refresh,
            format_locale,
        ]
    };
}

#[cfg(feature = "typegen")]
#[cfg_attr(not(test), allow(dead_code))]
mod bindings;

const LOG_LINES: usize = 300;

/// Event channels to the web view. Exported to the UI's types.
const CORE_EVENT: &str = "core-event";
const LOG_EVENT: &str = "log";

#[cfg_attr(feature = "typegen", derive(specta::Type))]
#[derive(Clone, Serialize)]
struct LogLine {
    /// Unix milliseconds.
    time: u64,
    message: String,
    error: bool,
}

struct AppState {
    device: Arc<Device>,
    /// `Err` if networking could not start, e.g. the port is taken. Tasks
    /// still work then.
    node: Result<Node, AppError>,
    log: Arc<Mutex<VecDeque<LogLine>>>,
}

impl AppState {
    fn node(&self) -> Result<&Node, AppError> {
        self.node.as_ref().map_err(Clone::clone)
    }
}

#[cfg_attr(feature = "typegen", derive(specta::Type))]
#[derive(Serialize)]
struct Snapshot {
    device_id: String,
    name: String,
    port: u16,
    discovery: DiscoveryMode,
    tasks: Vec<Item>,
    events: Vec<Item>,
    peers: Vec<PeerStatus>,
    pairing_active: bool,
    /// Another device revoked this one: nothing will sync with it again.
    this_device_revoked: bool,
    network_error: Option<AppError>,
    key_warning: Option<&'static str>,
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
fn snapshot(state: State<'_, AppState>, today: String) -> Result<Snapshot, AppError> {
    let settings = state.device.settings();
    let agenda = state.device.agenda(&today).map_err(text)?;
    Ok(Snapshot {
        device_id: state.device.id().to_string(),
        name: settings.name,
        port: settings.port,
        discovery: settings.discovery,
        tasks: agenda.tasks,
        events: agenda.events,
        peers: state.node.as_ref().map(Node::peers).unwrap_or_default(),
        pairing_active: state.device.pairing_window_open(),
        this_device_revoked: state.device.this_device_revoked(),
        key_warning: state.device.data_key_warning(),
        network_error: state.node.as_ref().err().cloned(),
    })
}

#[tauri::command]
fn log_lines(state: State<'_, AppState>) -> Vec<LogLine> {
    state
        .log
        .lock()
        .map(|l| l.iter().cloned().collect())
        .unwrap_or_default()
}

/// `due` is wall-clock time in zone `tz`, as the date and time inputs give it.
#[tauri::command]
fn add_task(
    state: State<'_, AppState>,
    title: String,
    due: Option<String>,
    rrule: Option<String>,
    tz: String,
) -> Result<(), AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::new(ErrorCode::EmptyTitle, "a task needs a title"));
    }
    let due = due
        .filter(|d| !d.is_empty())
        .map(|d| When::parse(&d, Some(&tz)))
        .transpose()
        .map_err(text)?;
    state
        .device
        .add_task(NewTask {
            title,
            due,
            rrule: rrule.as_deref().filter(|r| !r.is_empty()),
        })
        .map(drop)
        .map_err(text)
}

#[tauri::command]
fn add_event(
    state: State<'_, AppState>,
    title: String,
    start: String,
    end: Option<String>,
    rrule: Option<String>,
    tz: String,
) -> Result<(), AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::new(
            ErrorCode::EmptyTitle,
            "an event needs a title",
        ));
    }
    let parse = |s: &str| When::parse(s, Some(&tz)).map_err(text);
    let end = end.filter(|e| !e.is_empty());
    state
        .device
        .add_event(NewEvent {
            title,
            start: parse(&start)?,
            end: end.as_deref().map(parse).transpose()?,
            rrule: rrule.as_deref().filter(|r| !r.is_empty()),
        })
        .map(drop)
        .map_err(text)
}

#[tauri::command]
fn delete_event(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.device.delete_event(&id).map_err(text)
}

#[tauri::command]
fn set_occurrence_done(
    state: State<'_, AppState>,
    id: String,
    date: String,
    done: bool,
) -> Result<(), AppError> {
    state
        .device
        .set_occurrence_done(&id, &date, done)
        .map_err(text)
}

/// Leave out one date of a repeating task or event.
#[tauri::command]
fn skip_occurrence(state: State<'_, AppState>, id: String, date: String) -> Result<(), AppError> {
    state.device.cancel_occurrence(&id, &date).map_err(text)
}

/// Bring a skipped date back.
#[tauri::command]
fn restore_occurrence(
    state: State<'_, AppState>,
    id: String,
    date: String,
) -> Result<(), AppError> {
    state.device.restore_occurrence(&id, &date).map_err(text)
}

/// Move or rename one date. `null` leaves a field alone.
#[tauri::command]
fn edit_occurrence(
    state: State<'_, AppState>,
    id: String,
    date: String,
    title: Option<String>,
    start: Option<String>,
    end: Option<String>,
    tz: Option<String>,
) -> Result<(), AppError> {
    let change = Change {
        title: title.as_deref(),
        start: start.as_deref(),
        end: end.as_deref(),
        tz: tz.as_deref(),
    };
    state
        .device
        .edit_occurrence(&id, &date, &change)
        .map_err(text)
}

/// Make one date follow its series again.
#[tauri::command]
fn reset_occurrence(state: State<'_, AppState>, id: String, date: String) -> Result<(), AppError> {
    state.device.reset_occurrence(&id, &date).map_err(text)
}

#[tauri::command]
fn cancelled_occurrences(state: State<'_, AppState>, id: String) -> Result<Vec<Item>, AppError> {
    state.device.cancelled_occurrences(&id).map_err(text)
}

/// A task or event as stored, to fill an edit form.
#[tauri::command]
fn get_item(state: State<'_, AppState>, id: String) -> Result<StoredItem, AppError> {
    state.device.item(&id).map_err(text)
}

#[tauri::command]
fn update_task(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    due: Option<String>,
    tz: Option<String>,
) -> Result<(), AppError> {
    let change = Change {
        title: title.as_deref(),
        start: due.as_deref(),
        end: None,
        tz: tz.as_deref(),
    };
    state.device.update_task(&id, &change).map_err(text)
}

#[tauri::command]
fn update_event(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    start: Option<String>,
    end: Option<String>,
    tz: Option<String>,
) -> Result<(), AppError> {
    let change = Change {
        title: title.as_deref(),
        start: start.as_deref(),
        end: end.as_deref(),
        tz: tz.as_deref(),
    };
    state.device.update_event(&id, &change).map_err(text)
}

#[tauri::command]
fn set_task_done(state: State<'_, AppState>, id: String, done: bool) -> Result<(), AppError> {
    state.device.set_task_done(&id, done).map_err(text)
}

#[tauri::command]
fn delete_task(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.device.delete_task(&id).map_err(text)
}

#[tauri::command]
fn start_pairing(state: State<'_, AppState>) -> Result<PairingOffer, AppError> {
    let code = state.node()?.pairing_code().map_err(text)?;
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
    state.device.cancel_pairing().map_err(text)
}

#[tauri::command]
async fn pair(state: State<'_, AppState>, code: String) -> Result<String, AppError> {
    let peer = state.node()?.pair(&code).await.map_err(text)?;
    Ok(peer.name)
}

#[tauri::command]
fn set_discovery(state: State<'_, AppState>, mode: DiscoveryMode) -> Result<(), AppError> {
    state.device.set_discovery_mode(mode).map_err(text)?;
    refresh(state);
    Ok(())
}

#[tauri::command]
fn set_name(state: State<'_, AppState>, name: String) -> Result<(), AppError> {
    state.device.set_name(&name).map_err(text)
}

#[tauri::command]
fn add_address(
    state: State<'_, AppState>,
    peer_id: String,
    address: String,
) -> Result<(), AppError> {
    state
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
    state
        .device
        .remove_manual_address(&peer_id, &address)
        .map_err(text)
}

#[tauri::command]
fn remove_peer(state: State<'_, AppState>, peer_id: String) -> Result<(), AppError> {
    state.device.remove_peer(&peer_id).map_err(text)
}

#[tauri::command]
fn revoke_peer(state: State<'_, AppState>, peer_id: String) -> Result<(), AppError> {
    state.device.revoke_peer(&peer_id).map_err(text)
}

#[tauri::command]
fn revoked_devices(state: State<'_, AppState>) -> Vec<RevokedDevice> {
    state.device.revoked_devices()
}

/// Retry unreachable peers now.
#[tauri::command]
fn refresh(state: State<'_, AppState>) {
    if let Ok(node) = &state.node {
        // `refresh` only touches in-memory timers.
        node.refresh();
    }
}

/// Keep a log and forward every core event to the web view.
fn forward_events(app: AppHandle, device: &Device, log: Arc<Mutex<VecDeque<LogLine>>>) {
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
                let _ = app.emit(LOG_EVENT, line);
            }
            let _ = app.emit(CORE_EVENT, event);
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

fn setup(app: &mut tauri::App) -> anyhow::Result<()> {
    // The environment variables allow a second instance on one machine.
    let data_dir = match std::env::var_os("SCHOOLAPP_DATA_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => app.path().app_data_dir()?,
    };
    let device = Arc::new(Device::open_with(
        &data_dir,
        &default_name(),
        secrets::os_store(),
    )?);
    if let Some(port) = std::env::var("SCHOOLAPP_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
    {
        device.update_settings(|s| s.port = port)?;
    }

    let log: Arc<Mutex<VecDeque<LogLine>>> = Default::default();
    forward_events(app.handle().clone(), &device, log.clone());
    if let Ok(mut log) = log.lock() {
        log.push_back(LogLine {
            time: 0,
            message: format!(
                "private key: {}; data key: {}",
                device.key_location(),
                device.data_key_location()
            ),
            error: false,
        });
    }

    let node = async_runtime::block_on(Node::start(device.clone(), NodeOptions::default()))
        .map_err(|e| AppError::new(ErrorCode::NetworkUnavailable, format!("{e:#}")));
    if let Err(e) = &node
        && let Ok(mut log) = log.lock()
    {
        log.push_back(LogLine {
            time: 0,
            message: format!("networking disabled: {e}"),
            error: true,
        });
    }
    app.manage(AppState { device, node, log });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,schoolsync_core=info".into()),
        )
        .try_init();

    tauri::Builder::default()
        .setup(|app| Ok(setup(app)?))
        .invoke_handler(commands!(tauri::generate_handler))
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
