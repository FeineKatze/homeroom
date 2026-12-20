// Which reminders are due. They are a setting of this device, off until asked
// for.

import type { Item } from "./api";

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
/** Before something with a time, and 08:00 on the day of one without. */
const STANDARD = { timed: 15, allDay: -8 * 60 };
/** How long after its time it is still worth saying. */
const LATE = 15 * MINUTE;

/** When to remind of something, or `null` for never. */
export function remindAt(start: NonNullable<Item["when"]>, remind: string | null): number | null {
  if (remind === "off") return null;
  const at = /^d(\d+)@(\d\d):(\d\d)$/.exec(remind ?? "");
  if (at) {
    // A date without a time stays the same date in every zone.
    const zone = start.all_day ? { timeZone: start.tz } : {};
    const day = new Date(`${new Date(start.utc_ms).toLocaleDateString("sv", zone)}T00:00`);
    day.setDate(day.getDate() - Number(at[1]));
    day.setHours(Number(at[2]), Number(at[3]));
    return day.getTime();
  }
  const minutes = remind ? Number(remind) : start.all_day ? STANDARD.allDay : STANDARD.timed;
  return start.utc_ms - minutes * MINUTE;
}

/** One date of one item; moving it makes it a new one. */
export const reminderKey = (item: Item) => `${item.id}/${item.date}/${item.when?.utc_ms}`;

/** The end of the time in which it is still worth saying. */
const sayUntil = (start: NonNullable<Item["when"]>) => start.utc_ms + (start.all_day ? DAY : LATE);

/** The reminders still to come after `now`, soonest first. */
export function upcomingReminders(items: Item[], now: number): { item: Item; at: number; until: number }[] {
  return items
    .flatMap((item) => {
      if (!item.when || item.done) return [];
      const at = remindAt(item.when, item.remind);
      return at !== null && at > now ? [{ item, at, until: sayUntil(item.when) }] : [];
    })
    .sort((a, b) => a.at - b.at);
}

/** The tasks and events to remind of at `now`. */
export function dueReminders(items: Item[], now: number): Item[] {
  return items.filter((item) => {
    const start = item.when;
    if (!start || item.done) return false;
    const from = remindAt(start, item.remind);
    return from !== null && now >= from && now < sayUntil(start);
  });
}

/** The first moment after `now` at which another reminder becomes due. */
export function nextReminderAt(items: Item[], now: number): number | undefined {
  return upcomingReminders(items, now)[0]?.at;
}

const TOLD_KEY = "remindersTold";
/** More than can be due at once; older ones are forgotten. */
const TOLD_KEPT = 200;

/** What was already sent as a notification, so that a restart does not send it
    again. */
export function toldStored(): string[] {
  try {
    const list: unknown = JSON.parse(globalThis.localStorage?.getItem(TOLD_KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((k) => typeof k === "string") : [];
  } catch {
    return [];
  }
}
export const storeTold = (told: string[]) =>
  globalThis.localStorage?.setItem(TOLD_KEY, JSON.stringify(told.slice(-TOLD_KEPT)));

const KEY = "reminders";
export const remindersStored = () => globalThis.localStorage?.getItem(KEY) === "on";
export const storeReminders = (on: boolean) => globalThis.localStorage?.setItem(KEY, on ? "on" : "off");
