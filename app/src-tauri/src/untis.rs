//! The commands of the WebUntis extra.

use homeroom_core::AppError;
use homeroom_core::untis::{Identity, UntisConfig, UntisOffer, UntisWeek, WeekTable};
use tauri::State;

use crate::{AppState, blocking, refresh, text};

/// Whether the extra is switched on.
#[tauri::command]
pub fn get_untis_on(state: State<'_, AppState>) -> Result<bool, AppError> {
    Ok(state.running()?.device.untis_on())
}

#[tauri::command]
pub fn set_untis_on(state: State<'_, AppState>, on: bool) -> Result<(), AppError> {
    let running = state.running()?;
    running.device.set_untis_on(on).map_err(text)?;
    refresh(state);
    Ok(())
}

/// The WebUntis settings, `null` if it is not set up. The password is not part of them.
#[tauri::command]
pub fn get_untis(state: State<'_, AppState>) -> Result<Option<UntisConfig>, AppError> {
    Ok(state.running()?.device.untis_config())
}

/// Log in to check the settings; if that works, keep them and the password.
/// Talks to the network, so it can take a while.
#[tauri::command]
pub async fn connect_untis(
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
pub async fn disconnect_untis(state: State<'_, AppState>) -> Result<(), AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.untis_disconnect()).await
}

/// The week with `day` as it was fetched last; no network. `null` if never.
#[tauri::command]
pub fn untis_cached_week(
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
pub async fn untis_week(
    state: State<'_, AppState>,
    day: String,
    whole_class: bool,
) -> Result<UntisWeek, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.untis_week(&day, whole_class)).await
}

/// Add a color preset for each of one's own WebUntis subjects that has none yet.
/// Returns how many were added.
#[tauri::command]
pub async fn add_untis_presets(state: State<'_, AppState>) -> Result<u32, AppError> {
    let device = state.running()?.device.clone();
    blocking(move || device.untis_add_subject_presets()).await
}

/// Offer this device's WebUntis login to a connected device. Returns once it was
/// accepted there and that device logged in; can take a couple of minutes.
#[tauri::command]
pub async fn send_untis(state: State<'_, AppState>, peer_id: String) -> Result<(), AppError> {
    let running = state.running()?;
    running.node()?.send_untis(&peer_id).await.map_err(text)
}

/// The login another device offers, waiting for an answer, or `null`.
#[tauri::command]
pub fn untis_offer(state: State<'_, AppState>) -> Result<Option<UntisOffer>, AppError> {
    let running = state.running()?;
    Ok(running.device.untis_offer())
}

/// Take over an offered login (logs in, so it can take a while), or decline it.
#[tauri::command]
pub async fn answer_untis_offer(
    state: State<'_, AppState>,
    id: u32,
    accept: bool,
) -> Result<(), AppError> {
    let running = state.running()?;
    let device = running.device.clone();
    blocking(move || device.untis_answer(id, accept)).await
}
