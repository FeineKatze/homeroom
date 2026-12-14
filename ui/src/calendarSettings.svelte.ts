// The day a week starts with, on this device.

import type { WeekStart } from "./calendar";

export const WEEK_STARTS: readonly WeekStart[] = [1, 0, 6];

const KEY = "weekStart";

function stored(): WeekStart {
  const value = globalThis.localStorage?.getItem(KEY);
  return WEEK_STARTS.find((d) => String(d) === value) ?? 1;
}

export const calendar = $state({ weekStart: stored() });

export function chooseWeekStart(day: WeekStart) {
  globalThis.localStorage?.setItem(KEY, String(day));
  calendar.weekStart = day;
}
