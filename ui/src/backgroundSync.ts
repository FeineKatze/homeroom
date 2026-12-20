// "Sync in the background" (Android): the app keeps syncing with its window
// closed, with a permanent notification. The phone holds the setting; the
// words of the notification are sent along, as the service shows them alone.

import { api } from "./api";
import { i18n } from "./i18n/index.svelte";

export const canSyncInBackground = () => navigator.userAgent.includes("Android");

/** The setting as it is, after changing it if `set` is not `null`. */
export async function backgroundSync(set: boolean | null): Promise<boolean> {
  try {
    const t = i18n.t.sync;
    return await api.commands.backgroundSync(set, t.title, t.text, t.stop);
  } catch (error) {
    console.error("background sync:", error);
    return false;
  }
}
