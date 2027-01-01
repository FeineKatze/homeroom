// Where the lessons of a WebUntis day go in the period rows.

import type { Lesson, TimeUnit } from "../../api";

export interface Placed {
  lesson: Lesson;
  /** First row, counted from 0, and how many rows. */
  row: number;
  rows: number;
  /** Lessons at the same time stand side by side: which of how many. */
  lane: number;
  lanes: number;
}

/** The lessons of a slot that are not shown, behind a strip with their number. */
export interface Folded {
  row: number;
  rows: number;
  lessons: Lesson[];
}

interface Span {
  lesson: Lesson;
  row: number;
  end: number;
}

/** Puts overlapping lessons next to each other, at most `max`: the rest is `over`.
    They come in the order of their first period. */
function side(spans: Span[], max: number) {
  const ends: number[] = [];
  const shown: Placed[] = [];
  const over: Span[] = [];
  for (const span of spans) {
    let lane = ends.findIndex((end) => end <= span.row);
    if (lane < 0) lane = ends.length;
    if (lane >= max) {
      over.push(span);
      continue;
    }
    ends[lane] = span.end;
    shown.push({ lesson: span.lesson, row: span.row, rows: span.end - span.row, lane, lanes: 1 });
  }
  return { shown, over, lanes: ends.length };
}

/**
 * Lessons start and end on the school's periods, roughly: one that does not
 * takes every period it touches. Where several share a slot, cancelled ones
 * make way for those that take place, and no more than `max` stand side by side.
 * Where there is room for all of them (`roomy`), cancelled ones stay beside.
 */
export function placeDay(
  lessons: Lesson[],
  grid: TimeUnit[],
  max: number,
  roomy = false,
): { placed: Placed[]; folded: Folded[] } {
  const placed: Placed[] = [];
  const folded: Folded[] = [];
  if (!grid.length) return { placed, folded };
  const spans = lessons
    .map((lesson) => {
      let row = grid.findIndex((unit) => unit.end > lesson.start);
      if (row < 0) row = grid.length - 1;
      let end = row + 1;
      while (end < grid.length && grid[end]!.start < lesson.end) end++;
      return { lesson, row, end };
    })
    .sort((a, b) => a.row - b.row || b.end - a.end);

  // Each run of lessons that overlap is laid out on its own.
  for (let from = 0, to: number; from < spans.length; from = to) {
    let last = spans[from]!.end;
    for (to = from + 1; to < spans.length && spans[to]!.row < last; to++)
      last = Math.max(last, spans[to]!.end);
    const cluster = spans.slice(from, to);
    const active = cluster.filter((s) => s.lesson.status !== "cancelled");
    let laid = roomy ? side(cluster, max) : undefined;
    // Not all of them fit: the cancelled ones make way.
    if (!laid || laid.over.length) {
      laid = side(active.length ? active : cluster, max);
      if (active.length)
        laid.over.unshift(...cluster.filter((s) => s.lesson.status === "cancelled"));
    }
    const { shown, over: hidden, lanes } = laid;
    for (const p of shown) p.lanes = lanes;
    placed.push(...shown);
    if (hidden.length) {
      const row = Math.min(...hidden.map((s) => s.row));
      const rows = Math.max(...hidden.map((s) => s.end)) - row;
      folded.push({ row, rows, lessons: hidden.map((s) => s.lesson) });
    }
  }
  return { placed, folded };
}

const minutes = (time: string) =>
  Number(time.slice(0, 2)) * 60 + Number(time.slice(3, 5));

/** For every period, how many longer breaks come before it. */
export function breaksBefore(grid: TimeUnit[]): number[] {
  let count = 0;
  return grid.map((unit, i) => {
    if (i && minutes(unit.start) - minutes(grid[i - 1]!.end) >= 15) count++;
    return count;
  });
}

/** How far down the grid a time of day is (`HH:MM`): so many period rows and so
    many breaks. `"before"` the first period, `"after"` the last. A period's row
    stands for its whole time, however long it is. */
export function dayProgress(grid: TimeUnit[], time: string): { rows: number; breaks: number } | "before" | "after" {
  const now = minutes(time);
  const last = grid.at(-1);
  if (!last || now <= minutes(grid[0]!.start)) return "before";
  if (now >= minutes(last.end)) return "after";
  const breaks = breaksBefore(grid);
  const row = grid.findIndex((unit) => now < minutes(unit.end));
  const [from, to] = [minutes(grid[row]!.start), minutes(grid[row]!.end)];
  if (now >= from) return { rows: row + (now - from) / (to - from), breaks: breaks[row]! };
  // Between two periods: only a longer break has any height to move through.
  const left = minutes(grid[row - 1]!.end);
  const passed = (now - left) / (from - left);
  return { rows: row, breaks: breaks[row - 1]! + (breaks[row]! - breaks[row - 1]!) * passed };
}

/** The number of the week as used in Europe: the first has the year's first Thursday. */
export function weekNumber(monday: string): number {
  const thursday = shiftDay(monday, 3);
  const year = Number(thursday.slice(0, 4));
  const days = (Date.parse(thursday) - Date.UTC(year, 0, 1)) / 86_400_000;
  return Math.floor(days / 7) + 1;
}

/** `YYYY-MM-DD`, `days` later. */
export function shiftDay(day: string, days: number): string {
  const [y, m, d] = day.split("-").map(Number) as [number, number, number];
  return new Date(y, m - 1, d + days).toLocaleDateString("sv");
}

/** The Monday of the week to show first: this week's, or the coming one on a
    weekend. */
export function currentMonday(now = new Date()): string {
  const weekday = now.getDay();
  const off = weekday === 0 ? 1 : weekday === 6 ? 2 : 1 - weekday;
  return shiftDay(now.toLocaleDateString("sv"), off);
}

/** The school day `by` days (1 or -1) from `day`: weekends are stepped over. */
export function schoolDay(day: string, by: number): string {
  let next = shiftDay(day, by);
  while ([0, 6].includes(new Date(`${next}T00:00`).getDay())) next = shiftDay(next, by);
  return next;
}
