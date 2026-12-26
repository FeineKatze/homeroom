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
    reminders::{Alarm, AlarmSink, Planner, upcoming_items},
};
use serde_json::json;
use tauri::async_runtime;
use tokio::sync::Notify;

use crate::host::{LogLine, add_log};

/// Asked for when the settings of reminders changed.
pub(crate) static WAKE: Notify = Notify::const_new();

/// How long to wait for more changes before planning.
const SETTLE: Duration = Duration::from_secs(1);
/// Planned again at least this often, which also moves the days it looks at.
const EVERY: Duration = Duration::from_secs(30 * 60);

/// What the phone is to do, in order. The Kotlin side takes it (`ReminderAlarms.drain`):
/// the web view's plugin calls do not work once the window is gone, and these
/// have to work then.
static OPS: Mutex<Vec<serde_json::Value>> = Mutex::new(Vec::new());

fn push(op: serde_json::Value) {
    OPS.lock().unwrap_or_else(|e| e.into_inner()).push(op);
}

/// Called from Kotlin: everything queued since the last call, as JSON.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_feinekatze_schoolapp_ReminderAlarms_takeOps<'a>(
    mut env: jni::JNIEnv<'a>,
    _class: jni::objects::JClass<'a>,
) -> jni::sys::jstring {
    let ops = std::mem::take(&mut *OPS.lock().unwrap_or_else(|e| e.into_inner()));
    let text = serde_json::Value::Array(ops).to_string();
    env.new_string(text)
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

struct PhoneAlarms(Arc<Mutex<VecDeque<LogLine>>>);

impl AlarmSink for PhoneAlarms {
    fn set(&mut self, alarms: &[Alarm]) -> Result<()> {
        let names: Vec<_> = alarms
            .iter()
            .map(|a| format!("{} at {}", a.title, a.at))
            .collect();
        add_log(
            &self.0,
            format!("reminders: set {}", names.join("; ")),
            false,
        );
        push(json!({ "op": "set", "alarms": alarms }));
        Ok(())
    }

    fn cancel(&mut self, ids: &[i32]) -> Result<()> {
        add_log(&self.0, format!("reminders: cancel {}", ids.len()), false);
        push(json!({ "op": "cancel", "ids": ids }));
        Ok(())
    }

    fn show(&mut self, alarm: &Alarm) -> Result<()> {
        add_log(&self.0, format!("reminders: show {}", alarm.title), false);
        push(json!({ "op": "show", "alarm": alarm }));
        Ok(())
    }
}

/// Plan for as long as the core runs.
pub(crate) fn start(device: Arc<Device>, log: Arc<Mutex<VecDeque<LogLine>>>) {
    async_runtime::spawn(async move {
        let planner = Arc::new(Mutex::new(Planner::for_device(&device)));
        let mut events = device.subscribe();
        let mut why = "start";
        loop {
            let (device, planner, sink_log) = (device.clone(), planner.clone(), log.clone());
            let planned = async_runtime::spawn_blocking(move || {
                let mut planner = planner.lock().unwrap_or_else(|e| e.into_inner());
                // Numbers only: enough to see in the debug log what a pass had.
                let on = device.settings().reminders.on;
                let entries = upcoming_items(&device).map_or(-1, |i| i.len() as i64);
                add_log(
                    &sink_log,
                    format!("reminders: pass after {why}, on: {on}, entries: {entries}"),
                    false,
                );
                planner.sync_device(&device, &mut PhoneAlarms(sink_log))
            })
            .await;
            match planned {
                Ok(Ok(())) => {}
                Ok(Err(e)) => add_log(&log, format!("reminders: {e:#}"), true),
                Err(e) => add_log(&log, format!("reminders: {e}"), true),
            }
            why = tokio::select! {
                changed = changed(&mut events) => {
                    if !changed {
                        return;
                    }
                    // One change is often followed by more.
                    tokio::time::sleep(SETTLE).await;
                    while events.try_recv().is_ok() {}
                    "a change"
                }
                () = WAKE.notified() => "a setting",
                () = tokio::time::sleep(EVERY) => "a while",
            };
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
