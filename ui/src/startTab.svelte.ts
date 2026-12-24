// Which tab the app opens on, on this device.

import { arrangement, type TabId } from "./tabs.svelte";

const KEY = "startTab";

export const startTab = $state({
  chosen: globalThis.localStorage?.getItem(KEY) ?? undefined,
});

export function chooseStartTab(tab: string) {
  globalThis.localStorage?.setItem(KEY, tab);
  startTab.chosen = tab;
}

/** What can be chosen: the main panel's tabs, or the bottom bar's. */
export const startTabs = (phone: boolean): TabId[] => arrangement(phone).first.filter((t) => t !== "settings");

/** The chosen tab, if it is among those. Without one, the first tab opens. */
export function startingTab(phone: boolean): TabId | undefined {
  return startTabs(phone).find((t) => t === startTab.chosen);
}
