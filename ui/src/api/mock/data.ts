// Fake school data, dated around today so that it never goes stale.

import type { ColorPreset, PeerStatus, When } from "..";
import { addDays, dateKey, when } from "./time";

export interface Exception {
  cancelled?: boolean;
  start?: When;
  /** `null`: this date has no end. */
  end?: When | null;
  title?: string;
  color?: string;
  preset?: string | null;
  description?: string;
}

export interface Task {
  remind: string | null;
  id: string;
  title: string;
  due: When | null;
  rrule: string | null;
  done: boolean;
  doneDates: Set<string>;
  exceptions: Map<string, Exception>;
  color: string;
  preset: string | null;
  description: string | null;
}

export interface CalendarEvent {
  remind: string | null;
  id: string;
  title: string;
  start: When;
  end: When | null;
  rrule: string | null;
  exceptions: Map<string, Exception>;
  color: string;
  preset: string | null;
  description: string | null;
}

export const DEFAULT_COLOR = "#808080";

const MATHS = "preset000000000a";
const GERMAN = "preset000000000b";

/** One of them has no name, which is allowed. */
export function presets(): ColorPreset[] {
  return [
    { id: MATHS, name: "Maths", color: "#3b82f6", created_at: 1 },
    { id: GERMAN, name: "German", color: "#ef4444", created_at: 2 },
    { id: "preset000000000c", name: null, color: "#22c55e", created_at: 3 },
  ];
}

let counter = 0;
export const newId = () => (++counter).toString(16).padStart(16, "0");

export function newTask(title: string, due: When | null, rrule: string | null = null, done = false): Task {
  return {
    id: newId(),
    title,
    due,
    rrule,
    done,
    remind: null,
    color: DEFAULT_COLOR,
    preset: null,
    description: null,
    doneDates: new Set(),
    exceptions: new Map(),
  };
}

export function newEvent(
  title: string,
  start: When,
  end: When | null = null,
  rrule: string | null = null,
): CalendarEvent {
  return { id: newId(), title, start, end, rrule, remind: null, color: DEFAULT_COLOR, preset: null, description: null, exceptions: new Map() };
}

export function tasks(today: Date): Task[] {
  const due = (days: number, time?: string) => when(addDays(today, days), time);
  const list = [
    // [title, days from today or null, time, done]
    ["Maths: exercises 4–9, page 112", 1],
    ["German essay: Die Verwandlung", 4, "23:59"],
    ["Physics lab report", 6],
    ["English: learn irregular verbs", 2],
    ["History presentation slides", 9],
    ["Return the library books", -2],
    ["Biology: label the cell diagram", -1],
    ["Sign the excursion form", 0],
    ["Chemistry: balance equations worksheet", 3],
    ["Buy a new geometry set", null],
    ["Art portfolio: two more sketches", 12],
    ["Geography map quiz revision", 5, "08:00"],
    ["Email Ms Gerber about the retake", 0, "16:00"],
    ["Computer science: finish the sorting task", 8],
    ["Ask about the group project", null],
    ["French: chapter 7 vocabulary", -4, undefined, true],
    ["Maths: correct last test", -6, undefined, true],
    ["Print the bus pass application", -3, undefined, true],
    ["Music: practise the second movement", 7],
    ["Read chapters 3 and 4", 10],
    ["Sports kit for Thursday", 2],
    ["Economics: find a newspaper article", 11],
    ["Prepare questions for parents' evening", 15],
    ["Pay the class trip deposit", -1, undefined, true],
    ["A very long task title that has to wrap somewhere, about collecting and sorting all the notes from the whole term before the exams start", 20],
    ["Return the calculator to Jonas", null, undefined, true],
    ["Exam registration deadline", 18, "12:00"],
  ] as const;
  const result = list.map(([title, days, time, done]) =>
    newTask(title, days === null ? null : due(days, time), null, done ?? false),
  );

  const vocabulary = newTask("Vocabulary: 20 words", due(-3), "FREQ=DAILY");
  vocabulary.doneDates.add(dateKey(addDays(today, -3)));
  const reading = newTask("Reading log", due(-14), "FREQ=WEEKLY");
  const fees = newTask("Pay the lunch account", due(5), "FREQ=MONTHLY");
  Object.assign(result[0]!, { color: "#3b82f6", preset: MATHS, description: "Show the working, not only the answers." });
  Object.assign(result[1]!, { color: "#ef4444", preset: GERMAN, description: "At least 800 words.\nQuote from two chapters." });
  return [...result, vocabulary, reading, fees];
}

export function events(today: Date): CalendarEvent[] {
  // Timetable weeks start on Monday, two weeks of them already under way.
  const monday = addDays(today, -((today.getDay() + 6) % 7) - 7);
  const at = (weekday: number, time?: string) => when(addDays(monday, weekday), time);
  const lesson = (title: string, weekday: number, from: string, to: string) =>
    newEvent(title, at(weekday, from), at(weekday, to), "FREQ=WEEKLY");

  const maths = lesson("Maths · room 204", 0, "08:00", "09:30");
  Object.assign(maths, { color: "#3b82f6", preset: MATHS, description: "Bring the calculator." });
  const physics = lesson("Physics · lab 2", 1, "10:00", "11:30");
  const english = lesson("English · room 117", 2, "08:00", "09:30");
  const sport = lesson("Sport · gym", 3, "14:00", "15:30");
  const history = lesson("History · room 009", 4, "11:45", "13:15");

  // Exceptions on coming lessons, so that they show whatever day it is:
  // one cancelled, one moved, one renamed.
  const coming = (weekday: number, weeks = 0) => {
    let day = addDays(monday, weekday);
    while (day <= today) day = addDays(day, 7);
    return addDays(day, weeks * 7);
  };
  maths.exceptions.set(dateKey(coming(0, 1)), { cancelled: true });
  physics.exceptions.set(dateKey(coming(1)), { start: when(addDays(coming(1), 1), "14:00") });
  english.exceptions.set(dateKey(coming(2)), { title: "English · library (teacher away)" });

  const single = (title: string, day: number, from?: string, to?: string) =>
    newEvent(title, when(addDays(today, day), from), to ? when(addDays(today, day), to) : null);

  return [
    maths,
    physics,
    english,
    sport,
    history,
    newEvent("Chess club", at(2, "16:00"), at(2, "17:00"), "FREQ=WEEKLY"),
    single("Dentist", 2, "15:30", "16:15"),
    single("Maths exam", 9, "09:00", "11:00"),
    single("Parents' evening", 15, "18:00", "20:00"),
    single("Class photo", -5, "10:00"),
    single("Sam's birthday", 6),
    newEvent("Ski trip", when(addDays(today, 16)), when(addDays(today, 20))),
  ];
}

export function revokedPeer(id: string, name: string, at: number, by: string): PeerStatus {
  return {
    id,
    name,
    online: false,
    path: null,
    addr: null,
    synced: false,
    newer_format: false,
    last_sync: null,
    addresses: [],
    manual_addresses: [],
    revoked: { id, name, revoked_at: at, revoked_by: by, this_device: false },
  };
}

export function peers(now: number): PeerStatus[] {
  return [
    {
      id: "phone0000000000a",
      name: "Pixel phone",
      online: true,
      path: "lan",
      addr: "192.168.1.23:47600",
      synced: true,
      newer_format: false,
      last_sync: now - 12_000,
      addresses: [
        { addr: "192.168.1.23:47600", tailnet: false },
        { addr: "100.64.0.23:47600", tailnet: true },
      ],
      manual_addresses: [],
      revoked: null,
    },
    {
      id: "laptop000000000b",
      name: "School laptop",
      online: true,
      path: "tailnet",
      addr: "100.64.0.7:47600",
      synced: true,
      newer_format: false,
      last_sync: now - 4 * 60_000,
      addresses: [{ addr: "100.64.0.7:47600", tailnet: true }],
      manual_addresses: [],
      revoked: null,
    },
    {
      id: "tablet000000000c",
      name: "Old tablet",
      online: false,
      path: null,
      addr: null,
      synced: false,
      newer_format: false,
      last_sync: now - 3 * 86_400_000,
      addresses: [{ addr: "192.168.1.40:47600", tailnet: false }],
      manual_addresses: ["tablet.home.lan"],
      revoked: null,
    },
    revokedPeer("lostphone000000d", "Lost phone", now - 6 * 86_400_000, "phone0000000000a"),
  ];
}

export interface Note {
  id: string;
  name: string | null;
  color: string;
  preset: string | null;
  created_at: number;
  updated_at: number;
  deleted_at: number | null;
  text: string;
  /** Counts the changes; what a version names. */
  revision: number;
  /** Text added by "another device", and at which revision. */
  remote: { revision: number; line: string }[];
}

export function newNote(text: string, name: string | null = null, created = Date.now()): Note {
  return {
    id: newId(),
    name,
    color: DEFAULT_COLOR,
    preset: null,
    created_at: created,
    updated_at: created,
    deleted_at: null,
    text,
    revision: 1,
    remote: [],
  };
}

export function notes(now: number): Note[] {
  const hour = 3_600_000;
  const list = [
    newNote("Calculator, gym shoes, signed form\n", "Pack for Friday", now - 72 * hour),
    newNote("Ideas for the history talk\n\n- the printing press\n- who could read at all?\n", null, now - 48 * hour),
    newNote("Locker code is with Jonas\n", null, now - 5 * hour),
    newNote("Old timetable\n", null, now - 200 * hour),
  ];
  Object.assign(list[0]!, { color: "#3b82f6", preset: "preset000000000a" });
  Object.assign(list[3]!, { deleted_at: now - 24 * hour });
  return list;
}
