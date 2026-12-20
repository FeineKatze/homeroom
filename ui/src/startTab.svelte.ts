// Which tab the app opens on, on this device.

const KEY = "startTab";

/** The first of each is what opens if nothing was chosen. */
export const PC_START_TABS = ["manage", "calendar", "webuntis", "notes"] as const;
export const PHONE_START_TABS = ["lists", "calendar", "webuntis", "notes"] as const;

export const startTab = $state({
  chosen: globalThis.localStorage?.getItem(KEY) ?? undefined,
});

export function chooseStartTab(tab: string) {
  globalThis.localStorage?.setItem(KEY, tab);
  startTab.chosen = tab;
}

/** The chosen tab, if this layout has it. */
export function startingTab(phone: boolean): string | undefined {
  const tabs: readonly string[] = phone ? PHONE_START_TABS : PC_START_TABS;
  return tabs.find((t) => t === startTab.chosen);
}
