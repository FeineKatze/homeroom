// Reminders handed to the system ahead of time, so that they ring with the app
// closed. Only Android can do that. What was handed over is remembered on the
// device: to take it back when it changes, and not to send it a second time.

import type { Item } from "./api";
import { reminderKey, upcomingReminders } from "./reminders";

export interface Alarm {
  id: number;
  title: string;
  body: string;
  /** When it rings. */
  at: number;
}

/** What the system has to offer. */
export interface AlarmSystem {
  /** Whether it can be told anything: Android, with notifications allowed. */
  ready(): Promise<boolean>;
  set(alarms: Alarm[]): Promise<void>;
  cancel(ids: number[]): Promise<void>;
}

interface Kept extends Alarm {
  key: string;
  /** After this there is nothing left to say, so it can be forgotten. */
  until: number;
}

const STORE_KEY = "reminderAlarms";
/** The soonest ones; Android allows an app 500. */
const MOST = 100;

/** The same for one date of an item every time, within the system's 32 bits. */
export function alarmId(name: string): number {
  let hash = 0x811c9dc5;
  for (let i = 0; i < name.length; i++) hash = Math.imul(hash ^ name.charCodeAt(i), 0x01000193);
  return hash >>> 1;
}

function stored(): Kept[] {
  try {
    const list: unknown = JSON.parse(globalThis.localStorage?.getItem(STORE_KEY) ?? "[]");
    return Array.isArray(list) ? (list as Kept[]) : [];
  } catch {
    return [];
  }
}

export function createAlarms(system: AlarmSystem) {
  let kept = stored();
  /** Set again once after a start: a force stop or an update drops them all. */
  const current = new Set<number>();
  let queue = Promise.resolve();

  async function apply(items: Item[], body: (item: Item) => string, now: number) {
    if (!(await system.ready())) return;
    const wanted: Kept[] = upcomingReminders(items, now)
      .slice(0, MOST)
      .map(({ item, at, until }) => ({
        id: alarmId(`${item.id}/${item.date}`),
        key: reminderKey(item),
        title: item.title,
        body: body(item),
        at,
        until,
      }));
    const ids = new Set(wanted.map((a) => a.id));
    // Cancelling also takes away a notification that is showing, so what has
    // rung already is left alone.
    const gone = kept.filter((a) => a.at > now && !ids.has(a.id));
    if (gone.length) await system.cancel(gone.map((a) => a.id));

    const before = new Map(kept.map((a) => [a.id, a]));
    const fresh = wanted.filter((a) => {
      const old = before.get(a.id);
      return !current.has(a.id) || !old || old.at !== a.at || old.title !== a.title || old.body !== a.body;
    });
    if (fresh.length) await system.set(fresh.map(({ id, title, body, at }) => ({ id, title, body, at })));
    for (const a of fresh) current.add(a.id);

    kept = [...kept.filter((a) => a.at <= now && a.until > now && !ids.has(a.id)), ...wanted];
    globalThis.localStorage?.setItem(STORE_KEY, JSON.stringify(kept));
  }

  return {
    /** Make what the system holds match `items`; none of them cancels all. */
    sync(items: Item[], body: (item: Item) => string, now = Date.now()): Promise<void> {
      queue = queue.then(() => apply(items, body, now)).catch((e) => console.error("reminders:", e));
      return queue;
    },
    /** Whether the system was told to ring this one at `at`. */
    handed: (key: string, at: number) => kept.some((a) => a.key === key && a.at === at),
  };
}
