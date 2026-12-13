// The desktop window. Not used on phones, or in a plain browser.

import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Below this the two panels no longer fit side by side. */
const MIN_WIDTH = 760;
const MIN_HEIGHT = 520;

export async function limitWindowSize() {
  if (!("__TAURI_INTERNALS__" in globalThis) || navigator.userAgent.includes("Android")) return;
  try {
    await getCurrentWindow().setMinSize(new LogicalSize(MIN_WIDTH, MIN_HEIGHT));
  } catch (error) {
    console.error("minimum window size:", error);
  }
}
