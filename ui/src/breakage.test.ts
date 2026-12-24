// Tests from docs/testing/break-list.md: how apps like this one break. The number
// in front of each name is its line there. A test that shows a real failure
// stays, as `test.fails` with the reason, and is described in
// docs/testing/findings.md. When it is fixed, `test.fails` itself fails: make it
// a normal `test` then.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeAll, expect, test, vi } from "vitest";

vi.mock("./platform/back", () => ({ onBack: vi.fn(() => () => {}) }));

import { api, type Item } from "./api";
import { controls } from "./api/mock";
import App from "./App.svelte";
import { entry, isoDay, layoutWeek, monthWeeks, type Entry } from "./calendar";
import { moveCursor } from "./cursor";
import { readDate, showDate } from "./format";
import { chooseDateFormat } from "./i18n/index.svelte";
import { fromReminder, parseTime, shiftDate, toReminder } from "./itemForm";
import { layout } from "./layout.svelte";
import { remindAt } from "./reminders";
import { placeDay, weekNumber } from "./untisWeek";

const BERLIN = "Europe/Berlin";
// The clock changes are the point of some of these.
const { process } = globalThis as unknown as { process: { env: Record<string, string> } };
beforeAll(() => void (process.env.TZ = BERLIN));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  controls.reset();
  controls.latency(80);
});

/** Random numbers that are the same on every run. */
function random(seed: number) {
  let state = seed;
  return (below: number) => {
    state = (state * 1103515245 + 12345) % 2147483648;
    return Math.floor((state / 2147483648) * below);
  };
}

const two = (n: number) => String(n).padStart(2, "0");
const local = (ms: number) => new Date(ms).toLocaleString("sv").slice(0, 16).replace(" ", "T");
const start = (text: string) => {
  const all_day = text.length === 10;
  return { utc_ms: new Date(all_day ? `${text}T00:00` : text).getTime(), tz: BERLIN, all_day };
};
const rings = (when: string, remind: string | null) => local(remindAt(start(when), remind)!);

// --- reminders: the same table as core/src/breakage/reminding.rs -------------

test("D19 when reminders ring", () => {
  for (const [when, remind, expected] of [
    ["2027-02-10T10:00", null, "2027-02-10T09:45"],
    ["2027-02-10", null, "2027-02-10T08:00"],
    ["2027-02-10T10:00", "0", "2027-02-10T10:00"],
    ["2027-02-10T10:00", "1440", "2027-02-09T10:00"],
    ["2027-02-10", "960", "2027-02-09T08:00"],
    ["2027-02-10", "d0@18:00", "2027-02-10T18:00"],
    ["2027-02-10T10:00", "d3@07:30", "2027-02-07T07:30"],
    ["2027-03-29", "d1@18:00", "2027-03-28T18:00"],
    ["2027-02-10T10:00", "60+start", "2027-02-10T09:00"],
  ] as const) {
    expect(rings(when, remind), `${when} ${remind}`).toBe(expected);
  }
});

// Known failure: 8 hours after midnight is 9:00 or 7:00 on these days.
test.fails("D13 whole days ring at 8, also when the clock changes", () => {
  expect([rings("2027-03-28", null), rings("2027-10-31", null)]).toEqual(["2027-03-28T08:00", "2027-10-31T08:00"]);
});

// Known failure: 1440 minutes are not a day when the clock changes.
test.fails("D14 a day before is the same time of day, also when the clock changes", () => {
  expect(rings("2027-03-28T10:00", "1440")).toBe("2027-03-27T10:00");
});

// --- the form's fields --------------------------------------------------------

test("E4 dates are read back as they are shown, in every format", () => {
  const next = random(4);
  for (const format of ["DD.MM.YYYY", "DD/MM/YYYY", "MM/DD/YYYY", "YYYY-MM-DD"] as const) {
    chooseDateFormat(format);
    for (let i = 0; i < 300; i++) {
      const iso = new Date(Date.UTC(1990 + next(90), next(12), 1 + next(31))).toISOString().slice(0, 10);
      expect(readDate(showDate(iso)), `${format} ${iso}`).toBe(iso);
    }
  }
  chooseDateFormat("DD.MM.YYYY");
  expect(["31.02.2027", "29.02.2027", "0.1.2027", "1.13.2027", "1.1.027", "1.1.1.2027"].map(readDate)).toEqual(
    Array(6).fill(null),
  );
  expect(["29.2.2028", "1.3.27", " 01.03.2027 "].map(readDate)).toEqual(["2028-02-29", "2027-03-01", "2027-03-01"]);
  chooseDateFormat("system");
});

test("E4 every time of day is read back", () => {
  for (let h = 0; h < 24; h++)
    for (let m = 0; m < 60; m++) {
      const time = `${two(h)}:${two(m)}`;
      expect([parseTime(time), parseTime(`${h}.${two(m)}`)]).toEqual([time, time]);
    }
});

test("E4 any reminder the form can give comes back the same", () => {
  const next = random(44);
  for (let i = 0; i < 3000; i++) {
    const allDay = next(2) === 0;
    const reminder = {
      ...toReminder(null),
      choice: "custom" as const,
      days: String(next(59)),
      mode: next(2) ? ("at" as const) : ("before" as const),
      time: `${two(next(24))}:${two(next(60))}`,
      amount: String(next(48)),
      unit: next(2) ? ("hours" as const) : ("minutes" as const),
      atStart: next(2) === 0,
    };
    const stored = fromReminder(reminder, allDay)!;
    expect(fromReminder(toReminder(stored, allDay), allDay), stored).toBe(stored);
  }
});

/** As Google and Apple write them for whole days: 9:00 the day before, and on it. */
// Known failure: the form shows 18:00 for any count of minutes.
test.fails("E7 an imported alarm of a whole day is shown at the time it rings", () => {
  for (const [stored, expected] of [
    ["900", "2027-02-09T09:00"],
    ["-540", "2027-02-10T09:00"],
    ["10080", "2027-02-03T00:00"],
  ] as const) {
    expect(rings("2027-02-10", stored)).toBe(expected);
    const shown = fromReminder(toReminder(stored, true), true);
    expect(rings("2027-02-10", shown), stored).toBe(expected);
  }
});

/** An imported alarm may be up to a year ahead, the form knows 60 days. */
// Known failure: the form takes 60 days at most and then refuses to save.
test.fails("E6 an entry with an imported alarm far ahead can be edited", async () => {
  const id = await api.commands.addTask("Exam", `${today()}T23:59`, null, BERLIN, null, null, null);
  await api.commands.setReminder(id, String(90 * 1440));
  render(App);
  const list = within(await screen.findByRole("region", { name: "Tasks" }));
  await fireEvent.click((await list.findAllByRole("button", { name: /^Exam/ }))[0]!);
  const form = within(await screen.findByRole("form", { name: "Edit task" }));
  const title = form.getByRole("textbox", { name: "Title" }) as HTMLInputElement;
  await waitFor(() => expect(title.value).toBe("Exam"));
  await fireEvent.input(title, { target: { value: "Exam 2" } });
  await fireEvent.click(form.getByRole("button", { name: "Save" }));
  await waitFor(async () => expect((await api.commands.getItem(id)).title).toBe("Exam 2"));
});

test("an end moves along with its start, also over a clock change", () => {
  expect(shiftDate("2027-03-29", "2027-03-27", "2027-10-30")).toBe("2027-11-01");
});

// --- the calendar and the timetable -------------------------------------------

test("a month has every day once, whichever day the week starts on", () => {
  for (let m = 0; m < 48; m++) {
    for (const first of [0, 1, 6] as const) {
      const days = monthWeeks(new Date(2026, m, 1), first).flat().map(isoDay);
      expect(new Set(days).size).toBe(days.length);
      expect(new Date(`${days[0]}T00:00`).getDay()).toBe(first);
      expect(days).toContain(isoDay(new Date(2026, m + 1, 0)));
    }
  }
});

test("random entries never cover each other in a week, and none is missing", () => {
  const next = random(9);
  for (let round = 0; round < 200; round++) {
    const entries: Entry[] = [];
    for (let i = 0; i < 12; i++) {
      const day = (n: number) => isoDay(new Date(2027, 2, 20 + n));
      const from = next(16);
      const whole = next(2) === 0;
      const at = (n: number, hour: number) => start(whole ? day(n) : `${day(n)}T${two(hour)}:00`);
      const item = { title: `e${i}`, id: `${i}`, when: at(from, 8), end: next(2) ? at(from + next(6), 9) : null };
      entries.push(entry("event", item as Item)!);
    }
    const week = Array.from({ length: 7 }, (_, i) => new Date(2027, 2, 22 + i));
    const segments = layoutWeek(week, entries);
    const cells = segments.flatMap((s) => Array.from({ length: s.span }, (_, i) => `${s.lane}/${s.column + i}`));
    expect(new Set(cells).size).toBe(cells.length);
    const [monday, sunday] = [isoDay(week[0]!), isoDay(week[6]!)];
    expect(segments.length).toBe(entries.filter((e) => e.from <= sunday && e.to >= monday).length);
  }
});

test("every lesson is placed or folded, whatever its times are", () => {
  const next = random(12);
  const grid = Array.from({ length: 8 }, (_, i) => ({ name: `${i + 1}`, start: `${two(8 + i)}:00`, end: `${two(8 + i)}:45` }));
  for (let round = 0; round < 300; round++) {
    const lessons = Array.from({ length: next(9) }, () => {
      const from = 6 + next(13);
      return {
        start: `${two(from)}:${two(next(60))}`,
        end: `${two(from + next(4))}:${two(next(60))}`,
        status: next(3) ? "normal" : "cancelled",
      };
    });
    const { placed, folded } = placeDay(lessons as never, grid, 1 + next(3), next(2) === 0);
    expect(placed.length + folded.flatMap((f) => f.lessons).length).toBe(lessons.length);
    for (const p of placed) expect(p.row >= 0 && p.rows > 0 && p.row + p.rows <= 8 && p.lane < p.lanes).toBe(true);
  }
});

test("the number of the week around the new year", () => {
  expect(["2026-12-28", "2027-01-04", "2024-12-30", "2020-12-28"].map(weekNumber)).toEqual([53, 1, 1, 53]);
});

test("the cursor stays inside the text whatever arrives", () => {
  const next = random(3);
  const text = () => Array.from({ length: next(12) }, () => "ab \n"[next(4)]).join("");
  for (let i = 0; i < 3000; i++) {
    const [before, after] = [text(), text()];
    for (let at = 0; at <= before.length; at++) {
      const moved = moveCursor(before, after, at);
      expect(moved >= 0 && moved <= after.length, JSON.stringify([before, after, at])).toBe(true);
    }
  }
});

// --- the forms, with a slow or failing backend ----------------------------------

const today = () => isoDay(new Date());

async function addForm() {
  render(App);
  const form = within(await screen.findByRole("form", { name: "Add task" }));
  const set = (label: string, value: string) => fireEvent.input(form.getByLabelText(label), { target: { value } });
  const add = () => fireEvent.click(form.getByRole("button", { name: "Add" }));
  const title = () => (form.getByRole("textbox", { name: "Title" }) as HTMLInputElement).value;
  return { form, set, add, title };
}

const called = async (title: string) =>
  (await api.commands.listTasks(today(), null, null, "all", 0, 500)).items.filter((i) => i.title === title).length;

// Known failure: Add stays usable while the backend works.
test.fails("A25 pressing Add twice quickly adds one task", async () => {
  const { set, add, title } = await addForm();
  await set("Title", "Atlas");
  void add();
  void add();
  await waitFor(() => expect(title()).toBe(""));
  await new Promise((done) => setTimeout(done, 400));
  expect(await called("Atlas")).toBe(1);
});

// Known failure: the task is there, but the form says it failed.
test.fails("A24 a second try after an error does not add the task again", async () => {
  const { form, set, add, title } = await addForm();
  await set("Title", "Atlas");
  await set("Due date", today());
  await fireEvent.change(form.getByRole("combobox", { name: "Reminder" }), { target: { value: "day" } });
  // The task is added, but its reminder cannot be set.
  controls.failNext("setReminder", "storage");
  await add();
  await screen.findByRole("alert");
  await add();
  await waitFor(() => expect(title()).toBe(""));
  expect(await called("Atlas")).toBe(1);
});

test("E3 editing the title of a series that ends does not change its rule", async () => {
  const id = await api.commands.addTask("Course", today(), "FREQ=DAILY;COUNT=3", BERLIN, null, null, null);
  render(App);
  const list = within(await screen.findByRole("region", { name: "Tasks" }));
  await fireEvent.click((await list.findAllByRole("button", { name: /^Course/ }))[0]!);
  await fireEvent.click(await screen.findByRole("button", { name: "All dates" }));
  const form = within(await screen.findByRole("form", { name: "Edit task" }));
  const title = form.getByRole("textbox", { name: "Title" }) as HTMLInputElement;
  await waitFor(() => expect(title.value).toBe("Course"));
  await fireEvent.input(title, { target: { value: "Course 2" } });
  await fireEvent.click(form.getByRole("button", { name: "Save" }));
  await waitFor(async () => expect((await api.commands.getItem(id)).title).toBe("Course 2"));
  expect((await api.commands.getItem(id)).rrule).toBe("FREQ=DAILY;COUNT=3");
});

/** Three times becomes for ever, and the form shows neither. */
// Known failure: the end is dropped without a word.
test.fails("E3 changing how often a series repeats keeps its end or says that it goes", async () => {
  const id = await api.commands.addTask("Course", today(), "FREQ=WEEKLY;UNTIL=20991231", BERLIN, null, null, null);
  render(App);
  const list = within(await screen.findByRole("region", { name: "Tasks" }));
  await fireEvent.click((await list.findAllByRole("button", { name: /^Course/ }))[0]!);
  await fireEvent.click(await screen.findByRole("button", { name: "All dates" }));
  const form = within(await screen.findByRole("form", { name: "Edit task" }));
  await waitFor(() => expect((form.getByRole("textbox", { name: "Title" }) as HTMLInputElement).value).toBe("Course"));
  await fireEvent.change(form.getByRole("combobox", { name: "Repeat" }), { target: { value: "FREQ=DAILY" } });
  await fireEvent.click(form.getByRole("button", { name: "Save" }));
  await waitFor(async () => expect((await api.commands.getItem(id)).rrule).toContain("DAILY"));
  expect((await api.commands.getItem(id)).rrule).toContain("UNTIL");
});

// --- notes --------------------------------------------------------------------

async function openNote(title: RegExp) {
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Notes" }));
  const pane = within(screen.getByRole("tabpanel", { name: "Notes" }));
  await fireEvent.click(await pane.findByRole("button", { name: title }));
  const area = (await pane.findByRole("textbox", { name: "Note text" })) as HTMLTextAreaElement;
  await waitFor(() => expect(area.disabled).toBe(false));
  const type = (value: string) => fireEvent.input(area, { target: { value } });
  return { pane, area, type };
}

const noteText = async () => {
  const note = (await api.commands.listNotes(false)).find((n) => n.name === "Pack for Friday")!;
  return (await api.commands.getNote(note.id)).text;
};

// Known failure: see A26.
test.fails("A19 the last words are kept when a note is left at once", async () => {
  const { pane, area, type } = await openNote(/Pack for Friday/);
  await type(`${area.value}last words`);
  await fireEvent.click(pane.getByRole("button", { name: /Locker code/ }));
  await waitFor(async () => expect(await noteText()).toContain("last words"));
});

/** All notes: name or nothing, and text. */
const allNotes = async () => {
  const list = await api.commands.listNotes(false);
  return Promise.all(list.map(async (n) => (await api.commands.getNote(n.id)).text));
};

// Known failure: the editor asks for the id of the note chosen next.
test.fails("A26 leaving a note at once does not write its text into the next one", async () => {
  const { pane, area, type } = await openNote(/Pack for Friday/);
  await type(`${area.value}last words`);
  await fireEvent.click(pane.getByRole("button", { name: /Locker code/ }));
  await new Promise((done) => setTimeout(done, 700));
  expect(await allNotes()).toContain("Locker code is with Jonas\n");
});

/** As with a mouse: the text field loses the focus first, which saves; but the
    save before that is still under way. */
// Known failure: as above.
test.fails("A26 nor while an earlier save is still under way", async () => {
  const { pane, area, type } = await openNote(/Pack for Friday/);
  const pack = (await api.commands.listNotes(false)).find((n) => n.name === "Pack for Friday")!.id;
  const saves = vi.spyOn(api.commands, "saveNote");
  controls.latency(200);
  await type(`${area.value}first words`);
  await fireEvent.blur(area);
  await type(`${area.value}, last words`);
  await fireEvent.blur(area);
  await fireEvent.click(pane.getByRole("button", { name: /Locker code/ }));
  await new Promise((done) => setTimeout(done, 1500));
  // The stand-in refuses the wrong one by luck; the core takes it (A26 there).
  expect(saves.mock.calls.map(([id]) => id)).toEqual(saves.mock.calls.map(() => pack));
});

/** The usual case with a mouse: nothing else is being saved. */
test("A19 the last words are kept when the text field loses the focus first", async () => {
  const { pane, area, type } = await openNote(/Pack for Friday/);
  await type(`${area.value}last words`);
  await fireEvent.blur(area);
  await fireEvent.click(pane.getByRole("button", { name: /Locker code/ }));
  await waitFor(async () => expect(await noteText()).toContain("last words"));
  expect(await allNotes()).toContain("Locker code is with Jonas\n");
});

// Known failure: there is no note any more whose id could be read.
test.fails("A19 on a phone the last words are kept when going back at once", async () => {
  layout.phone = true;
  try {
    const { pane, area, type } = await openNote(/Pack for Friday/);
    await type(`${area.value}last words`);
    await fireEvent.click(pane.getByRole("button", { name: "Back" }));
    await waitFor(async () => expect(await noteText()).toContain("last words"));
  } finally {
    layout.phone = false;
  }
});

test("A19 the last words are kept when the app is put away", async () => {
  const { area, type } = await openNote(/Pack for Friday/);
  await type(`${area.value}last words`);
  vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
  document.dispatchEvent(new Event("visibilitychange"));
  await waitFor(async () => expect(await noteText()).toContain("last words"), { timeout: 600 });
});

test("A19 typing during a slow save loses nothing", async () => {
  const { area, type } = await openNote(/Pack for Friday/);
  controls.latency(150);
  const before = area.value;
  for (const word of ["one", "one two", "one two three"]) {
    await type(before + word);
    await fireEvent.blur(area);
    await new Promise((done) => setTimeout(done, 60));
  }
  await waitFor(async () => expect(await noteText()).toBe(`${before}one two three`), { timeout: 3000 });
  expect(area.value).toBe(`${before}one two three`);
});

// Known failure: only typing again or leaving the field tries again.
test.fails("A19 a save that failed is tried again by itself", async () => {
  const { area, type } = await openNote(/Pack for Friday/);
  controls.failNext("saveNote", "storage");
  await type(`${area.value}last words`);
  await screen.findByText(/not saved/i, undefined, { timeout: 3000 });
  await waitFor(async () => expect(await noteText()).toContain("last words"), { timeout: 3500 });
}, 10_000);

// Known failure: the message was in the editor, which is gone.
test.fails("A19 leaving a note whose save fails says so", async () => {
  const { pane, area, type } = await openNote(/Pack for Friday/);
  controls.failNext("saveNote", "storage");
  await type(`${area.value}last words`);
  await fireEvent.click(pane.getByRole("button", { name: /Locker code/ }));
  await new Promise((done) => setTimeout(done, 600));
  const kept = (await noteText()).includes("last words");
  expect(kept || screen.queryAllByRole("alert").length > 0).toBe(true);
});

// --- time going by --------------------------------------------------------------

test("D18 the lists follow the date after midnight", async () => {
  vi.useFakeTimers({ now: new Date("2027-03-01T23:59:30"), shouldAdvanceTime: true });
  try {
    const asked = vi.spyOn(api.commands, "listEvents");
    render(App);
    await screen.findByRole("region", { name: "Events" });
    await waitFor(() => expect(asked).toHaveBeenCalled());
    asked.mockClear();
    await vi.advanceTimersByTimeAsync(61_000);
    await waitFor(() => expect(asked.mock.calls.some((c) => c[0] === "2027-03-02")).toBe(true));
  } finally {
    vi.useRealTimers();
  }
});

test("E2 more entries than fit in one list are counted, not dropped unseen", async () => {
  controls.latency(0);
  for (let i = 0; i < 520; i++) await api.commands.addTask(`T${i}`, null, null, BERLIN, null, null, null);
  render(App);
  const list = within(await screen.findByRole("region", { name: "Tasks" }));
  expect(await list.findByText(/^\d+ more not shown/, undefined, { timeout: 20_000 })).toBeTruthy();
}, 60_000);
