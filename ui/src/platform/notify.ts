// Notifications of the system, through Tauri's notification plugin. In a plain
// browser (the mock) there are none; reminders then only show inside the app.
// Only Android can be told to show one later, with the app closed.

import {
  cancel,
  isPermissionGranted,
  requestPermission,
  Schedule,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { invoke } from "@tauri-apps/api/core";

import type { AlarmSystem } from "../alarms";
import { api } from "../api";

export type NotifyState = "granted" | "denied" | "unavailable";

const supported = () => "__TAURI_INTERNALS__" in globalThis;

/** Whether notifications may be shown, asking the user if that is not decided. */
export async function allowNotifications(): Promise<NotifyState> {
  if (!supported()) return "unavailable";
  try {
    if (await isPermissionGranted()) return "granted";
    return (await requestPermission()) === "granted" ? "granted" : "denied";
  } catch (error) {
    console.error("notifications:", error);
    return "unavailable";
  }
}

/** Show one, if that is allowed. Never asks and never throws. */
export async function notify(title: string, body: string): Promise<void> {
  if (!supported()) return;
  try {
    if (!(await isPermissionGranted())) return;
    const icon = (await api.commands.notificationIcon()) ?? undefined;
    sendNotification({ title, body, icon });
  } catch (error) {
    console.error("notifications:", error);
  }
}

export const alarmSystem: AlarmSystem = {
  ready: async () => supported() && navigator.userAgent.includes("Android") && (await isPermissionGranted()),
  async set(alarms) {
    const notifications = alarms.map(({ id, title, body, at }) => {
      const one = { id, title, body, autoCancel: true, schedule: Schedule.at(new Date(at), false, true) };
      // The plugin saves this field for after a restart of the phone but never
      // fills it itself (2.8.1). Its own "send with a schedule" saves nothing.
      return { ...one, sourceJson: JSON.stringify(one) };
    });
    await invoke("plugin:notification|batch", { notifications });
  },
  cancel,
};
