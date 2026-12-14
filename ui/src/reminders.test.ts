import { expect, test } from "vitest";

import type { Item } from "./api";
import { dueReminders } from "./reminders";

const at = (local: string) => new Date(local).getTime();

function event(start: string, remind: string | null = null): Item {
  const all_day = start.length === 10;
  const when = { utc_ms: at(all_day ? `${start}T00:00` : start), tz: "UTC", all_day };
  return { when, remind } as Item;
}

test("the standard reminder is 15 minutes before, or 08:00 for a whole day", () => {
  const due = (item: Item, now: string) => dueReminders([item], at(now)).length === 1;
  const timed = event("2026-12-21T17:00");
  expect([due(timed, "2026-12-21T16:44"), due(timed, "2026-12-21T16:45")]).toEqual([false, true]);
  expect(due(timed, "2026-12-21T17:20")).toBe(false);
  const day = event("2026-12-21");
  expect([due(day, "2026-12-21T07:59"), due(day, "2026-12-21T08:00")]).toEqual([false, true]);
  expect(due(event("2026-12-21", "960"), "2026-12-20T08:00")).toBe(true);
  expect(due(event("2026-12-21T17:00", "off"), "2026-12-21T16:50")).toBe(false);
});
