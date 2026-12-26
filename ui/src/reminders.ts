// Which reminders are due. They are a setting of this device, off until asked
// for.

import type { Item } from "./api";

const MINUTE = 60_000;
/** Before something with a time, and 08:00 on the day of one without. */
const STANDARD = { timed: 15, allDay: -8 * 60 };
/** How long after its time it is still worth saying. */
const LATE = 15 * MINUTE;

/** What a setting ends in when it also rings at the start. */
const AND_AT_START = "+start";

/** Midnight on this device of the day something without a time is on. The date
    stays the same in every zone, so it is read in the zone it was written in. */
function midnight(start: NonNullable<Item["when"]>): Date {
  return new Date(`${new Date(start.utc_ms).toLocaleDateString("sv", { timeZone: start.tz })}T00:00`);
}

/** When to remind of something, or `null` for never. Days are days of the
    calendar, also when the clocks change. */
export function remindAt(start: NonNullable<Item["when"]>, setting: string | null): number | null {
  const remind = setting?.endsWith(AND_AT_START) ? setting.slice(0, -AND_AT_START.length) : setting;
  if (remind === "off") return null;
  const at = /^d(\d+)@(\d\d):(\d\d)$/.exec(remind ?? "");
  if (at) {
    const day = start.all_day
      ? midnight(start)
      : new Date(`${new Date(start.utc_ms).toLocaleDateString("sv")}T00:00`);
    day.setDate(day.getDate() - Number(at[1]));
    day.setHours(Number(at[2]), Number(at[3]));
    return day.getTime();
  }
  const minutes = remind ? Number(remind) : start.all_day ? STANDARD.allDay : STANDARD.timed;
  if (start.all_day) {
    const day = midnight(start);
    day.setMinutes(day.getMinutes() - minutes);
    return day.getTime();
  }
  if (minutes !== 0 && minutes % (24 * 60) === 0) {
    const day = new Date(start.utc_ms);
    day.setDate(day.getDate() - minutes / (24 * 60));
    return day.getTime();
  }
  return start.utc_ms - minutes * MINUTE;
}

/** One date of one item; moving it makes it a new one. */
export const reminderKey = (item: Item, atStart = false) =>
  `${item.id}/${item.date}/${item.when?.utc_ms}${atStart ? "/start" : ""}`;

/** The end of the time in which it is still worth saying: for a whole day, the
    end of that day on this device. */
function sayUntil(start: NonNullable<Item["when"]>): number {
  if (!start.all_day) return start.utc_ms + LATE;
  const day = midnight(start);
  day.setDate(day.getDate() + 1);
  return day.getTime();
}

/** One reminder: an item has one besides, when it also rings at its start. */
export interface Reminder {
  item: Item;
  key: string;
  at: number;
  until: number;
}

/** All reminders of the items, whenever they are. */
function reminders(items: Item[]): Reminder[] {
  return items.flatMap((item) => {
    const start = item.when;
    if (!start || item.done) return [];
    const until = sayUntil(start);
    const before = remindAt(start, item.remind);
    const found: Reminder[] = before === null ? [] : [{ item, key: reminderKey(item), at: before, until }];
    // Only something with a time has a start to ring at; the same time is one reminder.
    if (item.remind?.endsWith(AND_AT_START) && !start.all_day && before !== start.utc_ms) {
      found.push({ item, key: reminderKey(item, true), at: start.utc_ms, until });
    }
    return found;
  });
}

/** The reminders still to come after `now`, soonest first. */
export function upcomingReminders(items: Item[], now: number): Reminder[] {
  return reminders(items)
    .filter((r) => r.at > now)
    .sort((a, b) => a.at - b.at);
}

/** The reminders to give at `now`. */
export function dueReminders(items: Item[], now: number): Reminder[] {
  return reminders(items).filter((r) => now >= r.at && now < r.until);
}

/** The first moment after `now` at which another reminder becomes due. */
export function nextReminderAt(items: Item[], now: number): number | undefined {
  return upcomingReminders(items, now)[0]?.at;
}

const TOLD_KEY = "remindersTold";
const DISMISSED_KEY = "remindersDismissed";
/** More than can be due at once; older ones are forgotten. */
const KEPT = 200;

function keysStored(under: string): string[] {
  try {
    const list: unknown = JSON.parse(globalThis.localStorage?.getItem(under) ?? "[]");
    return Array.isArray(list) ? list.filter((k) => typeof k === "string") : [];
  } catch {
    return [];
  }
}
const storeKeys = (under: string, keys: string[]) =>
  globalThis.localStorage?.setItem(under, JSON.stringify(keys.slice(-KEPT)));

/** What was already sent as a notification, so that a restart does not send it
    again. */
export const toldStored = () => keysStored(TOLD_KEY);
export const storeTold = (told: string[]) => storeKeys(TOLD_KEY, told);

/** What was closed at the top of the app, which stays closed after a restart. */
export const dismissedStored = () => keysStored(DISMISSED_KEY);
export const storeDismissed = (dismissed: string[]) => storeKeys(DISMISSED_KEY, dismissed);

const KEY = "reminders";
export const remindersStored = () => globalThis.localStorage?.getItem(KEY) === "on";
export const storeReminders = (on: boolean) => globalThis.localStorage?.setItem(KEY, on ? "on" : "off");
