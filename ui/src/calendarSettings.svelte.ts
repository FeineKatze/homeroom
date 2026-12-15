// The calendar's settings, on this device.

import type { WeekStart } from "./calendar";

export const WEEK_STARTS: readonly WeekStart[] = [1, 0, 6];

const KEY = "weekStart";

function stored(): WeekStart {
  const value = globalThis.localStorage?.getItem(KEY);
  return WEEK_STARTS.find((d) => String(d) === value) ?? 1;
}

const TAP_KEY = "tapEmptyDayAdds";

export const calendar = $state({
  weekStart: stored(),
  /** On a phone: whether a tap on a day with nothing in it opens Add. */
  tapAdds: globalThis.localStorage?.getItem(TAP_KEY) !== "off",
});

export function chooseTapAdds(on: boolean) {
  globalThis.localStorage?.setItem(TAP_KEY, on ? "on" : "off");
  calendar.tapAdds = on;
}

export function chooseWeekStart(day: WeekStart) {
  globalThis.localStorage?.setItem(KEY, String(day));
  calendar.weekStart = day;
}
