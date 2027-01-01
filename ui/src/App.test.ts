// The frame, against the mock backend.

import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";

vi.mock("./platform/back", () => ({ onBack: vi.fn(() => () => {}) }));

import { api } from "./api";
import { controls } from "./api/mock";
import { app } from "./state.svelte";
import App from "./App.svelte";
import { showDate } from "./format";
import * as notifier from "./platform/notify";
import { storeKeepRunning } from "./keepRunning";
import { storeReminders as chooseReminders } from "./reminders";
import { currentMonday } from "./extras/untis/untisWeek";
import { chooseTapAdds } from "./calendarSettings.svelte";
import { layout } from "./layout.svelte";
import * as back from "./platform/back";
import { chooseStartTab } from "./startTab.svelte";
import { moveTab, resetTabs } from "./tabs.svelte";
import { load, view } from "./state.svelte";
import { chooseSelector } from "./timeSelector.svelte";
import { chooseDateFormat } from "./i18n/index.svelte";

afterEach(() => {
  cleanup();
  controls.reset();
});

const tab = (name: string) => screen.getByRole("tab", { name });
const chosen = (name: string) =>
  tab(name).getAttribute("aria-selected") === "true";

test("the two panels switch tabs on their own", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Manage" });
  expect(chosen("Manage") && chosen("Tasks/Events")).toBe(true);
  await fireEvent.click(tab("Calendar"));
  await fireEvent.click(tab("Devices"));
  expect(chosen("Calendar") && chosen("Devices")).toBe(true);
  await fireEvent.keyDown(tab("Calendar"), { key: "ArrowRight" });
  expect(chosen("Notes") && chosen("Devices")).toBe(true);
});

test("warnings show while something is wrong", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Manage" });
  expect(screen.queryByRole("alert")).toBeNull();
  controls.networkError("port taken");
  expect((await screen.findByRole("alert")).textContent).toContain(
    "Networking is off: port taken",
  );
});

test("only theme files name colors", () => {
  const sources = import.meta.glob<string>(
    ["./**/*.{svelte,css}", "!./styles/themes/**"],
    {
      query: "?raw",
      import: "default",
      eager: true,
    },
  );
  const colored = Object.entries(sources)
    .filter(([, source]) =>
      /(:|\s)#[0-9a-f]{3,8}\b|\b(rgb|hsl)a?\(/i.test(source),
    )
    .map(([file]) => file);
  expect(Object.keys(sources).length).toBeGreaterThan(5);
  expect(colored).toEqual([]);
});

const list = (name: string) => within(screen.getByRole("region", { name }));

/** A backend answer that is held back until `release()`, which a test calls
    when it is done, so that nothing stays waiting for the tests after it. */
function held() {
  let release!: () => void;
  const gate = new Promise<void>((done) => (release = done));
  return { release, answer: () => gate.then(() => null) };
}

test("tasks and events are listed apart, and a task can be ticked off", async () => {
  render(App);
  await screen.findByText("Sign the excursion form");
  expect(list("Tasks").queryByText("Maths · room 204")).toBeNull();
  expect(
    list("Events").getAllByText("Maths · room 204").length,
  ).toBeGreaterThan(1);

  const box = () =>
    list("Tasks").getByRole("checkbox", {
      name: "Done: Sign the excursion form",
    });
  await fireEvent.click(box());
  await waitFor(() => expect((box() as HTMLInputElement).checked).toBe(true));
});

test("a date can be skipped, and a whole series trashed, with one click", async () => {
  render(App);
  await screen.findByRole("region", { name: "Events" });
  const rows = () => list("Events").queryAllByText("Maths · room 204").length;
  await waitFor(() => expect(rows()).toBeGreaterThan(1));
  const before = rows();
  const row = () =>
    within(list("Events").getAllByText("Maths · room 204")[0]!.closest("li")!);

  await fireEvent.click(row().getByRole("button", { name: "skip" }));
  await waitFor(() => expect(rows()).toBe(before - 1));
  await fireEvent.click(
    row().getByRole("button", { name: "Trash Maths · room 204" }),
  );
  await waitFor(() => expect(rows()).toBe(0));
});

test("a reload that began before a deletion does not bring the item back", async () => {
  render(App);
  await screen.findByText("Sign the excursion form");
  const stale = await api.commands.listTasks("2026-12-21", null, null, "all", 0, 500);
  const gate = held();
  const old = vi.spyOn(api.commands, "listTasks").mockImplementationOnce(async () => {
    await gate.answer();
    return stale;
  });
  // The deletion itself is still on its way while the old reload answers.
  const deleting = held();
  const slow = vi.spyOn(api.commands, "deleteTask").mockImplementation(deleting.answer);
  try {
    const first = load();
    const cross = () => list("Tasks").queryByRole("button", { name: "Trash Sign the excursion form" });
    await fireEvent.click(await waitFor(() => cross()!));
    await waitFor(() => expect(cross()).toBeNull());
    gate.release();
    await first;
    await new Promise((done) => setTimeout(done, 50));
    expect(cross()).toBeNull();
  } finally {
    deleting.release();
    slow.mockRestore();
    old.mockRestore();
  }
});

test("what is done to a task only asks for tasks and events again", async () => {
  render(App);
  const cross = () => list("Tasks").queryByRole("button", { name: "Trash Sign the excursion form" });
  const button = await waitFor(() => cross()!);
  const notes = vi.spyOn(api.commands, "listNotes");
  const tasks = vi.spyOn(api.commands, "listTasks");
  try {
    await fireEvent.click(button);
    await waitFor(() => expect(tasks).toHaveBeenCalled());
    await new Promise((done) => setTimeout(done, 100));
    expect(notes).not.toHaveBeenCalled();
  } finally {
    notes.mockRestore();
    tasks.mockRestore();
  }
});

test("ticking, and skipping a date, show at once, before the backend has answered", async () => {
  render(App);
  await screen.findByRole("region", { name: "Events" });
  const hold = held();
  const spies = [
    vi.spyOn(api.commands, "setTaskDone").mockImplementation(hold.answer),
    vi.spyOn(api.commands, "skipOccurrence").mockImplementation(hold.answer),
  ];
  try {
    const box = await list("Tasks").findByRole("checkbox", { name: "Done: Sign the excursion form" });
    await fireEvent.click(box);
    expect(box.closest("li")!.classList.contains("done")).toBe(true);

    const rows = () => list("Events").queryAllByText("Maths · room 204").length;
    await waitFor(() => expect(rows()).toBeGreaterThan(1));
    const before = rows();
    const row = within(list("Events").getAllByText("Maths · room 204")[0]!.closest("li")!);
    await fireEvent.click(row.getByRole("button", { name: "skip" }));
    expect(rows()).toBe(before - 1);
  } finally {
    hold.release();
    spies.forEach((spy) => spy.mockRestore());
  }
});

async function devices() {
  controls.latency(0);
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Devices" }));
  return within(screen.getByRole("tabpanel", { name: "Devices" }));
}

test("this device can be renamed", async () => {
  const pane = await devices();
  await fireEvent.click(pane.getByRole("button", { name: "Rename" }));
  await fireEvent.input(pane.getByRole("textbox", { name: "Device name" }), {
    target: { value: "Desk" },
  });
  await fireEvent.click(pane.getByRole("button", { name: "Save" }));
  expect(await pane.findByText("Desk")).toBeTruthy();
});

test("a shown code goes away once it is used", async () => {
  const pane = await devices();
  await fireEvent.click(pane.getByRole("button", { name: "Pair: show code" }));
  await pane.findByRole("textbox", { name: "Pairing code" });
  controls.pairingUsed();
  await waitFor(() =>
    expect(pane.queryByRole("textbox", { name: "Pairing code" })).toBeNull(),
  );
  expect(pane.getByRole("status").textContent).toBe("Paired.");
});

test("a code that reaches nobody says what to check", async () => {
  const pane = await devices();
  await fireEvent.click(pane.getByRole("button", { name: "Pair: enter code" }));
  await fireEvent.input(pane.getByRole("textbox", { name: "Pairing code" }), {
    target: { value: "HR1OFFLINE" },
  });
  await fireEvent.click(pane.getByRole("button", { name: "Pair" }));
  expect((await pane.findByRole("status")).textContent).toContain(
    "same network",
  );
});

test("revoking takes two clicks", async () => {
  const pane = await devices();
  const revoked = () => pane.queryAllByText("revoked").length;
  const before = revoked();
  await fireEvent.click(
    pane.getAllByRole("button", { name: "Revoke", hidden: true })[0]!,
  );
  expect(revoked()).toBe(before);
  await fireEvent.click(
    pane.getByRole("button", { name: /Click again: permanent/, hidden: true }),
  );
  await waitFor(() => expect(revoked()).toBe(before + 1));
});

async function notes() {
  controls.latency(0);
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Notes" }));
  const pane = within(screen.getByRole("tabpanel", { name: "Notes" }));
  const open = async (title: string) => {
    await fireEvent.click(
      await pane.findByRole("button", { name: new RegExp(title) }),
    );
    const area = (await pane.findByRole("textbox", {
      name: "Note text",
    })) as HTMLTextAreaElement;
    await waitFor(() => expect(area.disabled).toBe(false));
    return area;
  };
  return { pane, open };
}

const later = { timeout: 3000 };
const type = (area: HTMLTextAreaElement, value: string) =>
  fireEvent.input(area, { target: { value } });

test("a note saves by itself and takes in what another device writes", async () => {
  const { pane, open } = await notes();
  const area = await open("Pack for Friday");
  controls.remoteNote("Pack", "umbrella");
  await waitFor(() => expect(area.value).toContain("umbrella"));
  await type(area, `${area.value}ruler\n`);
  await waitFor(() =>
    expect(
      pane.getByRole("button", { name: /Pack for Friday/ }).textContent,
    ).toContain("Calculator"),
  );
  await type(area, `Lunch\n${area.value}`);
  // The list shows the first line once it is saved.
  await waitFor(
    () =>
      expect(
        pane.getByRole("button", { name: /Pack for Friday/ }).textContent,
      ).toContain("Lunch"),
    later,
  );
  expect(area.value).toContain("umbrella\nruler\n");
});

test("what arrives while typing is merged, not overwritten", async () => {
  const { open } = await notes();
  const area = await open("Pack for Friday");
  await type(area, `Today\n${area.value}`);
  controls.remoteNote("Pack", "umbrella");
  await waitFor(() => expect(area.value).toContain("umbrella"), later);
  expect(area.value.startsWith("Today\n")).toBe(true);
});

test("a trashed note leaves the list before the backend has answered", async () => {
  const { pane, open } = await notes();
  await open("Pack for Friday");
  const hold = held();
  const slow = vi.spyOn(api.commands, "deleteNote").mockImplementation(hold.answer);
  try {
    await fireEvent.click(pane.getByRole("button", { name: "Trash" }));
    expect(pane.queryByRole("button", { name: /Pack for Friday/ })).toBeNull();
  } finally {
    hold.release();
    slow.mockRestore();
  }
});

test("switching notes keeps what was typed; a deleted note can be restored", async () => {
  const { pane, open } = await notes();
  const area = await open("Locker code");
  await type(area, "Locker code is 4711\n");
  const pack = await open("Pack for Friday");
  await waitFor(() => expect(pack.value).not.toContain("4711"));
  expect(await pane.findByRole("button", { name: /4711/ })).toBeTruthy();

  await open("4711");
  await fireEvent.click(pane.getByRole("button", { name: "Trash" }));
  await waitFor(() =>
    expect(pane.queryByRole("button", { name: /4711/ })).toBeNull(),
  );
  await fireEvent.click(pane.getByText(/Recently deleted/));
  await fireEvent.click(
    await pane.findByRole("button", { name: /^Restore Locker code/ }),
  );
  expect(await pane.findByRole("button", { name: /4711/ })).toBeTruthy();
});

test("a new note can take a preset color", async () => {
  const { pane } = await notes();
  await fireEvent.click(pane.getByRole("button", { name: "+ New" }));
  await fireEvent.click(await pane.findByRole("button", { name: "Color" }));
  await fireEvent.click(pane.getByRole("button", { name: "German" }));
  expect(await pane.findByRole("button", { name: "German" })).toBeTruthy();
});

test("the color choices close on a press elsewhere", async () => {
  const { pane, open } = await notes();
  await open("Pack for Friday");
  const button = pane.getByRole("button", { name: "Maths" });
  const choices = () => pane.queryByRole("button", { name: "No color" });
  await fireEvent.click(button);
  await fireEvent.pointerDown(choices()!);
  expect(choices()).toBeTruthy();
  await fireEvent.pointerDown(tab("Calendar"));
  expect(choices()).toBeNull();
});

async function manage() {
  controls.latency(0);
  render(App);
  const pane = within(await screen.findByRole("tabpanel", { name: "Manage" }));
  const form = (name: string) => within(pane.getByRole("form", { name }));
  const today = new Date().toLocaleDateString("sv");
  /** A row in the lists on the right. */
  const row = async (title: RegExp) =>
    (
      await within(
        screen.getByRole("tabpanel", { name: "Tasks/Events" }),
      ).findAllByRole("button", { name: title })
    ).find((b) => b.title === "Edit")!;
  /** The controls of one form. */
  const use = (name: string) => {
    const set = (label: string, value: string) =>
      fireEvent.input(form(name).getByLabelText(label), { target: { value } });
    const click = (button: string) =>
      fireEvent.click(form(name).getByRole("button", { name: button }));
    const title = () =>
      form(name).getByRole("textbox", { name: "Title" }) as HTMLInputElement;
    return { set, date: set, click, title };
  };
  return { pane, form, use, today, row };
}

test("adding a task, then editing only what changed", async () => {
  const { pane, use, today, row } = await manage();
  const add = use("Add task");
  await add.set("Title", "Bring the atlas");
  await add.date("Due date", today);
  await add.set("Due time", "25");
  await add.click("Add");
  expect((await pane.findByRole("alert")).textContent).toContain("HH:MM");
  await add.set("Due time", "915");
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));

  await add.set("Title", "half typed");
  await fireEvent.click(await row(/Bring the atlas/));
  const edit = use("Edit task");
  await waitFor(() => expect(edit.title().value).toBe("Bring the atlas"));
  expect(
    (pane.getByRole("textbox", { name: "Due time" }) as HTMLInputElement).value,
  ).toBe("09:15");
  const spy = vi.spyOn(api.commands, "updateTask");
  await edit.set("Title", "Bring the big atlas");
  await edit.click("Save");
  expect(await row(/big atlas/)).toBeTruthy();
  expect(spy.mock.calls[0]!.slice(1)).toEqual([
    "Bring the big atlas",
    null,
    null,
    null,
    null,
    null,
  ]);
  // The half filled add form is still there.
  expect(add.title().value).toBe("half typed");
});

test("a repeating event asks which dates to change", async () => {
  const { pane, form, use, today, row } = await manage();
  const add = use("Add event");
  await add.set("Title", "Choir");
  await add.date("Start date", today);
  await fireEvent.change(
    form("Add event").getByRole("combobox", { name: "Repeat" }),
    { target: { value: "FREQ=WEEKLY" } },
  );
  await add.click("Add");
  const edit = use("Edit event");
  const click = (name: string) =>
    fireEvent.click(pane.getByRole("button", { name }));
  const title = () => edit.title();

  const rows = async () => {
    await row(/choir/i);
    return screen
      .getAllByRole("button", { name: /choir/i })
      .filter((b) => b.title === "Edit");
  };
  const count = (await rows()).length;
  await fireEvent.click((await rows())[1]!);
  await click("Only this date");
  await waitFor(() => expect(title().value).toBe("Choir"));
  await edit.set("Title", "Choir concert");
  await edit.click("Save");
  await waitFor(async () =>
    expect(
      (await rows()).filter((b) => b.textContent!.includes("concert")).length,
    ).toBe(1),
  );

  await fireEvent.click((await rows())[0]!);
  await click("All dates");
  await waitFor(() => expect(title().value).toBe("Choir"));
  // Reminders belong to the whole series, so they are offered here only.
  expect(
    form("Edit event").getByRole("combobox", { name: "Reminder" }),
  ).toBeTruthy();
  await edit.set("Title", "School choir");
  await edit.click("Save");
  await waitFor(async () =>
    expect(
      (await rows()).filter((b) => b.textContent!.includes("School choir"))
        .length,
    ).toBe(count - 1),
  );
});

test("a date is picked from the calendar, and a half typed one is refused", async () => {
  const { pane, use } = await manage();
  const add = use("Add task");
  const field = pane.getByRole("textbox", {
    name: "Due date",
  }) as HTMLInputElement;
  await add.set("Title", "Dentist");
  await add.date("Due date", "31.");
  await add.click("Add");
  expect((await pane.findByRole("alert")).textContent).toContain(
    "write the date as",
  );

  await fireEvent.click(field);
  await fireEvent.click(pane.getByRole("button", { name: "Next month" }));
  await fireEvent.click(pane.getByRole("button", { name: "No date" }));
  expect(field.value).toBe("");
  await fireEvent.click(field);
  const today = new Date().toLocaleDateString("sv");
  await fireEvent.click(pane.getByRole("button", { name: showDate(today) }));
  expect(field.value).toBe(showDate(today));
  expect(pane.queryByRole("button", { name: "No date" })).toBeNull();
});

test("the language can be chosen, and is remembered", async () => {
  controls.latency(0);
  render(App);
  await screen.findByRole("tabpanel", { name: "Manage" });
  await fireEvent.click(tab("Settings"));
  const select = screen.getByRole("combobox", {
    name: "Language",
  }) as HTMLSelectElement;
  expect(select.value).toBe("system");
  await fireEvent.change(select, { target: { value: "en-US" } });
  expect(localStorage.getItem("language")).toBe("en-US");
  expect(document.documentElement.lang).toBe("en-US");
  localStorage.removeItem("language");
});

test("a chosen date format applies to what is typed and listed", async () => {
  const { pane, use, row } = await manage();
  const add = use("Add task");
  await add.set("Title", "Format check");
  await add.date("Due date", new Date().getFullYear() + "-03-04");
  await fireEvent.click(tab("Settings"));
  await fireEvent.change(
    screen.getByRole("combobox", { name: "Date format" }),
    { target: { value: "MM/DD/YYYY" } },
  );
  await fireEvent.click(tab("Manage"));
  const field = pane.getByRole("textbox", {
    name: "Due date",
  }) as HTMLInputElement;
  const shown = `03/04/${new Date().getFullYear()}`;
  await waitFor(() => expect(field.value).toBe(shown));
  await add.click("Add");
  expect((await row(/Format check/)).textContent).toContain(shown);
  chooseDateFormat("system");
  localStorage.removeItem("dateFormat");
});

test("a repeat rule can be changed from a date on", async () => {
  const { pane, form, use, today, row } = await manage();
  const add = use("Add event");
  await add.set("Title", "Swimming");
  await add.date("Start date", today);
  await fireEvent.change(
    form("Add event").getByRole("combobox", { name: "Repeat" }),
    { target: { value: "FREQ=WEEKLY" } },
  );
  await add.click("Add");
  const rows = async () => {
    await row(/Swimming/);
    return screen
      .getAllByRole("button", { name: /Swimming/ })
      .filter((b) => b.title === "Edit");
  };
  const weekly = (await rows()).length;
  await fireEvent.click((await rows())[2]!);
  await fireEvent.click(pane.getByRole("button", { name: "All dates" }));
  const edit = use("Edit event");
  await waitFor(() => expect(edit.title().value).toBe("Swimming"));
  const repeat = form("Edit event").getByRole("combobox", {
    name: "Repeat",
  }) as HTMLSelectElement;
  expect(repeat.value).toBe("FREQ=WEEKLY");
  await fireEvent.change(repeat, { target: { value: "" } });
  expect(pane.getByText(/applies from/)).toBeTruthy();
  await edit.click("Save");
  // Two weekly dates stay, the third is the last.
  await waitFor(async () => expect((await rows()).length).toBe(3));
  expect(weekly).toBeGreaterThan(3);
});

test("mixed times are refused, and a reminder shows only when turned on", async () => {
  const { pane, form, use, today } = await manage();
  const add = use("Add event");
  await add.set("Title", "Exam");
  await add.date("Start date", today);
  await add.date("End date", today);
  await add.set("End time", "15:00");
  await add.click("Add");
  expect((await pane.findByRole("alert")).textContent).toContain("neither");
  await add.set("End date", "");
  await add.set("End time", "");
  // 08:00 the day before an all-day event today is past, whatever the time.
  await fireEvent.change(
    form("Add event").getByRole("combobox", { name: "Reminder" }),
    { target: { value: "day" } },
  );
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));
  expect(screen.queryByText(/Reminder: Exam/)).toBeNull();
  await fireEvent.click(tab("Settings"));
  await fireEvent.click(screen.getByRole("checkbox", { name: "Reminders" }));
  expect(await screen.findByText(/Reminder: Exam/)).toBeTruthy();
  localStorage.removeItem("reminders");
});

test("a task takes a custom reminder, and errors show in the form", async () => {
  const { pane, form, use, today } = await manage();
  const add = use("Add task");
  const reminder = () =>
    form("Add task").getByRole("combobox", {
      name: "Reminder",
    }) as HTMLSelectElement;
  await add.click("Add");
  expect((await pane.findByRole("alert")).textContent).toContain("title");
  await add.set("Title", "Essay");
  expect(reminder().disabled).toBe(true);
  await add.date("Due date", today);
  await fireEvent.change(reminder(), { target: { value: "custom" } });
  await fireEvent.input(form("Add task").getByLabelText("Reminder time"), {
    target: { value: "" },
  });
  await add.click("Add");
  expect((await pane.findByRole("alert")).textContent).toContain("Reminder");

  const time = form("Add task").getByLabelText(
    "Reminder time",
  ) as HTMLInputElement;
  await fireEvent.input(time, {
    target: { value: "17" },
    inputType: "insertText",
  });
  expect(time.value).toBe("17:");
  await fireEvent.blur(time);
  expect(time.value).toBe("17:00");
  const spy = vi.spyOn(api.commands, "setReminder");
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));
  expect(spy.mock.calls[0]![1]).toBe("d0@17:00");
  spy.mockRestore();
});

test("both time selectors set the field", async () => {
  const { pane, use } = await manage();
  const add = use("Add task");
  const field = pane.getByRole("textbox", {
    name: "Due time",
  }) as HTMLInputElement;
  const inPopup = () =>
    within(pane.getByRole("group", { name: "Time selector" }));
  chooseSelector("columns");

  await fireEvent.click(field);
  await fireEvent.click(inPopup().getByRole("button", { name: "Hour: later" }));
  await fireEvent.wheel(inPopup().getByRole("spinbutton", { name: "Minute" }), {
    deltaY: -100,
  });
  expect(field.value).toBe("09:55");
  await fireEvent.keyDown(
    inPopup().getByRole("spinbutton", { name: "Minute" }),
    { key: "ArrowUp" },
  );
  expect(field.value).toBe("09:00");
  await fireEvent.click(inPopup().getByRole("button", { name: "No time" }));
  expect(field.value).toBe("");

  await fireEvent.click(tab("Settings"));
  await fireEvent.change(
    screen.getByRole("combobox", { name: "Time selector", hidden: true }),
    {
      target: { value: "clock" },
    },
  );
  await fireEvent.click(tab("Manage"));
  await add.set("Due time", "14:30");
  await fireEvent.click(field);
  const face = inPopup().getByRole("slider");
  await fireEvent.keyDown(face, { key: "ArrowUp" });
  // Nothing changes until OK.
  expect(field.value).toBe("14:30");
  await fireEvent.click(inPopup().getByRole("button", { name: "OK" }));
  expect(field.value).toBe("15:30");
  chooseSelector("clock");
  localStorage.removeItem("timeSelector");
});

test("the calendar shows items, opens them, and moves between months", async () => {
  const { use, today } = await manage();
  const add = use("Add event");
  await add.set("Title", "Ski week");
  await add.date("Start date", today);
  await add.date("End date", today);
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));

  await fireEvent.click(tab("Calendar"));
  const pane = within(screen.getByRole("tabpanel", { name: "Calendar" }));
  const entry = await pane.findByRole("button", { name: /Ski week/ });
  const name = (date: Date) =>
    date.toLocaleDateString("en-US", { month: "long" });
  const now = new Date();
  expect(pane.getByRole("heading").textContent!.trim()).toBe(name(now));

  await fireEvent.click(
    pane.getByRole("button", { name: "Choose month and year" }),
  );
  await fireEvent.click(pane.getByRole("button", { name: "Next year" }));
  await fireEvent.click(pane.getByRole("button", { name: "Mar" }));
  expect(pane.getByRole("heading").textContent!.trim()).toBe(
    `March ${now.getFullYear() + 1}`,
  );
  await waitFor(() =>
    expect(pane.queryByRole("button", { name: /Ski week/ })).toBeNull(),
  );
  await fireEvent.click(pane.getByRole("button", { name: "Today" }));
  expect(entry).toBeTruthy();

  await fireEvent.click(await pane.findByRole("button", { name: /Ski week/ }));
  expect(tab("Manage").getAttribute("aria-selected")).toBe("true");
});

test("cancelling goes back to the calendar, and a day's plus fills the dates", async () => {
  const { pane, use, today } = await manage();
  await fireEvent.click(tab("Calendar"));
  const calendar = within(screen.getByRole("tabpanel", { name: "Calendar" }));
  await fireEvent.click(
    await calendar.findByRole("button", { name: `Add on ${showDate(today)}` }),
  );
  expect(tab("Manage").getAttribute("aria-selected")).toBe("true");
  for (const label of ["Due date", "Start date", "End date"]) {
    await waitFor(() =>
      expect(
        (pane.getByRole("textbox", { name: label }) as HTMLInputElement).value,
      ).toBe(showDate(today)),
    );
  }

  const add = use("Add event");
  await add.set("Title", "Sports day");
  await add.click("Add");
  // Back to the calendar, and the untouched task form is empty again.
  await waitFor(() =>
    expect(tab("Calendar").getAttribute("aria-selected")).toBe("true"),
  );
  await waitFor(() =>
    expect(
      (
        screen.getByRole("textbox", {
          name: "Due date",
          hidden: true,
        }) as HTMLInputElement
      ).value,
    ).toBe(""),
  );
  await fireEvent.click(
    await calendar.findByRole("button", { name: /Sports day/ }),
  );
  await fireEvent.click(await pane.findByRole("button", { name: "Cancel" }));
  expect(tab("Calendar").getAttribute("aria-selected")).toBe("true");

  // The month menu closes on a press anywhere else, the name included.
  await fireEvent.click(
    calendar.getByRole("button", { name: "Choose month and year" }),
  );
  await fireEvent.pointerDown(calendar.getByRole("heading"));
  expect(calendar.queryByRole("button", { name: "Next year" })).toBeNull();
});

test("deleting from the edit form: one date, then the whole series, then back", async () => {
  const { pane, form, use, today } = await manage();
  const add = use("Add event");
  await add.set("Title", "Rowing practice");
  // From the 1st, so that the month shown has several of its dates on any day.
  await add.date("Start date", today.slice(0, 8) + "01");
  await fireEvent.change(
    form("Add event").getByRole("combobox", { name: "Repeat" }),
    { target: { value: "FREQ=WEEKLY" } },
  );
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));

  await fireEvent.click(tab("Calendar"));
  const calendar = within(screen.getByRole("tabpanel", { name: "Calendar" }));
  const shown = () =>
    calendar.queryAllByRole("button", { name: /Rowing practice/ });
  await waitFor(() => expect(shown().length).toBeGreaterThan(1));
  const count = shown().length;

  await fireEvent.click(shown()[0]!);
  await fireEvent.click(pane.getByRole("button", { name: "Only this date" }));
  await fireEvent.click(await pane.findByRole("button", { name: "Trash" }));
  await waitFor(() =>
    expect(tab("Calendar").getAttribute("aria-selected")).toBe("true"),
  );
  await waitFor(() => expect(shown().length).toBe(count - 1));

  await fireEvent.click(shown()[0]!);
  await fireEvent.click(pane.getByRole("button", { name: "All dates" }));
  await fireEvent.click(await pane.findByRole("button", { name: "Trash" }));
  await waitFor(() => expect(shown().length).toBe(0));
  await waitFor(() =>
    expect(tab("Calendar").getAttribute("aria-selected")).toBe("true"),
  );
});

test("a deleted task is gone from the list before the backend has answered", async () => {
  const { use } = await manage();
  const add = use("Add task");
  await add.set("Title", "Quick");
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));
  const lists = within(screen.getByRole("tabpanel", { name: "Tasks/Events" }));
  const hold = held();
  const slow = vi.spyOn(api.commands, "deleteTask").mockImplementation(hold.answer);
  try {
    await fireEvent.click(await lists.findByRole("button", { name: "Trash Quick" }));
    expect(lists.queryByRole("button", { name: "Trash Quick" })).toBeNull();
    expect(slow).toHaveBeenCalledOnce();
  } finally {
    hold.release();
    slow.mockRestore();
  }
});

test("deleting for good twice in a row asks the backend once", async () => {
  const { pane, use } = await manage();
  const add = use("Add task");
  await add.set("Title", "Twice");
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));
  const lists = within(screen.getByRole("tabpanel", { name: "Tasks/Events" }));
  await fireEvent.click(await lists.findByRole("button", { name: "Trash Twice" }));
  await fireEvent.click(pane.getByText(/Recently deleted/));
  const hold = held();
  const slow = vi.spyOn(api.commands, "purgeItem").mockImplementation(hold.answer);
  try {
    const purge = await pane.findByRole("button", { name: /Delete .*Twice.* for good/ });
    await fireEvent.click(purge);
    await fireEvent.click(purge);
    expect(pane.queryByRole("button", { name: /Delete .*Twice.* for good/ })).toBeNull();
    await fireEvent.click(purge);
    expect(slow).toHaveBeenCalledOnce();
  } finally {
    hold.release();
    slow.mockRestore();
  }
});

test("a trashed task can be restored, or deleted for good", async () => {
  const { pane, use } = await manage();
  const add = use("Add task");
  await add.set("Title", "Recoverable");
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));
  const lists = within(screen.getByRole("tabpanel", { name: "Tasks/Events" }));
  const cross = () =>
    lists.queryByRole("button", { name: "Trash Recoverable" });
  const remove = async () => {
    await fireEvent.click(cross()!);
    await waitFor(() => expect(cross()).toBeNull());
  };

  await remove();
  await fireEvent.click(pane.getByText(/Recently deleted/));
  await fireEvent.click(
    await pane.findByRole("button", { name: "Restore Recoverable" }),
  );
  await waitFor(() => expect(cross()).toBeTruthy());

  await remove();
  const purge = () =>
    pane.getByRole("button", { name: "Delete Recoverable for good" });
  await fireEvent.click(
    await pane.findByRole("button", { name: "Delete Recoverable for good" }),
  );
  await fireEvent.click(purge());
  await waitFor(() =>
    expect(
      pane.queryByRole("button", { name: "Restore Recoverable" }),
    ).toBeNull(),
  );
});

test("how long the trash is kept can be chosen", async () => {
  await manage();
  await fireEvent.click(tab("Settings"));
  const select = screen.getByRole("combobox", {
    name: "Empty Recently deleted after",
    hidden: true,
  }) as HTMLSelectElement;
  expect(select.value).toBe("30");
  await fireEvent.change(select, { target: { value: "0" } });
  await waitFor(() => expect(select.value).toBe("0"));
  expect(await api.commands.getTrashDays()).toBe(0);
});

test("on a phone: tabs below, Devices and Settings above, + adds, back returns", async () => {
  layout.phone = true;
  try {
    render(App);
    const bar = within(
      await screen.findByRole("tablist", { name: "Sections" }),
    );
    expect(bar.getAllByRole("tab").map((t) => t.textContent?.trim())).toEqual([
      "Tasks",
      "Calendar",
      "Notes",
    ]);
    expect(screen.getByRole("tabpanel", { name: "Tasks" })).toBeTruthy();

    await fireEvent.click(bar.getByRole("tab", { name: "Calendar" }));
    expect(screen.getByRole("tabpanel", { name: "Calendar" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByRole("tabpanel", { name: "Settings" })).toBeTruthy();
    // Back goes to the tab it was opened from.
    await fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("tabpanel", { name: "Calendar" })).toBeTruthy();

    await fireEvent.click(bar.getByRole("tab", { name: "Tasks" }));
    await fireEvent.click(
      screen.getByRole("button", { name: "Add task or event" }),
    );
    const form = within(screen.getByRole("tabpanel", { name: "Add" }));
    await fireEvent.input(form.getAllByPlaceholderText("New task")[0]!, {
      target: { value: "Phone task" },
    });
    await fireEvent.click(form.getAllByRole("button", { name: "Add" })[0]!);
    await waitFor(() =>
      expect(screen.getByRole("tabpanel", { name: "Tasks" })).toBeTruthy(),
    );
    expect(
      within(screen.getByRole("tabpanel", { name: "Tasks" })).getByText(
        "Phone task",
      ),
    ).toBeTruthy();
  } finally {
    layout.phone = false;
  }
});

test("the phone's start screen lists open tasks, events and done tasks together", async () => {
  layout.phone = true;
  try {
    render(App);
    const section = async (name: string) =>
      within(await screen.findByRole("region", { name }));
    const tasks = await section("Tasks");
    expect(tasks.queryByText("Pay the class trip deposit")).toBeNull();
    expect(
      (await section("Done")).getByText("Pay the class trip deposit"),
    ).toBeTruthy();
    expect(
      within(screen.getByRole("tabpanel", { name: "Tasks" })).getByText(
        /Recently deleted/,
      ),
    ).toBeTruthy();

    await fireEvent.click(
      tasks.getByRole("checkbox", { name: "Done: Exam registration deadline" }),
    );
    await waitFor(async () =>
      expect(
        (await section("Done")).getByText("Exam registration deadline"),
      ).toBeTruthy(),
    );
    expect(tasks.queryByText("Exam registration deadline")).toBeNull();

    await fireEvent.click(
      (await section("Done")).getByRole("button", {
        name: "Trash Exam registration deadline",
      }),
    );
    await waitFor(async () =>
      expect(
        (await section("Done")).queryByText("Exam registration deadline"),
      ).toBeNull(),
    );
  } finally {
    layout.phone = false;
  }
});

test("the phone's add screen shows one form at a time", async () => {
  layout.phone = true;
  try {
    render(App);
    await fireEvent.click(
      await screen.findByRole("button", { name: "Add task or event" }),
    );
    const screenOf = () =>
      within(screen.getByRole("tabpanel", { name: "Add" }));
    expect(screenOf().getAllByRole("form").length).toBe(1);

    await fireEvent.click(screenOf().getByRole("button", { name: "Events" }));
    expect(screenOf().getByRole("form", { name: "Add event" })).toBeTruthy();
    expect(screenOf().queryByRole("button", { name: "Tomorrow" })).toBeNull();
  } finally {
    layout.phone = false;
  }
});

test("on a phone the calendar shows bars, and a tapped day lists its entries", async () => {
  layout.phone = true;
  try {
    render(App);
    const bar = within(
      await screen.findByRole("tablist", { name: "Sections" }),
    );
    await fireEvent.click(bar.getByRole("tab", { name: "Calendar" }));
    const calendar = within(screen.getByRole("tabpanel", { name: "Calendar" }));
    // A day with entries says how many; its bars cannot be tapped.
    await waitFor(() =>
      expect(
        calendar.getAllByRole("button", { name: /\d entr/ }).length,
      ).toBeGreaterThan(0),
    );
    const day = calendar.getAllByRole("button", { name: /\d entr/ })[0]!;
    await fireEvent.click(day);
    expect(day.getAttribute("aria-pressed")).toBe("true");
    const list = within(calendar.getAllByRole("region").at(-1)!);
    expect(list.getAllByRole("listitem").length).toBeGreaterThan(0);

    await fireEvent.click(list.getByRole("button", { name: /^Add on / }));
    expect(screen.getByRole("tabpanel", { name: "Add" })).toBeTruthy();
  } finally {
    layout.phone = false;
  }
});

test("on a phone a tap on an empty day opens Add, unless that is turned off", async () => {
  layout.phone = true;
  try {
    render(App);
    const bar = within(
      await screen.findByRole("tablist", { name: "Sections" }),
    );
    await fireEvent.click(bar.getByRole("tab", { name: "Calendar" }));
    const calendar = within(screen.getByRole("tabpanel", { name: "Calendar" }));
    await waitFor(() =>
      expect(
        calendar.getAllByRole("button", { name: /\d entr/ }).length,
      ).toBeGreaterThan(0),
    );
    // The month before: on the 1st, every day of this one can have an entry.
    await fireEvent.click(
      calendar.getByRole("button", { name: "Previous month" }),
    );
    const empty = () =>
      calendar.getAllByRole("button", { name: /^[\d/.-]+$/ })[0]!;

    await fireEvent.click(empty());
    expect(screen.getByRole("tabpanel", { name: "Add" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Back" }));

    chooseTapAdds(false);
    await fireEvent.click(empty());
    expect(screen.queryByRole("tabpanel", { name: "Add" })).toBeNull();
    expect(calendar.getByText("Nothing on this day.")).toBeTruthy();
  } finally {
    chooseTapAdds(true);
    layout.phone = false;
  }
});

test("on a phone: notes are a list with search, and a note is a screen with a back arrow", async () => {
  layout.phone = true;
  try {
    render(App);
    const bar = within(
      await screen.findByRole("tablist", { name: "Sections" }),
    );
    await fireEvent.click(bar.getByRole("tab", { name: "Notes" }));
    const pane = () => within(screen.getByRole("tabpanel", { name: "Notes" }));
    await waitFor(() =>
      expect(pane().getByText("Locker code is with Jonas")).toBeTruthy(),
    );

    await fireEvent.input(
      pane().getByRole("searchbox", { name: "Search notes" }),
      { target: { value: "history" } },
    );
    expect(pane().queryByText("Locker code is with Jonas")).toBeNull();
    expect(pane().getByText("Ideas for the history talk")).toBeTruthy();
    await fireEvent.input(
      pane().getByRole("searchbox", { name: "Search notes" }),
      { target: { value: "zzz" } },
    );
    expect(pane().getByText("No note matches.")).toBeTruthy();
    await fireEvent.input(
      pane().getByRole("searchbox", { name: "Search notes" }),
      { target: { value: "" } },
    );

    await fireEvent.click(pane().getByText("Locker code is with Jonas"));
    await waitFor(() =>
      expect(pane().getByRole("textbox", { name: "Note text" })).toBeTruthy(),
    );
    expect(pane().queryByRole("searchbox")).toBeNull();
    await fireEvent.click(pane().getByRole("button", { name: "Back" }));
    expect(
      pane().getByRole("searchbox", { name: "Search notes" }),
    ).toBeTruthy();

    await fireEvent.click(pane().getByRole("button", { name: "New note" }));
    await waitFor(() =>
      expect(pane().getByRole("textbox", { name: "Note text" })).toBeTruthy(),
    );
  } finally {
    layout.phone = false;
  }
});

test("a new note that was left empty is not kept, but one with writing is", async () => {
  layout.phone = true;
  try {
    render(App);
    const bar = within(
      await screen.findByRole("tablist", { name: "Sections" }),
    );
    await fireEvent.click(bar.getByRole("tab", { name: "Notes" }));
    const pane = () => within(screen.getByRole("tabpanel", { name: "Notes" }));
    const count = () => api.commands.listNotes(false).then((n) => n.length);
    const before = await count();

    await fireEvent.click(pane().getByRole("button", { name: "New note" }));
    await waitFor(() =>
      expect(pane().getByRole("textbox", { name: "Note text" })).toBeTruthy(),
    );
    await fireEvent.click(pane().getByRole("button", { name: "Back" }));
    await waitFor(async () => expect(await count()).toBe(before));
    expect(await api.commands.listNotes(true).then((n) => n.length)).toBe(1);

    await fireEvent.click(pane().getByRole("button", { name: "New note" }));
    const area = (await pane().findByRole("textbox", {
      name: "Note text",
    })) as HTMLTextAreaElement;
    await waitFor(() => expect(area.disabled).toBe(false));
    await fireEvent.input(area, { target: { value: "Kept" } });
    await fireEvent.click(pane().getByRole("button", { name: "Back" }));
    await waitFor(async () => expect(await count()).toBe(before + 1));
  } finally {
    layout.phone = false;
  }
});

test("on a phone Settings is one list, with the color presets in it", async () => {
  layout.phone = true;
  try {
    render(App);
    await fireEvent.click(
      await screen.findByRole("button", { name: "Settings" }),
    );
    const pane = within(screen.getByRole("tabpanel", { name: "Settings" }));
    for (const heading of [
      "General",
      "Calendar",
      "Reminders",
      "Deleted items",
    ]) {
      expect(pane.getByRole("heading", { name: heading })).toBeTruthy();
    }
    expect(pane.getByText(/Color presets/)).toBeTruthy();
    expect(
      pane.getByRole("checkbox", { name: /empty calendar day/ }),
    ).toBeTruthy();
    // What was deleted is found where it was deleted from.
    expect(pane.queryByText(/Recently deleted \(/)).toBeNull();
  } finally {
    layout.phone = false;
  }
});

test("on a phone the pairing offers the camera, and a refused camera leaves the code entry", async () => {
  layout.phone = true;
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: {
      getUserMedia: () =>
        Promise.reject(new DOMException("no", "NotAllowedError")),
    },
  });
  try {
    render(App);
    await fireEvent.click(
      await screen.findByRole("button", { name: "Devices" }),
    );
    await fireEvent.click(
      await screen.findByRole("button", { name: "Scan QR code" }),
    );
    expect(await screen.findByText(/Camera access was denied/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog", { name: "Scan QR code" })).toBeNull();
    expect(
      screen.getByRole("button", { name: "Pair: enter code" }),
    ).toBeTruthy();
  } finally {
    layout.phone = false;
    Reflect.deleteProperty(navigator, "mediaDevices");
  }
});

test("on the PC there is no camera button", async () => {
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia: () => {} },
  });
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Devices" }));
    expect(screen.queryByRole("button", { name: "Scan QR code" })).toBeNull();
  } finally {
    Reflect.deleteProperty(navigator, "mediaDevices");
  }
});

test("on a phone the tabs and the + step aside while typing", async () => {
  layout.phone = true;
  try {
    render(App);
    await fireEvent.click(
      await screen.findByRole("button", { name: "Add task or event" }),
    );
    expect(screen.getByRole("tablist", { name: "Sections" })).toBeTruthy();
    screen.getAllByPlaceholderText("New task")[0]!.focus();
    await waitFor(() =>
      expect(screen.queryByRole("tablist", { name: "Sections" })).toBeNull(),
    );
    (document.activeElement as HTMLElement).blur();
    await waitFor(() =>
      expect(screen.getByRole("tablist", { name: "Sections" })).toBeTruthy(),
    );
  } finally {
    layout.phone = false;
  }
});

test("on a phone the back button closes an open date sheet before it leaves the screen", async () => {
  layout.phone = true;
  const onBack = vi.mocked(back.onBack);
  try {
    render(App);
    await fireEvent.click(
      await screen.findByRole("button", { name: "Add task or event" }),
    );
    onBack.mockClear();
    await fireEvent.click(screen.getAllByLabelText("Due date")[0]!);
    await waitFor(() => expect(onBack).toHaveBeenCalledTimes(1));
    // The newest handler is the sheet's: it closes the sheet.
    onBack.mock.calls[0]![0]();
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Next month" })).toBeNull(),
    );
  } finally {
    layout.phone = false;
  }
});

test("Settings has the debug log, with the lines that arrive later too", async () => {
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  await fireEvent.click(await screen.findByText("Debug log"));
  expect(await screen.findByRole("list", { name: "Debug log" })).toBeTruthy();
  controls.error("something broke");
  await waitFor(() => expect(screen.getByText(/something broke/)).toBeTruthy());
});

/** Settings shows the login fields once the extra is switched on. */
async function switchUntisOn() {
  expect(screen.queryByLabelText("Server")).toBeNull();
  await fireEvent.click(screen.getByRole("checkbox", { name: "WebUntis timetable" }));
  await screen.findByLabelText("Server");
}

async function fillUntis(server: string, user: string, password: string) {
  await fireEvent.input(screen.getByLabelText("Server"), {
    target: { value: server },
  });
  await fireEvent.blur(screen.getByLabelText("Server"));
  await fireEvent.input(screen.getByLabelText("User name"), {
    target: { value: user },
  });
  await fireEvent.input(screen.getByLabelText("Password"), {
    target: { value: password },
  });
}

test("WebUntis is optional: its tab is there once Settings has logged in", async () => {
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  expect(screen.queryByRole("tab", { name: "WebUntis" })).toBeNull();
  expect(await screen.findByRole("heading", { name: "Extras" })).toBeTruthy();
  await switchUntisOn();

  await fillUntis("my-school.webuntis.com", "anna", "wrong");
  expect((screen.getByLabelText("School") as HTMLInputElement).value).toBe(
    "my-school",
  );
  await fireEvent.click(screen.getByRole("button", { name: "Connect" }));
  expect(
    await screen.findByRole("alert", {}, { timeout: 3000 }),
  ).toHaveProperty("textContent", expect.stringContaining("refused"));
  expect(screen.queryByText(/Connected as/)).toBeNull();
  // The password is not kept in the field.
  expect((screen.getByLabelText("Password") as HTMLInputElement).value).toBe(
    "",
  );

  await fillUntis("my-school.webuntis.com", "anna", "secret");
  await fireEvent.click(screen.getByRole("button", { name: "Connect" }));
  expect(
    await screen.findByText(
      "Connected as anna at my-school.webuntis.com.",
      {},
      { timeout: 3000 },
    ),
  ).toBeTruthy();
  expect(screen.queryByLabelText("Password")).toBeNull();
  expect(tab("WebUntis")).toBeTruthy();

  // Disconnecting takes two clicks.
  await fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(
    screen.getByText("Connected as anna at my-school.webuntis.com."),
  ).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Sure?" }));
  expect(await screen.findByLabelText("Server")).toBeTruthy();
  expect(screen.queryByRole("tab", { name: "WebUntis" })).toBeNull();
});

test("on a phone Settings has the same WebUntis section", async () => {
  layout.phone = true;
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    expect(screen.queryByRole("tab", { name: "WebUntis" })).toBeNull();
    const pane = within(await screen.findByRole("tabpanel", { name: "Settings" }));
    expect(pane.getByRole("heading", { name: "Extras" })).toBeTruthy();
    await switchUntisOn();
  } finally {
    layout.phone = false;
  }
});

test("switching WebUntis off hides it and keeps the login", async () => {
  await api.commands.connectUntis("my-school.webuntis.com", "my-school", "anna", "secret");
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  const box = (await screen.findByRole("checkbox", { name: "WebUntis timetable" })) as HTMLInputElement;
  await waitFor(() => expect(box.checked).toBe(true));
  await fireEvent.click(box);
  await waitFor(() => expect(screen.queryByRole("tab", { name: "WebUntis" })).toBeNull());
  expect(screen.queryByText(/Connected as/)).toBeNull();
  expect((await api.commands.getUntis())?.user).toBe("anna");
  await fireEvent.click(box);
  expect(await screen.findByText("Connected as anna at my-school.webuntis.com.")).toBeTruthy();
});

test("the timetable shows the week, its lessons' details and the weeks beside it", async () => {
  await api.commands.connectUntis(
    "my-school.webuntis.com",
    "my-school",
    "anna",
    "secret",
  );
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "WebUntis" }));
  const pane = within(
    await screen.findByRole("tabpanel", { name: "WebUntis" }),
  );
  const heading = () => pane.getByRole("heading", { level: 2 }).textContent;

  const physics = await pane.findByRole(
    "button",
    { name: /Monday, 08:00.*Physik Q11, D103/ },
    { timeout: 3000 },
  );
  expect(
    pane.getByRole("button", { name: /Tuesday.*Mathematik Q11.*Cancelled/ }),
  ).toBeTruthy();
  await fireEvent.click(physics);
  expect(within(screen.getByRole("dialog")).getByText("Albers")).toBeTruthy();
  await fireEvent.keyDown(window, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();

  // The cancelled lesson in a slot with another is behind the strip.
  await fireEvent.click(
    pane.getByRole("button", { name: /^1 more:.*Französisch/ }),
  );
  expect(
    within(screen.getByRole("dialog")).getByText("Französisch Q11"),
  ).toBeTruthy();
  await fireEvent.click(
    within(screen.getByRole("dialog")).getByRole("button", { name: "Close" }),
  );

  const first = heading();
  await fireEvent.click(pane.getByRole("button", { name: "Next week" }));
  expect(heading()).not.toBe(first);
  await fireEvent.click(pane.getByRole("button", { name: "Today" }));
  expect(heading()).toBe(first);
});

test("without the network the saved week is shown with when it was fetched", async () => {
  await api.commands.connectUntis(
    "my-school.webuntis.com",
    "my-school",
    "anna",
    "secret",
  );
  await api.commands.untisWeek(currentMonday(), false);
  controls.untisOffline(true);
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "WebUntis" }));
  expect(
    await screen.findByText(
      /cannot be reached\. Last updated/,
      {},
      { timeout: 3000 },
    ),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", { name: /Monday, 08:00.*Physik/ }),
  ).toBeTruthy();
});

test("swapped names are marked, and the class's timetable can be shown", async () => {
  await api.commands.connectUntis(
    "my-school.webuntis.com",
    "my-school",
    "anna",
    "secret",
  );
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "WebUntis" }));
  const pane = within(
    await screen.findByRole("tabpanel", { name: "WebUntis" }),
  );

  const changed = await pane.findByRole(
    "button",
    { name: /Teacher Dn dropped/ },
    { timeout: 3000 },
  );
  expect(changed.querySelector("s")?.textContent).toBe("Dn");
  expect(
    pane.getByRole("button", { name: /D103 instead of D101/ }),
  ).toBeTruthy();
  await fireEvent.click(changed);
  expect(
    within(screen.getByRole("dialog")).getByText("Dorn (dropped)"),
  ).toBeTruthy();
  await fireEvent.keyDown(window, { key: "Escape" });

  const mine = pane.getAllByRole("button", { name: /Monday/ }).length;
  await fireEvent.click(pane.getByRole("button", { name: "11 X" }));
  await waitFor(
    () =>
      expect(
        pane.getAllByRole("button", { name: /Monday|more/ }).length,
      ).toBeGreaterThan(mine),
    { timeout: 3000 },
  );
  expect(
    pane.getByRole("button", { name: "11 X" }).getAttribute("aria-pressed"),
  ).toBe("true");
});

test("the WebUntis login can be sent to a device that is online", async () => {
  await api.commands.connectUntis("my-school.webuntis.com", "my-school", "anna", "secret");
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  await fireEvent.click(await screen.findByRole("button", { name: /Send to Pixel/ }));
  expect(await screen.findByText(/took over the login/, {}, { timeout: 3000 })).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: /Send to .*laptop/i }));
  expect(await screen.findByText("The other device declined.", {}, { timeout: 3000 })).toBeTruthy();
});

test("an offered WebUntis login is taken over only on Accept", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Settings" });
  // With the extra off nothing is asked.
  controls.offerUntis();
  expect(await api.commands.untisOffer()).toBeNull();
  await api.commands.setUntisOn(true);
  controls.offerUntis();
  const offer = await screen.findByRole("alertdialog", { name: "WebUntis login offered" });
  await fireEvent.click(within(offer).getByRole("button", { name: "Decline" }));
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  expect(await api.commands.getUntis()).toBeNull();

  controls.offerUntis();
  await fireEvent.click(await screen.findByRole("button", { name: "Accept" }));
  await waitFor(async () => expect((await api.commands.getUntis())?.user).toBe("anna"), { timeout: 3000 });
});

test("a day's head shows that day alone, and again the week", async () => {
  await api.commands.connectUntis("my-school.webuntis.com", "my-school", "anna", "secret");
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "WebUntis" }));
  const pane = within(await screen.findByRole("tabpanel", { name: "WebUntis" }));
  const heading = () => pane.getByRole("heading", { level: 2 }).textContent;
  await pane.findByRole("button", { name: /Monday, 08:00/ }, { timeout: 3000 });
  const week = heading();

  // In the week, Wednesday's cancelled lesson is behind a strip.
  await fireEvent.click(pane.getByRole("button", { name: /^Show only Wednesday/ }));
  expect(pane.queryByRole("button", { name: /Monday, 08:00/ })).toBeNull();
  // With the width of one day, it stands beside the one that takes place.
  expect(pane.queryByRole("button", { name: /^1 more:/ })).toBeNull();
  expect(pane.getByRole("button", { name: /Wednesday.*Französisch.*Cancelled/ })).toBeTruthy();
  const wednesday = heading();
  await fireEvent.click(pane.getByRole("button", { name: "Previous day" }));
  expect(heading()).not.toBe(wednesday);
  expect(pane.getByRole("button", { name: /Tuesday.*Mathematik Q11.*Cancelled/ })).toBeTruthy();

  await fireEvent.click(pane.getByRole("button", { name: "Show the week" }));
  expect(heading()).toBe(week);
});

test("weeks are dragged in on a phone, and a PC's mouse drag does nothing", async () => {
  await api.commands.connectUntis("my-school.webuntis.com", "my-school", "anna", "secret");
  for (const phone of [false, true]) {
    layout.phone = phone;
    try {
      render(App);
      await fireEvent.click(await screen.findByRole("tab", { name: "WebUntis" }));
      const pane = within(await screen.findByRole("tabpanel", { name: "WebUntis" }));
      const lesson = (await pane.findAllByRole("button", { name: /Monday, 08:00/ }, { timeout: 3000 }))[0]!;
      const heading = () => pane.getByRole("heading", { level: 2 }).textContent;
      const first = heading();
      const at = (clientX: number) => ({ clientX, clientY: 0, pointerId: 1, isPrimary: true });
      await fireEvent.pointerDown(lesson, at(300));
      await fireEvent.pointerMove(lesson, at(100));
      await fireEvent.pointerUp(lesson, at(100));
      if (phone) await waitFor(() => expect(heading()).not.toBe(first));
      else {
        await new Promise((r) => setTimeout(r, 300));
        expect(heading()).toBe(first);
      }
    } finally {
      layout.phone = false;
      cleanup();
    }
  }
});

test("a week the school does not show says so inside the grid, with Try again", async () => {
  await api.commands.connectUntis("my-school.webuntis.com", "my-school", "anna", "secret");
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "WebUntis" }));
  const pane = within(await screen.findByRole("tabpanel", { name: "WebUntis" }));
  await pane.findByRole("button", { name: /Monday, 08:00/ }, { timeout: 3000 });
  // Long enough for the neighbors to be fetched, so that the next failure is this one.
  await new Promise((r) => setTimeout(r, 1200));
  controls.failNext("untisWeek", "untis_not_allowed");
  await fireEvent.click(pane.getByRole("button", { name: "Previous week" }));
  await fireEvent.click(pane.getByRole("button", { name: "Previous week" }));
  expect(await pane.findByText("View restricted", {}, { timeout: 3000 })).toBeTruthy();
  expect(pane.getByRole("button", { name: "Try again" })).toBeTruthy();
  expect(pane.getByText("08:00")).toBeTruthy(); // the grid stays
});

test("the app opens on the tab chosen as startup tab, on PC and phone", async () => {
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    await fireEvent.change(await screen.findByLabelText("Startup tab"), { target: { value: "calendar" } });
    for (const phone of [false, true]) {
      cleanup();
      layout.phone = phone;
      view.left = undefined;
      render(App);
      const tab = await screen.findByRole("tab", { name: "Calendar" });
      await waitFor(() => expect(tab.getAttribute("aria-selected")).toBe("true"));
    }
  } finally {
    layout.phone = false;
    view.left = undefined;
    chooseStartTab("manage");
    localStorage.removeItem("startTab");
  }
});

test("one's own WebUntis subjects can be added as color presets", async () => {
  await api.commands.connectUntis("my-school.webuntis.com", "my-school", "anna", "secret");
  render(App);
  // On a PC the presets are in Manage.
  await fireEvent.click(await screen.findByText(/presets/i, { selector: "summary" }));
  await fireEvent.click(screen.getByRole("button", { name: "Add my subjects from WebUntis" }));
  expect(await screen.findByText(/^Added \d+ presets?\.$/, {}, { timeout: 3000 })).toBeTruthy();
  const names = (await api.commands.listPresets()).map((p) => p.name);
  expect(names).toContain("Physik Q11");
  await fireEvent.click(screen.getByRole("button", { name: "Add my subjects from WebUntis" }));
  expect(await screen.findByText("Your subjects all have a preset already.", {}, { timeout: 3000 })).toBeTruthy();
});

test("switching reminders on asks for notifications, and a test can be sent", async () => {
  const allow = vi.spyOn(notifier, "allowNotifications").mockResolvedValue("denied");
  const send = vi.spyOn(notifier, "notify").mockResolvedValue();
  try {
    chooseReminders(false);
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    await fireEvent.click(screen.getByRole("checkbox", { name: "Reminders" }));
    expect(await screen.findByText(/Notifications are not allowed/)).toBeTruthy();

    allow.mockResolvedValue("granted");
    send.mockClear();
    await fireEvent.click(screen.getByRole("button", { name: "Send test notification" }));
    await waitFor(() => expect(send).toHaveBeenCalledWith("Homeroom", "Notifications work."));
    expect(screen.queryByText(/Notifications are not allowed/)).toBeNull();
  } finally {
    chooseReminders(false);
    allow.mockRestore();
    send.mockRestore();
  }
});

test("keeping it running can be switched on, unless there is no tray", async () => {
  const spy = vi.spyOn(api.commands, "setKeepRunning");
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    const box = screen.getByRole("checkbox", { name: "Keep running when closed" }) as HTMLInputElement;
    expect(box.checked).toBe(false);
    await fireEvent.click(box);
    await waitFor(() => expect(spy).toHaveBeenCalledWith(true, "Open Homeroom", "Quit"));
    await waitFor(() => expect(localStorage.getItem("keepRunning")).toBe("on"));

    await fireEvent.click(box);
    spy.mockResolvedValue(false);
    await fireEvent.click(box);
    expect(await screen.findByText(/No tray icon could be made/)).toBeTruthy();
    expect(box.checked).toBe(false);
    expect(localStorage.getItem("keepRunning")).toBe("off");
  } finally {
    storeKeepRunning(false);
    spy.mockRestore();
  }
});

test("start at login shows what the system has, and says when it cannot be changed", async () => {
  const spy = vi.spyOn(api.commands, "autostart");
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    const box = screen.getByRole("checkbox", { name: "Start at login" }) as HTMLInputElement;
    await fireEvent.click(box);
    await waitFor(() => expect(spy).toHaveBeenCalledWith(true));
    expect(box.checked).toBe(true);

    spy.mockResolvedValue(true);
    await fireEvent.click(box);
    expect(await screen.findByText("Start at login could not be changed.")).toBeTruthy();
    expect(box.checked).toBe(true);
  } finally {
    spy.mockRestore();
    await api.commands.autostart(false);
  }
});

test("without the tray, a start at login shows the window", async () => {
  const show = vi.spyOn(api.commands, "showWindow");
  try {
    render(App);
    await waitFor(() => expect(show).toHaveBeenCalled());
  } finally {
    show.mockRestore();
  }
});

test("syncing in the background is offered on a phone with Android only", async () => {
  const agent = vi.spyOn(navigator, "userAgent", "get");
  const spy = vi.spyOn(api.commands, "backgroundSync");
  const allow = vi.spyOn(notifier, "allowNotifications").mockResolvedValue("denied");
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    expect(screen.queryByRole("checkbox", { name: "Sync in the background" })).toBeNull();
  } finally {
    cleanup();
  }
  agent.mockReturnValue("Mozilla/5.0 (Linux; Android 15)");
  try {
    render(App);
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    const box = (await screen.findByRole("checkbox", { name: "Sync in the background" })) as HTMLInputElement;
    await fireEvent.click(box);
    await waitFor(() =>
      expect(spy).toHaveBeenCalledWith(true, "Homeroom is syncing", "Keeps your tasks up to date.", "Stop"),
    );
    expect(await screen.findByText(/Notifications are not allowed/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Open app settings" })).toBeTruthy();
    // Stopped from the notification, while the app was away.
    await api.commands.backgroundSync(false, "", "", "");
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() => expect(box.checked).toBe(false));
    await fireEvent.click(box);
    await fireEvent.click(box);
    await waitFor(() => expect(spy).toHaveBeenLastCalledWith(false, expect.any(String), expect.any(String), expect.any(String)));
  } finally {
    cleanup();
    await api.commands.backgroundSync(false, "", "", "");
    agent.mockRestore();
    spy.mockRestore();
    allow.mockRestore();
  }
});

test("on Android the core is told whether to remind and how dates are written", async () => {
  const agent = vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Linux; Android 15)");
  const spy = vi.spyOn(api.commands, "setReminderOptions");
  const allow = vi.spyOn(notifier, "allowNotifications").mockResolvedValue("granted");
  try {
    chooseReminders(false);
    render(App);
    await waitFor(() => expect(spy).toHaveBeenCalledWith(false, "system"));
    await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
    await fireEvent.click(screen.getByRole("checkbox", { name: "Reminders" }));
    await waitFor(() => expect(spy).toHaveBeenLastCalledWith(true, "system"));
  } finally {
    chooseReminders(false);
    agent.mockRestore();
    spy.mockRestore();
    allow.mockRestore();
  }
});

test("new items can be set to notify at their start on all devices", async () => {
  const { use } = await manage();
  const add = use("Add task");
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  await fireEvent.click(screen.getByRole("checkbox", { name: "Notify when new items start" }));
  await waitFor(async () => expect(await api.commands.getNotifyOnStart()).toBe(true));
  try {
    await fireEvent.click(screen.getByRole("tab", { name: "Manage" }));
    await add.set("Due date", new Date().toLocaleDateString("sv"));
    await add.set("Due time", "10:00");
    const box = () => screen.getAllByRole("checkbox", { name: "Also notify when it starts" })[0] as HTMLInputElement;
    await waitFor(() => expect(box().checked).toBe(true));
    // Unticked by hand, it stays unticked.
    await fireEvent.click(box());
    await add.set("Due time", "11:00");
    expect(box().checked).toBe(false);
  } finally {
    await api.commands.setNotifyOnStart(false);
  }
});

test("a calendar is previewed and imported", async () => {
  render(App);
  await screen.findByText("Sign the excursion form");
  await fireEvent.click(await screen.findByRole("tab", { name: "Calendar" }));
  await fireEvent.click(screen.getByRole("button", { name: "Import calendar" }));
  const dialog = within(screen.getByRole("dialog", { name: "Import calendar" }));
  const box = dialog.getByRole("textbox");
  await fireEvent.input(box, { target: { value: "hello" } });
  await fireEvent.click(dialog.getByRole("button", { name: "Preview" }));
  expect((await dialog.findByRole("alert")).textContent).toContain("not a calendar");
  await fireEvent.input(box, { target: { value: "https://example.org/school.ics" } });
  await fireEvent.click(dialog.getByRole("button", { name: "Preview" }));
  await dialog.findByText("Sports day");
  expect(dialog.getByRole("status").textContent!.trim()).toBe("2 to import, 1 past");
  await fireEvent.click(dialog.getByRole("checkbox", { name: "Include past events" }));
  await fireEvent.click(dialog.getByRole("button", { name: "Import 3" }));
  await dialog.findByText("3 entries imported.");
  // Undone, and nothing is left of it.
  await fireEvent.click(dialog.getByRole("button", { name: "Undo" }));
  await dialog.findByText("Import undone.");
  expect(await api.commands.listImports()).toEqual([]);
  await fireEvent.click(dialog.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog", { name: "Import calendar" })).toBeNull();
});

test("an imported calendar is grouped and can be deleted", async () => {
  render(App);
  await screen.findByText("Sign the excursion form");
  await fireEvent.click(await screen.findByRole("tab", { name: "Calendar" }));
  const open = async () => {
    await fireEvent.click(screen.getByRole("button", { name: "Import calendar" }));
    return within(screen.getByRole("dialog", { name: "Import calendar" }));
  };
  let dialog = await open();
  const preview = async () => {
    await fireEvent.input(dialog.getByRole("textbox"), { target: { value: "https://example.org/school.ics" } });
    await fireEvent.click(dialog.getByRole("button", { name: "Preview" }));
    await dialog.findByText("Sports day");
  };
  await preview();
  // Without the group first; then the same calendar brings them into one.
  const group = () => dialog.getByRole("checkbox", { name: /Group under one color/ }) as HTMLInputElement;
  expect(group().checked).toBe(true);
  await fireEvent.click(group());
  await fireEvent.click(dialog.getByRole("button", { name: "Import 2" }));
  await dialog.findByText("2 entries imported.");
  await fireEvent.click(dialog.getByRole("button", { name: "Close" }));
  dialog = await open();
  await preview();
  await fireEvent.click(dialog.getByRole("button", { name: "Recolor 2" }));
  await dialog.findByText("0 entries imported. 2 moved to the group's color.");
  // The preset made for it is there at once, for the color choices to show.
  expect(app.presets.map((p) => p.name)).toContain("School holidays");
  await fireEvent.click(dialog.getByRole("button", { name: "Close" }));

  dialog = await open();
  await fireEvent.click(await dialog.findByRole("button", { name: "Delete School holidays" }));
  await fireEvent.click(dialog.getByRole("button", { name: "Delete for good" }));
  await waitFor(() => expect(dialog.queryByText("Imported calendars")).toBeNull());
  expect(app.presets.map((p) => p.name)).not.toContain("School holidays");
});

test("erasing all data asks first", async () => {
  render(App);
  await screen.findByText("Sign the excursion form");
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  const erase = vi.spyOn(api.commands, "eraseAll").mockResolvedValue(null);
  try {
    await fireEvent.click(screen.getByRole("button", { name: "Erase all data…" }));
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(erase).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Erase all data…" }));
    await fireEvent.click(screen.getByRole("button", { name: "Erase everything" }));
    expect(erase).toHaveBeenCalledOnce();
  } finally {
    erase.mockRestore();
  }
});

test("recently deleted can be emptied at once, after asking", async () => {
  const { pane, use } = await manage();
  const add = use("Add task");
  await add.set("Title", "Old");
  await add.click("Add");
  await waitFor(() => expect(add.title().value).toBe(""));
  const lists = within(screen.getByRole("tabpanel", { name: "Tasks/Events" }));
  await fireEvent.click(await lists.findByRole("button", { name: "Trash Old" }));
  await fireEvent.click(pane.getByText(/Recently deleted/));
  const empty = vi.spyOn(api.commands, "emptyTrash").mockResolvedValue(null);
  try {
    await fireEvent.click(await pane.findByRole("button", { name: "Delete all" }));
    expect(empty).not.toHaveBeenCalled();
    await fireEvent.click(pane.getByRole("button", { name: "Sure?" }));
    expect(empty).toHaveBeenCalledWith(false);
  } finally {
    empty.mockRestore();
  }
});

test("a tab moved to the other panel stays open, and editing finds Manage there", async () => {
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Calendar" }));
  const panel = (name: string) => within(screen.getByRole("tablist", { name }));
  try {
    expect(moveTab(false, "manage", "second", 0)).toBeUndefined();
    await waitFor(() => expect(panel("Overview").getByRole("tab", { name: "Manage" })).toBeTruthy());
    expect(panel("Planning").queryByRole("tab", { name: "Manage" })).toBeNull();
    // It is the first of its panel, but Tasks/Events is what was chosen there.
    await fireEvent.click(tab("Devices"));
    await fireEvent.click(tab("Tasks/Events"));
    const lists = within(screen.getByRole("tabpanel", { name: "Tasks/Events" }));
    await fireEvent.click(await lists.findByText("Sign the excursion form"));
    await waitFor(() => expect(chosen("Manage")).toBe(true));
    expect(chosen("Calendar")).toBe(true);
  } finally {
    resetTabs(false);
  }
});

test("without a side panel the main one is alone", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Manage" });
  try {
    moveTab(false, "lists", "hidden", 0);
    moveTab(false, "devices", "first", 0);
    await waitFor(() => expect(screen.queryByRole("tablist", { name: "Overview" })).toBeNull());
    expect(screen.queryByRole("tab", { name: "Tasks/Events" })).toBeNull();
    expect(tab("Devices")).toBeTruthy();
  } finally {
    resetTabs(false);
  }
});

test("tabs are arranged in Settings with the keys on their handles", async () => {
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  const press = (name: string, key: string) =>
    fireEvent.keyDown(screen.getByRole("button", { name: `Move ${name}` }), { key });
  try {
    await press("Notes", "ArrowRight");
    const side = within(screen.getByRole("tablist", { name: "Overview" }));
    expect(side.getByRole("tab", { name: "Notes" })).toBeTruthy();

    await press("Settings", "ArrowLeft");
    expect(screen.getByRole("alert").textContent).toBe("Settings cannot be hidden.");
    await press("Notes", "ArrowLeft");
    await press("Notes", "ArrowLeft");
    expect(screen.queryByRole("tab", { name: "Notes" })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "Reset tabs" }));
    expect(tab("Notes")).toBeTruthy();
  } finally {
    resetTabs(false);
  }
});

test("a tab is dragged to another list", async () => {
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  const list = screen.getByRole("list", { name: "Hidden" });
  const at = { button: 0, pointerId: 1, isPrimary: true };
  document.elementFromPoint = () => list;
  try {
    const item = screen.getByRole("button", { name: "Move Calendar" }).closest("li")!;
    await fireEvent.pointerDown(item, { ...at, clientX: 0, clientY: 0 });
    await fireEvent.pointerMove(window, { ...at, clientX: 50, clientY: 50 });
    await fireEvent.pointerUp(window, { ...at, clientX: 50, clientY: 50 });
    await waitFor(() => expect(screen.queryByRole("tab", { name: "Calendar" })).toBeNull());
    expect(within(list).getByText("Calendar")).toBeTruthy();
  } finally {
    delete (document as { elementFromPoint?: unknown }).elementFromPoint;
    resetTabs(false);
  }
});

test("a phone's bars are arranged, and keep their room", async () => {
  layout.phone = true;
  try {
    render(App);
    await screen.findByRole("tab", { name: "Tasks" });
    expect(moveTab(true, "notes", "second", 0)).toBeUndefined();
    await waitFor(() => expect(screen.queryByRole("tab", { name: "Notes" })).toBeNull());
    await fireEvent.click(screen.getByRole("button", { name: "Notes" }));
    await fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(chosen("Tasks")).toBe(true);
    // Three are in the top bar now.
    expect(moveTab(true, "calendar", "second", 0)).toBe("full");
    expect(moveTab(true, "lists", "hidden", 0)).toBe("fixed");
  } finally {
    layout.phone = false;
    resetTabs(true);
  }
});

test("a calendar from a link is refreshed, a pasted one cannot be", async () => {
  const pasted = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Pasted\r\nBEGIN:VEVENT\r\nSUMMARY:Fair\r\nDTSTART:20991001\r\nEND:VEVENT\r\nEND:VCALENDAR";
  for (const [text, link] of [[pasted, pasted], ["https://example.org/school.ics", "https://example.org/school.ics"]]) {
    const found = await api.commands.previewCalendar(text!);
    await api.commands.importCalendar(found.text, { color: null, preset: null, include_past: false, standard_reminders: false, group: true, link });
  }
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Calendar" }));
  await fireEvent.click(screen.getByRole("button", { name: "Import calendar" }));
  const dialog = within(screen.getByRole("dialog", { name: "Import calendar" }));
  await dialog.findByRole("button", { name: "Refresh School holidays" });
  expect(dialog.queryByRole("button", { name: "Refresh Pasted" })).toBeNull();
  await fireEvent.click(dialog.getByRole("button", { name: "Refresh School holidays" }));
  expect(await dialog.findByText("Nothing new.")).toBeTruthy();
});
