// Which days a month view shows, and where tasks and events go in them.

import type { Item, When } from "./api";

/** `YYYY-MM-DD`, in local time. */
export const isoDay = (date: Date) => date.toLocaleDateString("sv");

/** 0 is Sunday, as `Date.getDay` counts. */
export type WeekStart = 0 | 1 | 6;

/** The weekdays in the order they are shown. */
export const weekOrder = (start: WeekStart) => Array.from({ length: 7 }, (_, i) => (start + i) % 7);

/** The weeks that hold the month of `month`, filled up with the days before
    and after it. */
export function monthWeeks(month: Date, start: WeekStart): Date[][] {
  const [year, m] = [month.getFullYear(), month.getMonth()];
  const lead = (new Date(year, m, 1).getDay() - start + 7) % 7;
  const count = Math.ceil((lead + new Date(year, m + 1, 0).getDate()) / 7);
  return Array.from({ length: count }, (_, w) =>
    Array.from({ length: 7 }, (_, d) => new Date(year, m, 1 - lead + w * 7 + d)),
  );
}

export interface Entry {
  kind: "task" | "event";
  item: Item;
  /** First and last day. */
  from: string;
  to: string;
  /** `full`: a whole day. `timed`: a time in one day. `strip`: several days. */
  style: "full" | "timed" | "strip";
  /** `HH:MM`, or empty. */
  time: string;
}

function dayOf(when: When): string {
  // A date without a time stays the same date in every zone.
  return new Date(when.utc_ms).toLocaleDateString("sv", when.all_day ? { timeZone: when.tz } : {});
}

export function entry(kind: Entry["kind"], item: Item): Entry | undefined {
  const start = item.when;
  if (!start) return;
  const from = dayOf(start);
  // Ending at midnight does not reach into that day.
  const end = item.end && { ...item.end, utc_ms: item.end.utc_ms - (item.end.all_day ? 0 : 1) };
  const last = end ? dayOf(end) : from;
  const to = last > from ? last : from;
  const time = start.all_day ? "" : new Date(start.utc_ms).toLocaleTimeString("sv").slice(0, 5);
  const style = to > from ? "strip" : start.all_day ? "full" : "timed";
  return { kind, item, from, to, style, time };
}

export interface Segment {
  entry: Entry;
  /** The first column, from 0, and how many it covers. */
  column: number;
  span: number;
  /** The row within the week, from 0. */
  lane: number;
  /** It goes on from the week before, or into the next. */
  before: boolean;
  after: boolean;
}

const RANK = { strip: 0, full: 1, timed: 2 };

/** The entries of one week, several days as one piece, none overlapping. */
export function layoutWeek(week: Date[], entries: Entry[]): Segment[] {
  const days = week.map(isoDay);
  const [first, last] = [days[0]!, days[6]!];
  const taken: boolean[][] = [];
  return entries
    .filter((e) => e.from <= last && e.to >= first)
    .sort(
      (a, b) =>
        RANK[a.style] - RANK[b.style] ||
        a.from.localeCompare(b.from) ||
        b.to.localeCompare(a.to) ||
        a.time.localeCompare(b.time) ||
        a.item.title.localeCompare(b.item.title),
    )
    .map((entry) => {
      const column = entry.from < first ? 0 : days.indexOf(entry.from);
      const end = entry.to > last ? 6 : days.indexOf(entry.to);
      const columns = Array.from({ length: end - column + 1 }, (_, i) => column + i);
      let lane = 0;
      while (columns.some((c) => taken[lane]?.[c])) lane++;
      for (const c of columns) (taken[lane] ??= [])[c] = true;
      return { entry, column, span: columns.length, lane, before: entry.from < first, after: entry.to > last };
    });
}

/** Whether dark text reads better than light on `#rrggbb`. */
export function isLight(color: string): boolean {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  return 0.299 * r! + 0.587 * g! + 0.114 * b! > 150;
}
