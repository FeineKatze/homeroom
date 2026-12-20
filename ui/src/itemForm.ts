import { i18n } from "./i18n/index.svelte";
// The fields of the add and edit form, and what they mean to the backend.

import type { When } from "./api";
import { datePlaceholder } from "./format";

/** What an item without a color of its own has. */
export const NO_COLOR = "#808080";

/** The reminder as the form shows it. */
export interface Reminder {
  choice: "" | "off" | "day" | "custom";
  /** The rest is only for a custom one. */
  days: string;
  mode: "at" | "before";
  time: string;
  /** How long before, in `unit`s. */
  amount: string;
  unit: "hours" | "minutes";
  /** Also at the start of something with a time. */
  atStart: boolean;
}

/** What a stored reminder ends in when it also rings at the start. */
const AND_AT_START = "+start";

/** How far ahead a reminder may be, so that every one due can be looked up. */
export const MAX_REMIND_DAYS = 60;
const DAY_MINUTES = 24 * 60;
/** "1 day before": the same clock time, or 08:00 for something without one. */
const dayBefore = (allDay: boolean) => (allDay ? "960" : String(DAY_MINUTES));

export function toReminder(setting: string | null, allDay = false): Reminder {
  const atStart = !!setting?.endsWith(AND_AT_START) && !allDay;
  const stored = setting?.endsWith(AND_AT_START) ? setting.slice(0, -AND_AT_START.length) : setting;
  return { ...toBase(stored, allDay), atStart };
}

function toBase(stored: string | null, allDay: boolean): Reminder {
  const custom: Reminder = {
    choice: "custom",
    days: "0",
    mode: "before",
    time: "18:00",
    amount: "1",
    unit: "hours",
    atStart: false,
  };
  if (!stored) return { ...custom, choice: "" };
  if (stored === "off") return { ...custom, choice: "off" };
  if (stored === dayBefore(allDay)) return { ...custom, choice: "day" };
  const at = /^d(\d+)@(\d\d:\d\d)$/.exec(stored);
  if (at) return { ...custom, mode: "at", days: at[1]!, time: at[2]! };
  const minutes = Math.max(0, Number(stored) || 0);
  const days = Math.floor(minutes / DAY_MINUTES);
  const rest = minutes - days * DAY_MINUTES;
  // Whole and half hours read as hours, except half of one.
  if (rest % 30 === 0 && rest !== 30) return { ...custom, days: String(days), amount: String(rest / 60) };
  return { ...custom, days: String(days), amount: String(rest), unit: "minutes" };
}

/** As the backend stores it; `null` if the custom values make no sense. */
export function fromReminder(reminder: Reminder, allDay: boolean): string | null {
  const base = fromBase(reminder, allDay);
  return base !== null && reminder.atStart && !allDay ? base + AND_AT_START : base;
}

function fromBase(reminder: Reminder, allDay: boolean): string | null {
  if (reminder.choice === "") return "";
  if (reminder.choice === "off") return "off";
  if (reminder.choice === "day") return dayBefore(allDay);
  const days = Number(reminder.days || 0);
  if (!Number.isInteger(days) || days < 0 || days > MAX_REMIND_DAYS) return null;
  // Hours or minutes before mean nothing where there is no time to count back from.
  if (reminder.mode === "at" || allDay) {
    const time = parseTime(reminder.time);
    return time ? `d${days}@${time}` : null;
  }
  const amount = Number(reminder.amount.replace(",", "."));
  const minutes = Math.round(reminder.unit === "hours" ? amount * 60 : amount);
  if (!reminder.amount.trim() || !(amount >= 0) || minutes > 48 * 60) return null;
  return String(days * DAY_MINUTES + minutes);
}

/** A colon put in while typing, once the hour is certain. */
export function addColon(typed: string): string {
  const text = typed.replace(/::+/g, ":");
  return /^([3-9]|[01]\d|2[0-3])$/.test(text) ? `${text}:` : text;
}

export interface Fields {
  title: string;
  /** `YYYY-MM-DD` or empty. */
  date: string;
  /** As typed. */
  time: string;
  endDate: string;
  endTime: string;
  description: string;
  color: string;
  preset: string | null;
  remind: Reminder;
  rrule: string;
}

export const emptyFields = (): Fields => ({
  title: "",
  date: "",
  time: "",
  endDate: "",
  endTime: "",
  description: "",
  color: NO_COLOR,
  preset: null,
  // New items start without a reminder; "standard" is still one of the choices.
  remind: toReminder("off"),
  rrule: "",
});

/** A timed value is edited in this device's zone. A date stays the same date. */
function split(when: When | null): [string, string] {
  if (!when) return ["", ""];
  const at = new Date(when.utc_ms);
  if (when.all_day) return [at.toLocaleDateString("sv", { timeZone: when.tz }), ""];
  return [at.toLocaleDateString("sv"), at.toLocaleTimeString("sv").slice(0, 5)];
}

export function fieldsOf(item: {
  title: string;
  when: When | null;
  end: When | null;
  description: string | null;
  color: string;
  preset: string | null;
  remind: string | null;
  rrule: string | null;
}): Fields {
  const [date, time] = split(item.when);
  const [endDate, endTime] = split(item.end);
  const { title, color, preset } = item;
  const [description, remind, rrule] = [item.description ?? "", toReminder(item.remind, !time), item.rrule ?? ""];
  return { title, date, time, endDate, endTime, color, preset, description, remind, rrule };
}

/** `HH:MM` from "8", "815", "8:15" or "8.15"; `null` if it is no time. */
export function parseTime(typed: string): string | null {
  const text = typed.trim().replace(/[:.]$/, "");
  if (!text) return "";
  const match = /^(\d{1,2})(?:[:.]?(\d{2}))?$/.exec(text);
  const [hour, minute] = [Number(match?.[1]), Number(match?.[2] ?? 0)];
  if (!match || hour > 23 || minute > 59) return null;
  return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
}

/** A date with an optional time, as the commands take it. Empty for neither. */
export function joinWhen(date: string, typed: string, what: string): string {
  if (date && !/^\d{4}-\d{2}-\d{2}$/.test(date)) throw new Error(i18n.t.form.badDate(what, datePlaceholder()));
  const time = parseTime(typed);
  if (time === null) throw new Error(i18n.t.form.badTime(what));
  if (time && !date) throw new Error(i18n.t.form.timeNeedsDate(what));
  return time ? `${date}T${time}` : date;
}

/** The menu entry for a rule: how often, without where it ends. */
export function ruleChoice(rule: string): string {
  const parts = rule.split(";").filter((p) => !p.startsWith("UNTIL=") && !p.startsWith("COUNT="));
  return parts.join(";");
}

/** `date` moved by as many days as lie between `from` and `to`. */
export function shiftDate(date: string, from: string, to: string): string {
  if (!date || !from || !to) return date;
  const moved = Date.parse(date) + Date.parse(to) - Date.parse(from);
  return new Date(moved).toISOString().slice(0, 10);
}

export const timeZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
