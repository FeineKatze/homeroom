// A stand-in for the core's reading of calendar files: titles and start times of
// events only. The real rules are in core/src/ics.rs.

import { addDays, appError, dateKey, parseWhen } from "./time";
import type { PreviewEntry } from "../index";

export interface Found extends PreviewEntry {
  uid: string;
}

/** What a link gives. */
function sample(): Found[] {
  const entry = (title: string, days: number): Found => {
    const start = parseWhen(dateKey(addDays(new Date(), days)));
    const past = days < 0;
    return { uid: title, kind: "event", title, start, end: null, repeats: false, alarm: false, past, known: false };
  };
  return [entry("Autumn holidays", -40), entry("Sports day", 9), entry("Winter holidays", 30)];
}

/** What the calendar calls itself. */
export function calendarName(source: string): string {
  const named = /^X-WR-CALNAME:(.*?)\r?$/m.exec(source)?.[1];
  return named || (source.startsWith("BEGIN:") ? "Imported calendar" : "School holidays");
}

export function readCalendar(source: string): Found[] {
  if (/^(https|webcals?):\/\/\S+$/i.test(source.trim())) return sample();
  if (!source.trim().startsWith("BEGIN:VCALENDAR")) throw appError("not_a_calendar", "this is not a calendar (.ics)");
  return [...source.matchAll(/BEGIN:VEVENT([\s\S]*?)END:VEVENT/g)].flatMap(([, body]) => {
    const value = (name: string) => new RegExp(`^${name}[^:\r\n]*:(.*?)\r?$`, "m").exec(body!)?.[1];
    const title = value("SUMMARY");
    const date = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d))?/.exec(value("DTSTART") ?? "");
    if (!title || !date) return [];
    const [, y, m, d, hours, minutes] = date;
    const start = parseWhen(`${y}-${m}-${d}${hours ? `T${hours}:${minutes}` : ""}`);
    const past = start.utc_ms < parseWhen(dateKey(new Date())).utc_ms;
    const uid = value("UID") ?? `${title} ${start.utc_ms}`;
    const [repeats, alarm] = [value("RRULE") !== undefined, body!.includes("BEGIN:VALARM")];
    return [{ uid, kind: "event" as const, title, start, end: null, repeats, alarm, past, known: false }];
  });
}
