// "Keep running when closed": a setting of this computer. The backend does it,
// and is told after every start.

import { api } from "./api";
import { i18n } from "./i18n/index.svelte";

const KEY = "keepRunning";
export const keepRunningStored = () => globalThis.localStorage?.getItem(KEY) === "on";
export const storeKeepRunning = (on: boolean) => globalThis.localStorage?.setItem(KEY, on ? "on" : "off");

/** A computer, where a window can be closed and left running. */
export const canKeepRunning = () => !navigator.userAgent.includes("Android");

/** `false` if there is no tray to keep it in. */
export async function applyKeepRunning(on: boolean): Promise<boolean> {
  try {
    return await api.commands.setKeepRunning(on, i18n.t.tray.open, i18n.t.tray.quit);
  } catch (error) {
    console.error("keep running:", error);
    return false;
  }
}
