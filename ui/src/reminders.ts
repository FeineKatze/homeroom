// Which reminders are due. They are a setting of this device, off until asked
// for.

import type { Item } from "./api";

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
/** Before something with a time, and 08:00 on the day of one without. */
const STANDARD = { timed: 15, allDay: -8 * 60 };
/** How long after its time it is still worth saying. */
const LATE = 15 * MINUTE;

/** What a setting ends in when it also rings at the start. */
const AND_AT_START = "+start";

/** When to remind of something, or `null` for never. */
export function remindAt(start: NonNullable<Item["when"]>, setting: string | null): number | null {
  const remind = setting?.endsWith(AND_AT_START) ? setting.slice(0, -AND_AT_START.length) : setting;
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
export const reminderKey = (item: Item, atStart = false) =>
  `${item.id}/${item.date}/${item.when?.utc_ms}${atStart ? "/start" : ""}`;

/** The end of the time in which it is still worth saying. */
const sayUntil = (start: NonNullable<Item["when"]>) => start.utc_ms + (start.all_day ? DAY : LATE);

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
