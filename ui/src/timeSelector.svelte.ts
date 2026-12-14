// Which of the two time selectors is shown. Both exist to be compared; one of
// them is to go.

export const SELECTORS = ["columns", "clock"] as const;
export type Selector = (typeof SELECTORS)[number];

const KEY = "timeSelector";
const stored = () => SELECTORS.find((s) => s === globalThis.localStorage?.getItem(KEY)) ?? "columns";

export const timeSelector = $state({ kind: stored() });

/** Remembered on this device only. */
export function chooseSelector(kind: Selector) {
  globalThis.localStorage?.setItem(KEY, kind);
  timeSelector.kind = kind;
}
