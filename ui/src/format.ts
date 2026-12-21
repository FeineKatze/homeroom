import { ruleChoice } from "./itemForm";
import { i18n } from "./i18n/index.svelte";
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
export function formatWhen(when: When): string {
  const at = new Date(when.utc_ms);
  if (when.all_day) return showDate(at.toLocaleDateString("sv", { timeZone: when.tz }));
  const time = at.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
  return `${showDate(at.toLocaleDateString("sv"))}, ${time}`;
}

const REPEATS = {
  "FREQ=DAILY": "daily",
  "FREQ=WEEKLY": "weekly",
  "FREQ=MONTHLY": "monthly",
  "FREQ=YEARLY": "yearly",
} as const;

/** A rule with more to it than how often is shown as written. */
function repeats(rule: string): string {
  const known = REPEATS[ruleChoice(rule) as keyof typeof REPEATS];
  return known ? i18n.t.repeat[known] : rule;
}

/** The line under a title: when, how often, and whether this date differs. */
export function details(item: Item): string {
  return [
    item.when ? formatWhen(item.when) + (item.end ? ` – ${formatWhen(item.end)}` : "") : "",
    item.rrule ? repeats(item.rrule) : "",
    item.changed ? i18n.t.item.changed : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

export function ago(then: number, now: number): string {
  const s = Math.max(0, Math.round((now - then) / 1000));
  if (s < 60) return i18n.t.ago.seconds(s);
  if (s < 3600) return i18n.t.ago.minutes(Math.floor(s / 60));
  if (s < 86400) return i18n.t.ago.hours(Math.floor(s / 3600));
  return i18n.t.ago.days(Math.floor(s / 86400));
}

type Part = "day" | "month" | "year";

/** The order and separator of a date, as chosen in Settings. */
function dateShape(): { order: Part[]; separator: string } {
  if (i18n.dates !== "system") {
    const separator = i18n.dates.replace(/[DMY]/g, "")[0]!;
    const names = { D: "day", M: "month", Y: "year" } as const;
    const order = i18n.dates.split(separator).map((p) => names[p[0] as "D" | "M" | "Y"]);
    return { order, separator };
  }
  const parts = new Intl.DateTimeFormat(locale, DATE).formatToParts(new Date(2000, 0, 2));
  return {
    order: parts.map((p) => p.type).filter((t): t is Part => t === "day" || t === "month" || t === "year"),
    separator: parts.find((p) => p.type === "literal")?.value ?? ".",
  };
}

/** What to type, such as `DD.MM.YYYY`. */
export function datePlaceholder(): string {
  const { order, separator } = dateShape();
  return order.map((p) => i18n.t.date[p]).join(separator);
}

/** `YYYY-MM-DD` as the regional format writes it; anything else unchanged. */
export function showDate(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!match) return iso;
  const [, year, month, day] = match;
  const { order, separator } = dateShape();
  return order.map((p) => ({ day, month, year })[p]).join(separator);
}

/** A typed date as `YYYY-MM-DD`, or `null` if it is none. The year may be
    left out for this one, or written with two digits. */
export function readDate(typed: string): string | null {
  const text = typed.trim();
  if (!text) return "";
  const numbers = text.split(/\D+/).filter(Boolean);
  const iso = /^\d{4}-/.test(text);
  const order = iso ? (["year", "month", "day"] as Part[]) : dateShape().order;
  const given = numbers.length === 2 ? order.filter((p) => p !== "year") : order;
  if (numbers.length !== given.length) return null;
  const read = Object.fromEntries(given.map((p, i) => [p, numbers[i]!])) as Partial<Record<Part, string>>;
  if (read.year && read.year.length !== 2 && read.year.length !== 4) return null;
  const year = read.year ? Number(read.year) + (read.year.length === 2 ? 2000 : 0) : new Date().getFullYear();
  const [month, day] = [Number(read.month), Number(read.day)];
  const date = new Date(Date.UTC(year, month - 1, day));
  // 31.02. would otherwise become a day in March.
  if (date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day) return null;
  return date.toISOString().slice(0, 10);
}
