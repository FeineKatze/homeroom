// Which of the two time selectors is shown: the clock, unless the columns were
// chosen.

export const SELECTORS = ["clock", "columns"] as const;
export type Selector = (typeof SELECTORS)[number];

const KEY = "timeSelector";
const stored = () => SELECTORS.find((s) => s === globalThis.localStorage?.getItem(KEY)) ?? "clock";

export const timeSelector = $state({ kind: stored() });

/** Remembered on this device only. */
export function chooseSelector(kind: Selector) {
  globalThis.localStorage?.setItem(KEY, kind);
  timeSelector.kind = kind;
}
