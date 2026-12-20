// Notifications of the system, through Tauri's notification plugin. In a plain
// browser (the mock) there are none; reminders then only show inside the app.
// Nothing rings while the app is closed yet.

import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";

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
    if (await isPermissionGranted()) sendNotification({ title, body });
  } catch (error) {
    console.error("notifications:", error);
  }
}
