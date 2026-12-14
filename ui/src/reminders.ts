// Which reminders are due. They are a setting of this device, off until asked
// for.

import type { Item } from "./api";

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
/** Before a timed event, and 08:00 of an all-day one. */
const STANDARD = { timed: 15, allDay: -8 * 60 };
/** How long after a timed event began it is still worth saying. */
const LATE = 15 * MINUTE;

/** The events to remind of at `now`. */
export function dueReminders(events: Item[], now: number): Item[] {
  return events.filter((event) => {
    const start = event.when;
    if (!start || event.remind === "off") return false;
    const minutes = event.remind ? Number(event.remind) : start.all_day ? STANDARD.allDay : STANDARD.timed;
    const until = start.utc_ms + (start.all_day ? DAY : LATE);
    return now >= start.utc_ms - minutes * MINUTE && now < until;
  });
}

const KEY = "reminders";
export const remindersStored = () => globalThis.localStorage?.getItem(KEY) === "on";
export const storeReminders = (on: boolean) => globalThis.localStorage?.setItem(KEY, on ? "on" : "off");
