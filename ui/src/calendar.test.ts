import { expect, test } from "vitest";

import type { Item } from "./api";
import { entry, isoDay, layoutWeek, monthWeeks } from "./calendar";

const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
const when = (local: string) => {
  const all_day = local.length === 10;
  return { utc_ms: new Date(all_day ? `${local}T00:00` : local).getTime(), tz: zone, all_day };
};
const event = (title: string, start: string, end?: string) =>
  entry("event", { title, when: when(start), end: end ? when(end) : null } as Item)!;

test("a month is filled up to whole weeks from the chosen day", () => {
  const monday = monthWeeks(new Date(2026, 11, 1), 1);
  expect([monday.length, isoDay(monday[0]![0]!), isoDay(monday[4]![6]!)]).toEqual([5, "2026-11-30", "2027-01-03"]);
  const sunday = monthWeeks(new Date(2026, 11, 1), 0);
  expect(isoDay(sunday[0]![0]!)).toBe("2026-11-29");
});

test("one day is full or timed, several days are one strip", () => {
  expect(event("a", "2026-12-08").style).toBe("full");
  expect(event("b", "2026-12-08T09:00", "2026-12-08T10:00")).toMatchObject({ style: "timed", time: "09:00" });
  // Until midnight is still one day.
  expect(event("c", "2026-12-08T22:00", "2026-12-09T00:00").style).toBe("timed");
  expect(event("d", "2026-12-08", "2026-12-10").style).toBe("strip");
});

test("a strip is cut at the end of a week and others go below it", () => {
  const weeks = monthWeeks(new Date(2026, 11, 1), 1);
  const entries = [event("trip", "2026-12-11", "2026-12-15"), event("test", "2026-12-12T08:00")];
  expect(layoutWeek(weeks[1]!, entries).map((s) => [s.entry.item.title, s.column, s.span, s.lane, s.after])).toEqual([
    ["trip", 4, 3, 0, true],
    ["test", 5, 1, 1, false],
  ]);
  expect(layoutWeek(weeks[2]!, entries)[0]).toMatchObject({ column: 0, span: 2, before: true, after: false });
});
