import { expect, test } from "vitest";

import type { Lesson } from "./api";
import {
  breaksBefore,
  currentMonday,
  placeDay,
  shiftDay,
  weekNumber,
  dayProgress,
  schoolDay,
} from "./extras/untis/untisWeek";

const grid = [
  { name: "1", start: "08:00", end: "08:45" },
  { name: "2", start: "08:50", end: "09:35" },
  { name: "3", start: "09:45", end: "10:30" },
];
const at = (start: string, end: string, status = "regular") =>
  ({ start, end, status }) as Lesson;
const boxes = (lessons: Lesson[], max = 2) =>
  placeDay(lessons, grid, max).placed.map((p) => [
    p.row,
    p.rows,
    p.lane,
    p.lanes,
  ]);

test("lessons take the periods they touch", () => {
  expect(boxes([at("08:50", "10:30")])).toEqual([[1, 2, 0, 1]]);
  expect(boxes([at("08:20", "09:00")])).toEqual([[0, 2, 0, 1]]);
  expect(boxes([at("18:00", "19:00")])).toEqual([[2, 1, 0, 1]]);
});

test("lessons at the same time stand side by side up to the limit", () => {
  const same = [
    at("08:00", "08:45"),
    at("08:00", "08:45"),
    at("08:00", "08:45"),
    at("09:45", "10:30"),
  ];
  expect(boxes(same)).toEqual([
    [0, 1, 0, 2],
    [0, 1, 1, 2],
    [2, 1, 0, 1],
  ]);
  expect(placeDay(same, grid, 2).folded).toMatchObject([
    { row: 0, rows: 1, lessons: [same[2]] },
  ]);
});

test("a cancelled lesson makes way for one that takes place, and alone is shown", () => {
  const gone = at("08:00", "09:35", "cancelled");
  const day = placeDay([gone, at("08:00", "08:45")], grid, 2);
  expect(day.placed).toHaveLength(1);
  expect(day.folded).toMatchObject([{ row: 0, rows: 2, lessons: [gone] }]);
  expect(boxes([gone])).toEqual([[0, 2, 0, 1]]);
});

test("with room for all, a cancelled lesson stays beside", () => {
  const lessons = [at("08:00", "09:35", "cancelled"), at("08:00", "08:45")];
  expect(placeDay(lessons, grid, 2, true).placed).toHaveLength(2);
  expect(placeDay(lessons, grid, 2, true).folded).toEqual([]);
  // Too many: it is the cancelled one that goes behind the strip.
  const tight = placeDay(lessons, grid, 1, true);
  expect(tight.placed.map((p) => p.lesson.status)).toEqual(["regular"]);
  expect(tight.folded).toMatchObject([{ lessons: [lessons[0]] }]);
});

test("longer breaks and the week's number", () => {
  const long = [...grid, { name: "4", start: "10:50", end: "11:35" }];
  expect(breaksBefore(long)).toEqual([0, 0, 0, 1]);
  expect(weekNumber("2026-12-14")).toBe(51);
  expect(weekNumber("2027-01-04")).toBe(1);
});

test("the week shown first is this one, or the coming one on a weekend", () => {
  expect(currentMonday(new Date(2026, 11, 16))).toBe("2026-12-14");
  expect(currentMonday(new Date(2026, 11, 14))).toBe("2026-12-14");
  expect(currentMonday(new Date(2026, 11, 19))).toBe("2026-12-21");
  expect(currentMonday(new Date(2026, 11, 20))).toBe("2026-12-21");
  expect(shiftDay("2026-12-28", 7)).toBe("2027-01-04");
});

test("the current time is placed in the period rows", () => {
  const unit = (start: string, end: string) => ({ name: "", start, end });
  const grid = [unit("08:00", "08:50"), unit("08:55", "09:45"), unit("10:05", "10:55")];
  expect(dayProgress(grid, "07:59")).toBe("before");
  expect(dayProgress(grid, "08:25")).toEqual({ rows: 0.5, breaks: 0 });
  // A short break has no height of its own, a long one does.
  expect(dayProgress(grid, "08:52")).toEqual({ rows: 1, breaks: 0 });
  expect(dayProgress(grid, "09:55")).toEqual({ rows: 2, breaks: 0.5 });
  expect(dayProgress(grid, "10:30")).toEqual({ rows: 2.5, breaks: 1 });
  expect(dayProgress(grid, "10:55")).toBe("after");
  expect(dayProgress([], "10:00")).toBe("before");
});

test("stepping by school day passes over the weekend", () => {
  expect(schoolDay("2026-12-21", 1)).toBe("2026-12-22");
  expect(schoolDay("2026-12-18", 1)).toBe("2026-12-21");
  expect(schoolDay("2026-12-21", -1)).toBe("2026-12-18");
});
