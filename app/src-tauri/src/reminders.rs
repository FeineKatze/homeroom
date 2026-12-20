//! Reminders that ring with the app closed (Android): the core plans them and
//! hands them to the phone's alarms (`ReminderAlarms.kt`). Planned at the start,
//! after every change of the data and now and then, so that what arrives from
//! another device gets its reminder too.

// Only Android starts it.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use schoolsync_core::{
    Device, Event,
    reminders::{Alarm, AlarmSink, Planner},
};
use serde_json::json;
use tauri::{AppHandle, async_runtime};
use tokio::sync::Notify;

use crate::{LogLine, add_log, background};

/// Asked for when the settings of reminders changed.
pub(crate) static WAKE: Notify = Notify::const_new();

/// How long to wait for more changes before planning.
const SETTLE: Duration = Duration::from_secs(1);
/// Planned again at least this often, which also moves the days it looks at.
const EVERY: Duration = Duration::from_secs(30 * 60);

struct PhoneAlarms(AppHandle, Arc<Mutex<VecDeque<LogLine>>>);

impl AlarmSink for PhoneAlarms {
    fn set(&mut self, alarms: &[Alarm]) -> Result<()> {
        let ids: Vec<_> = alarms
            .iter()
            .map(|a| format!("{} at {}", a.title, a.at))
            .collect();
        add_log(&self.1, format!("reminders: set {}", ids.join("; ")), false);
        background::plugin_call(&self.0, "setAlarms", json!({ "alarms": alarms }))
    }

    fn cancel(&mut self, ids: &[i32]) -> Result<()> {
        add_log(&self.1, format!("reminders: cancel {}", ids.len()), false);
        background::plugin_call(&self.0, "cancelAlarms", json!({ "ids": ids }))
    }

    fn show(&mut self, alarm: &Alarm) -> Result<()> {
        add_log(&self.1, format!("reminders: show {}", alarm.title), false);
        background::plugin_call(&self.0, "showReminder", alarm)
    }
}

/// Plan for as long as the core runs.
pub(crate) fn start(app: AppHandle, device: Arc<Device>, log: Arc<Mutex<VecDeque<LogLine>>>) {
    async_runtime::spawn(async move {
        let planner = Arc::new(Mutex::new(Planner::for_device(&device)));
        let mut events = device.subscribe();
        loop {
            let (app, device, planner, sink_log) =
                (app.clone(), device.clone(), planner.clone(), log.clone());
            let planned = async_runtime::spawn_blocking(move || {
                let mut planner = planner.lock().unwrap_or_else(|e| e.into_inner());
                planner.sync_device(&device, &mut PhoneAlarms(app, sink_log))
            })
            .await;
            match planned {
                Ok(Ok(())) => {}
                Ok(Err(e)) => add_log(&log, format!("reminders: {e:#}"), true),
                Err(e) => add_log(&log, format!("reminders: {e}"), true),
            }
            tokio::select! {
                changed = changed(&mut events) => {
                    if !changed {
                        return;
                    }
                    // One change is often followed by more.
                    tokio::time::sleep(SETTLE).await;
                    while events.try_recv().is_ok() {}
                }
                () = WAKE.notified() => {}
                () = tokio::time::sleep(EVERY) => {}
            }
        }
    });
}

/// Waits for the data to change; `false` once no more can come.
async fn changed(events: &mut tokio::sync::broadcast::Receiver<Event>) -> bool {
    use tokio::sync::broadcast::error::RecvError;
    loop {
        match events.recv().await {
            Ok(Event::TasksChanged) | Err(RecvError::Lagged(_)) => return true,
            Err(RecvError::Closed) => return false,
            Ok(_) => {}
        }
    }
}
