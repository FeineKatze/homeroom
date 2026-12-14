import { expect, test } from "vitest";

import { joinWhen, parseTime, shiftDate } from "./itemForm";

test("times are read the way they are typed", () => {
  expect(["8", "815", "08:15", "8.15", " "].map(parseTime)).toEqual(["08:00", "08:15", "08:15", "08:15", ""]);
  expect(["24:00", "8:60", "noon", "1:2"].map(parseTime)).toEqual([null, null, null, null]);
});

test("a time needs a date, and an end moves with its start", () => {
  expect(joinWhen("2026-12-20", "9", "Start")).toBe("2026-12-20T09:00");
  expect(joinWhen("2026-12-20", "", "Start")).toBe("2026-12-20");
  expect(() => joinWhen("", "9", "Start")).toThrow("needs a date");
  expect(shiftDate("2026-12-31", "2026-12-30", "2027-01-06")).toBe("2027-01-07");
});
