// A made-up WebUntis week, in the shape the backend sends: periods down the
// side, a few subjects with colors, one cancelled and one changed lesson, and
// a double period (already merged, as the backend does).

import type {
  Colors,
  Day,
  Lesson,
  LessonStatus,
  Named,
  TimeUnit,
  WeekTable,
} from "..";
import { addDays } from "./time";

const GRID: TimeUnit[] = [
  { name: "1", start: "08:00", end: "08:45" },
  { name: "2", start: "08:50", end: "09:35" },
  { name: "3", start: "09:45", end: "10:30" },
  { name: "4", start: "10:35", end: "11:20" },
  { name: "5", start: "11:30", end: "12:15" },
  { name: "6", start: "12:20", end: "13:05" },
  { name: "7", start: "13:45", end: "14:30" },
  { name: "8", start: "14:35", end: "15:20" },
];

const SUBJECTS: Record<string, { name: Named; colors: Colors }> = {
  physics: {
    name: { id: 15, name: "1ph1", long_name: "Physik Q11" },
    colors: { back: "804040", fore: "ffffff" },
  },
  math: {
    name: { id: 16, name: "1m1", long_name: "Mathematik Q11" },
    colors: { back: "ffff00", fore: "000000" },
  },
  french: {
    name: { id: 17, name: "1f1", long_name: "Französisch Q11" },
    colors: { back: "ff8000", fore: "000000" },
  },
  history: {
    name: { id: 18, name: "1g2", long_name: "Geschichte Q11" },
    colors: { back: "80ff80", fore: "000000" },
  },
  english: {
    name: { id: 19, name: "1e1", long_name: "Englisch Q11" },
    colors: { back: "0000ff", fore: "ffffff" },
  },
};

const TEACHERS: Record<string, Named> = {
  physics: { id: 87, name: "Al", long_name: "Albers" },
  math: { id: 41, name: "Br", long_name: "Brandt" },
  french: { id: 52, name: "Dn", long_name: "Dorn" },
  history: { id: 63, name: "Fk", long_name: "Falk" },
  english: { id: 71, name: "Gs", long_name: "Gerber" },
};

/** [first period, last period, subject, room, status, substitution text]. */
type Plan = [
  number,
  number,
  keyof typeof SUBJECTS,
  string,
  LessonStatus?,
  string?,
];
const PLAN: Plan[][] = [
  [
    [1, 2, "physics", "D103"],
    [3, 3, "math", "C204"],
    [5, 5, "history", "C101"],
  ],
  [
    [1, 1, "english", "C105"],
    [2, 2, "math", "C204", "cancelled"],
    [3, 4, "french", "C110"],
    [7, 8, "history", "C101"],
  ],
  [
    [2, 3, "math", "C204"],
    [2, 3, "french", "C110", "cancelled"],
    [4, 4, "physics", "D103", "irregular", "Room changed"],
    [5, 6, "english", "C105"],
  ],
  [
    [1, 2, "french", "C110"],
    [3, 3, "physics", "D103"],
    [5, 5, "math", "C204"],
    [7, 7, "english", "C105"],
  ],
  [
    [1, 1, "history", "C101"],
    [2, 3, "physics", "D103"],
    [4, 4, "english", "C105"],
  ],
];

function lesson([
  from,
  to,
  subject,
  room,
  status = "regular",
  substitution = "",
]: Plan): Lesson {
  const s = SUBJECTS[subject]!;
  return {
    start: GRID[from - 1]!.start,
    end: GRID[to - 1]!.end,
    subjects: [s.name],
    teachers: [TEACHERS[subject]!],
    rooms: [
      {
        id: room.charCodeAt(0) * 100 + Number(room.slice(1)),
        name: room,
        long_name: room,
      },
    ],
    classes: [{ id: 1171, name: "11 X", long_name: "11 X" }],
    text: "",
    substitution,
    activity: "",
    status,
    colors: s.colors,
  };
}

/** The Monday on or before `day` (`YYYY-MM-DD`). */
export function mondayOf(day: string): string {
  const [y, m, d] = day.split("-").map(Number) as [number, number, number];
  const date = new Date(y, m - 1, d);
  return addDays(date, -((date.getDay() + 6) % 7)).toLocaleDateString("sv");
}

export function week(day: string): WeekTable {
  const monday = mondayOf(day);
  const [y, m, d] = monday.split("-").map(Number) as [number, number, number];
  const days: Day[] = PLAN.map((lessons, i) => ({
    date: new Date(y, m - 1, d + i).toLocaleDateString("sv"),
    lessons: lessons.map(lesson),
  }));
  return {
    week_start: monday,
    days,
    grid: GRID,
    status_colors: {
      cancelled: { back: "b1b3b4", fore: "000000" },
      irregular: { back: "a781b5", fore: "000000" },
    },
    fetched_at: Date.now(),
  };
}
