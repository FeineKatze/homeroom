// Dates and repeat rules as people read them.

import type { Item, When } from "./api";

/** The system's regional format; unset means the web view's own. */
let locale: string | undefined;

export function useLocale(wanted: string | null) {
  // An unusual system setting must not break every date.
  try {
    locale = wanted ? Intl.DateTimeFormat.supportedLocalesOf(wanted)[0] : undefined;
  } catch {
    locale = undefined;
  }
}

const DATE: Intl.DateTimeFormatOptions = { day: "2-digit", month: "2-digit", year: "numeric" };

/** A timed value is shown in this device's zone. A date stays the same date. */
function formatWhen(when: When): string {
  const at = new Date(when.utc_ms);
  return when.all_day
    ? at.toLocaleDateString(locale, { ...DATE, timeZone: when.tz })
    : at.toLocaleString(locale, { ...DATE, hour: "2-digit", minute: "2-digit" });
}

const REPEATS: Record<string, string> = {
  "FREQ=DAILY": "Daily",
  "FREQ=WEEKLY": "Weekly",
  "FREQ=MONTHLY": "Monthly",
  "FREQ=YEARLY": "Yearly",
};

/** The line under a title: when, how often, and whether this date differs. */
export function details(item: Item): string {
  return [
    item.when ? formatWhen(item.when) + (item.end ? ` – ${formatWhen(item.end)}` : "") : "",
    item.rrule ? (REPEATS[item.rrule] ?? item.rrule) : "",
    item.changed ? "changed" : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

export function ago(then: number, now: number): string {
  const s = Math.max(0, Math.round((now - then) / 1000));
  if (s < 60) return `${s}s ago`;
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
}
