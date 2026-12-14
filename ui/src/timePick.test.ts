import { expect, test } from "vitest";

import { onClock, turn } from "./timePick";

test("turning goes around, and first to the next step", () => {
  expect([turn(23, 1, 1, 24), turn(0, -1, 1, 24), turn(55, 1, 5, 60), turn(0, -1, 5, 60)]).toEqual([0, 23, 0, 55]);
  expect([turn(7, 1, 5, 60), turn(7, -1, 5, 60)]).toEqual([10, 5]);
});

test("the clock face reads hours in two rings and minutes around", () => {
  // Three o'clock, on the outer and on the inner ring.
  expect([onClock(0.82, 0, "hour", false), onClock(0.54, 0, "hour", false)]).toEqual([3, 15]);
  expect(onClock(0, -0.8, "hour", false)).toBe(0);
  // A little past a quarter.
  expect([onClock(0.8, 0.08, "minute", true), onClock(0.8, 0.08, "minute", false)]).toEqual([16, 15]);
});
