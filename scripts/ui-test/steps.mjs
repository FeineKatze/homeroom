// The one-copy steps of docs/testing-homeroom.md, under their numbers there.
// run.mjs runs them on the real app; ui/src/walkthrough.test.ts against the
// stand-in backend, which keeps them in step with the UI.

const two = (n) => String(n).padStart(2, "0");
/** So many days from today, as `YYYY-MM-DD`. */
const day = (from = 0) => {
  const at = new Date();
  at.setDate(at.getDate() + from);
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
};
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** What the steps do, on top of a driver: `run`, `click`, `type`, `press`. */
export function ui(driver) {
  const all = (spec) => driver.run("all", spec);
  const describe = (spec) => JSON.stringify(spec);
  // An error inside is tried again: the list may have been redrawn under us.
  async function until(check, what, ms = 8000) {
    const end = Date.now() + ms;
    let last = "";
    for (;;) {
      try {
        const found = await check();
        if (found) return found;
      } catch (e) {
        last = ` (${e.message})`;
      }
      if (Date.now() > end) throw new Error(`timed out: ${what}${last}`);
      await pause(100);
    }
  }
  const find = (spec) => until(async () => (await all(spec))[0], `no ${describe(spec)}`);
  const gone = (spec) => until(async () => !(await all(spec)).length, `still there: ${describe(spec)}`);
  const act = (spec, what) =>
    until(async () => {
      const found = (await all(spec))[0];
      if (!found) return false;
      await what(found);
      return true;
    }, `cannot use ${describe(spec)}`);
  const click = (spec) => act(spec, (el) => driver.click(el));
  const fill = (spec, text) => act(spec, (el) => driver.type(el, text, true));
  const read = async (op, spec, extra) => driver.run(op, await find(spec), extra);
  const choose = async (spec, value) => {
    const got = await read("choose", spec, value);
    if (got !== value) throw new Error(`${describe(spec)} cannot be ${value}`);
  };

  const tab = (name) => ({ css: '[role="tab"]', name });
  const open = (name) => click(tab(name));
  const manage = { css: "#pane-manage" };
  const tasks = { css: 'section[aria-label="Tasks"]' };
  const events = { css: 'section[aria-label="Events"]' };
  const row = (list, title) => ({ css: "li", contains: title, in: list });

  /** Add a task or event through its form. */
  async function add(kind, title, { date, repeat } = {}) {
    await open("Manage");
    const form = { css: `form[aria-label="Add ${kind}"]` };
    const field = { css: "input", name: "Title", in: form };
    await fill(field, title);
    if (date) await fill({ css: "input", name: kind === "task" ? "Due date" : "Start date", in: form }, date);
    if (repeat) await choose({ css: "select", name: "Repeat", in: form }, repeat);
    await click({ css: "button.submit", in: form });
    await until(async () => (await read("value", field)) === "", `the ${kind} form did not empty`);
  }

  /** Make sure "Recently deleted" of tasks and events is unfolded. */
  async function openTrash() {
    await open("Manage");
    const summary = { css: "summary", starts: "Recently deleted", in: manage };
    const details = { css: "details[open]", contains: "Recently deleted", in: manage };
    if (!(await all(details)).length) await click(summary);
  }

  return { driver, all, find, gone, click, fill, read, choose, until, tab, open, add, openTrash, manage, tasks, events, row };
}

/** A calendar with two events in the coming weeks. */
const calendar = () => {
  const event = (uid, title, date) =>
    ["BEGIN:VEVENT", `UID:${uid}`, `SUMMARY:${title}`, `DTSTART;VALUE=DATE:${date.replaceAll("-", "")}`, "END:VEVENT"].join("\r\n");
  return ["BEGIN:VCALENDAR", "VERSION:2.0", "X-WR-CALNAME:Walkthrough", event("one", "Imported fair", day(7)), event("two", "Imported trip", day(9)), "END:VCALENDAR", ""].join("\r\n");
};

const dialog = { css: '[role="dialog"]' };
const button = (name, within = dialog) => ({ css: "button", name, in: within });

async function preview(u) {
  await u.open("Calendar");
  await u.click({ css: "button", name: "Import calendar" });
  await u.fill({ css: "textarea", in: dialog }, calendar());
  await u.click(button("Preview"));
}

async function importIt(u) {
  await preview(u);
  await u.click(button("Import 2"));
  await u.find({ css: '[role="status"]', contains: "2 entries imported", in: dialog });
}

export const steps = [
  {
    id: "4",
    name: "what was added is still there after a restart",
    async run(u, driver) {
      await u.add("task", "Kept task", { date: day(1) });
      await u.add("event", "Kept event", { date: day(2) });
      await driver.restart();
      await u.find(u.row(u.tasks, "Kept task"));
      await u.find(u.row(u.events, "Kept event"));
    },
  },
  {
    id: "6",
    name: "ticking a daily task shows the next day's",
    async run(u, driver) {
      await u.add("task", "Daily task", { date: day(), repeat: "FREQ=DAILY" });
      const rows = u.row(u.tasks, "Daily task");
      const before = await u.read("text", rows);
      await u.click({ css: 'input[type="checkbox"]', name: "Done: Daily task", in: u.tasks });
      await u.until(async () => {
        for (const found of await u.all(rows)) {
          if ((await driver.run("text", found)) !== before) return true;
        }
        return false;
      }, "no row for another day");
    },
  },
  {
    id: "7",
    name: "a skipped date of a weekly event is gone",
    async run(u, driver) {
      await u.add("event", "Weekly event", { date: day(1), repeat: "FREQ=WEEKLY" });
      const rows = u.row(u.events, "Weekly event");
      const first = await u.read("text", rows);
      await u.click({ css: "button", name: "skip", in: rows });
      await u.until(async () => {
        const texts = [];
        for (const found of await u.all(rows)) texts.push(await driver.run("text", found));
        return texts.length && !texts.includes(first);
      }, "the skipped date is still listed");
    },
  },
  {
    id: "9",
    name: "a trashed task can be restored",
    async run(u) {
      await u.add("task", "Trashed task");
      await u.click({ css: "button", name: "Trash Trashed task", in: u.tasks });
      await u.gone(u.row(u.tasks, "Trashed task"));
      await u.openTrash();
      await u.click({ css: "button", name: "Restore Trashed task", in: u.manage });
      await u.find(u.row(u.tasks, "Trashed task"));
    },
  },
  {
    id: "10",
    name: "Delete all removes the trash for good",
    async run(u, driver) {
      for (const title of ["First gone", "Second gone"]) {
        await u.add("task", title);
        await u.click({ css: "button", name: `Trash ${title}`, in: u.tasks });
        await u.gone(u.row(u.tasks, title));
      }
      await u.openTrash();
      await u.click({ css: "button", name: "Delete all", in: u.manage });
      await u.click({ css: "button.all", name: "Sure?", in: u.manage });
      await u.gone(u.row(u.manage, "First gone"));
      await driver.restart();
      await u.openTrash();
      for (const title of ["First gone", "Second gone"]) await u.gone(u.row(u.manage, title));
    },
  },
  {
    id: "12",
    name: "the calendar changes month and adds on a chosen day",
    async run(u) {
      await u.open("Calendar");
      const heading = { css: "#pane-calendar h2" };
      const month = await u.read("text", heading);
      await u.click({ css: "button", name: "Next month", in: { css: "#pane-calendar" } });
      await u.until(async () => (await u.read("text", heading)) !== month, "the month did not change");
      await u.click({ css: "button", name: "Today", in: { css: "#pane-calendar" } });
      await u.until(async () => (await u.read("text", heading)) === month, "Today did not come back");
      const adds = { css: '#pane-calendar button[aria-label^="Add on "]' };
      await u.find(adds);
      const plus = (await u.all(adds))[10];
      const date = (await u.driver.run("name", plus)).replace("Add on ", "");
      await u.driver.click(plus);
      const due = { css: "input", name: "Due date", in: { css: 'form[aria-label="Add task"]' } };
      await u.until(async () => (await u.read("value", due)) === date, `the due date is not ${date}`);
      await u.fill({ css: "input", name: "Title", in: { css: 'form[aria-label="Add task"]' } }, "From calendar");
      await u.click({ css: "button.submit", in: { css: 'form[aria-label="Add task"]' } });
      await u.find({ css: "#pane-calendar", contains: "From calendar" });
    },
  },
  {
    id: "14",
    name: "a calendar's color preset colors all its entries",
    async run(u) {
      await importIt(u);
      await u.click(button("Close"));
      await u.open("Manage");
      await u.click({ css: "summary", starts: "Color presets", in: u.manage });
      await u.choose({ css: "input", name: "Color of Walkthrough", in: u.manage }, "#ff0000");
      for (const title of ["Imported fair", "Imported trip"]) {
        await u.until(async () => (await u.read("style", u.row(u.events, title), "--bar")) === "#ff0000", `${title} is not red`);
      }
    },
  },
  {
    id: "16",
    name: "pasted text imports once, without a Refresh button",
    async run(u) {
      await importIt(u);
      await u.click(button("Close"));
      await u.find(u.row(u.events, "Imported fair"));
      await preview(u);
      await u.find({ css: '[role="status"]', contains: "2 already imported", in: dialog });
      await u.click(button("Back"));
      await u.find(button("Delete Walkthrough"));
      await u.gone(button("Refresh Walkthrough"));
    },
  },
  {
    id: "17",
    name: "Undo and Delete remove an imported calendar",
    async run(u) {
      await importIt(u);
      await u.click(button("Undo"));
      await u.find({ css: '[role="status"]', contains: "Import undone", in: dialog });
      await u.click(button("Close"));
      await u.gone(u.row(u.events, "Imported fair"));
      await importIt(u);
      await u.click(button("Close"));
      await u.click({ css: "button", name: "Import calendar" });
      await u.click(button("Delete Walkthrough"));
      await u.click(button("Delete for good"));
      await u.gone(u.row(u.events, "Imported fair"));
    },
  },
  {
    id: "18",
    name: "without a login there is no WebUntis tab",
    async run(u) {
      await u.find(u.tab("Manage"));
      await u.gone(u.tab("WebUntis"));
    },
  },
  {
    id: "34",
    name: "settings apply and are kept after a restart",
    async run(u, driver) {
      const setting = (name) => ({ css: "select", starts: name, in: { css: "#pane-settings" } });
      await u.open("Settings");
      await u.choose(setting("Date format"), "DD/MM/YYYY");
      await u.choose(setting("Theme"), "dark");
      await u.choose(setting("Week starts on"), "0");
      await u.choose(setting("Startup tab"), "calendar");
      await u.until(async () => (await driver.run("theme")) === "dark", "not dark");
      await driver.restart();
      await u.until(async () => (await u.read("attribute", u.tab("Calendar"), "aria-selected")) === "true", "did not start on Calendar");
      if ((await driver.run("theme")) !== "dark") throw new Error("the theme was not kept");
      await u.open("Settings");
      for (const [name, value] of [["Date format", "DD/MM/YYYY"], ["Week starts on", "0"]]) {
        if ((await u.read("value", setting(name))) !== value) throw new Error(`${name} was not kept`);
      }
    },
  },
  {
    id: "35",
    name: "a tab moves to the other panel and Reset brings it back",
    async run(u, driver) {
      const notes = (panel) => ({ ...u.tab("Notes"), in: { css: `section[aria-label="${panel}"]` } });
      await u.open("Settings");
      await driver.press(await u.find({ css: "button", name: "Move Notes" }), "ArrowRight");
      await u.find(notes("Overview"));
      await u.click({ css: "button", name: "Reset tabs" });
      await u.find(notes("Planning"));
    },
  },
  {
    id: "36",
    name: "screenshots of every tab, light and dark, wide and narrow",
    async run(u, driver) {
      await u.add("task", "A task with a rather long title, to see where it is cut off", { date: day(1) });
      await u.add("event", "An event", { date: day(2), repeat: "FREQ=WEEKLY" });
      for (const theme of ["light", "dark"]) {
        for (const [width, height] of [[1280, 720], [640, 560]]) {
          await driver.resize(width, height);
          await u.open("Settings");
          await u.choose({ css: "select", starts: "Theme", in: { css: "#pane-settings" } }, theme);
          for (const name of ["Manage", "Calendar", "Notes", "Settings", "Devices"]) {
            await u.open(name);
            await pause(300);
            await driver.screenshot(`${theme}-${width}-${name.toLowerCase()}`);
          }
        }
      }
    },
  },
  {
    id: "39",
    name: "Erase all data removes tasks and events",
    async run(u) {
      await u.add("task", "Erased task", { date: day(1) });
      await u.add("event", "Erased event", { date: day(2) });
      await u.open("Settings");
      await u.click({ css: "button", name: "Erase all data…" });
      await u.click({ css: "button", name: "Erase everything" });
      await u.gone(u.row(u.tasks, "Erased task"));
      await u.gone(u.row(u.events, "Erased event"));
    },
  },
  {
    id: "41",
    name: "switching notes while typing keeps each note's own text",
    async run(u, driver) {
      const list = { css: 'nav[aria-label="Notes"]' };
      const entry = (starts) => ({ css: "li button", starts, in: list });
      // Disabled until the note is loaded, and typing before that is lost.
      const area = { css: "textarea:not([disabled])", name: "Note text" };
      await u.open("Notes");
      for (const text of ["alpha", "beta"]) {
        await u.click({ css: "button", name: "+ New", in: list });
        await u.until(async () => (await u.read("value", area)) === "", "no empty note");
        await u.fill(area, text);
        await u.find(entry(text));
      }
      await u.click(entry("alpha"));
      await u.until(async () => (await u.read("value", area)) === "alpha", "alpha did not open");
      await driver.type(await u.find(area), " and more", false);
      await u.click(entry("beta"));
      await u.until(async () => (await u.read("value", area)) === "beta", "beta has other text");
      await pause(1500);
      await u.click(entry("alpha"));
      await u.until(async () => (await u.read("value", area)) === "alpha and more", "alpha lost its last words");
    },
  },
];
