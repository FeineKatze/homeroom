// What the core needs to ring reminders by itself (Android): whether this device
// reminds, and how dates are written in the notification.

import { api } from "./api";
import { canSyncInBackground } from "./backgroundSync";
import { i18n } from "./i18n/index.svelte";

export function sendReminderOptions(on: boolean) {
  if (!canSyncInBackground()) return;
  api.commands.setReminderOptions(on, i18n.dates).catch((error) => console.error("reminders:", error));
}
