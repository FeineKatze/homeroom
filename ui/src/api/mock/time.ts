// Dates for the mock. It works in the browser's own time zone only; the real
// backend converts from whichever zone it is given.

import type { AppError, ErrorCode, When } from "..";

/** What a failed command rejects with. */
export const appError = (code: ErrorCode, message: string): AppError => ({ code, message });

export const ZONE = Intl.DateTimeFormat().resolvedOptions().timeZone;

const two = (n: number) => String(n).padStart(2, "0");

export function dateKey(d: Date): string {
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/** Midnight, `days` from `from`. */
export function addDays(from: Date, days: number): Date {
  return new Date(from.getFullYear(), from.getMonth(), from.getDate() + days);
}

/** A date at `HH:MM`, or all day without a time. */
export function when(day: Date, time?: string): When {
  const [hours, minutes] = (time ?? "00:00").split(":").map(Number);
  const at = new Date(day.getFullYear(), day.getMonth(), day.getDate(), hours, minutes);
  return { utc_ms: at.getTime(), tz: ZONE, all_day: time === undefined };
}

/** `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`, with the core's error message. */
export function parseWhen(text: string): When {
  const match = /^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d))?$/.exec(text.trim());
  if (match) {
    const [, y, m, d, hours, minutes] = match;
    const day = new Date(Number(y), Number(m) - 1, Number(d));
    if (dateKey(day) === `${y}-${m}-${d}`) {
      return when(day, hours === undefined ? undefined : `${hours}:${minutes}`);
    }
  }
  // Thrown as a string, like the real commands.
  throw appError("invalid_date", `not a date (YYYY-MM-DD or YYYY-MM-DDTHH:MM): "${text}"`);
}

/**
 * The dates of a series up to `until`. Only FREQ is honoured: enough for the
 * mock, which is not a test of recurrence.
 */
export function occurrenceDays(start: Date, rrule: string, until: Date): Date[] {
  const frequency = /FREQ=(\w+)/.exec(rrule)?.[1];
  const days: Date[] = [];
  const end = /UNTIL=(\d{4})(\d{2})(\d{2})/.exec(rrule);
  if (end) {
    const last = new Date(Number(end[1]), Number(end[2]) - 1, Number(end[3]));
    if (last < until) until = last;
  }
  for (let n = 0; n < 2000; n++) {
    const day =
      frequency === "DAILY" || frequency === "WEEKLY"
        ? addDays(start, n * (frequency === "DAILY" ? 1 : 7))
        : new Date(
            start.getFullYear() + (frequency === "YEARLY" ? n : 0),
            start.getMonth() + (frequency === "MONTHLY" ? n : 0),
            start.getDate(),
          );
    if (day > until) break;
    // Like the real rules, skip months that lack the day.
    if (frequency === "DAILY" || frequency === "WEEKLY" || day.getDate() === start.getDate()) {
      days.push(day);
    }
  }
  return days;
}
