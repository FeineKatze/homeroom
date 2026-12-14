import { i18n } from "./i18n/index.svelte";
// The fields of the add and edit form, and what they mean to the backend.

import type { When } from "./api";
import { datePlaceholder } from "./format";

/** What an item without a color of its own has. */
export const NO_COLOR = "#808080";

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
  /** As the backend stores it; empty for the standard time. */
  remind: string;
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
  remind: "",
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
  const [description, remind, rrule] = [item.description ?? "", item.remind ?? "", item.rrule ?? ""];
  return { title, date, time, endDate, endTime, color, preset, description, remind, rrule };
}

/** `HH:MM` from "8", "815", "8:15" or "8.15"; `null` if it is no time. */
export function parseTime(typed: string): string | null {
  const text = typed.trim();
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

/** The choices besides the standard time and none, in minutes before the
    start. An all-day event starts at midnight. */
export const reminderChoices = (allDay: boolean): string[] => (allDay ? ["960"] : ["0", "5", "30", "60", "1440"]);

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
