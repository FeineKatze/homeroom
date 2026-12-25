// The steps of docs/testing-homeroom.md that need two copies, under their numbers
// there with a "p" (pair) before. `a` and `b` are each a `ui` of steps.mjs.
import { day, pause } from "./steps.mjs";

/** Long enough for two copies to find each other again. */
const SYNC = 45000;

const devices = { css: "#pane-devices" };
const online = { css: "li", contains: "online via", in: devices };
const code = { css: "textarea", name: "Pairing code", in: devices };
const button = (name) => ({ css: "button", name, in: devices });

/** Show a code on `a`, enter it on `b`, and wait until they see each other. */
export async function pair(a, b) {
  await a.open("Devices");
  await b.open("Devices");
  await a.click(button("Pair: show code"));
  await a.until(async () => (await a.read("value", code)).startsWith("SS1"), "no pairing code");
  const shown = await a.read("value", code);
  await b.click(button("Pair: enter code"));
  await b.choose(code, shown);
  await b.click(button("Pair"));
  await b.until(async () => (await b.all({ css: '[role="status"]', starts: "Paired with", in: devices })).length, "not paired", SYNC);
  for (const u of [a, b]) {
    await u.until(async () => (await u.all(online)).length, "not online", SYNC);
    // Back to the lists, which the steps look into.
    await u.open("Tasks/Events");
  }
}

const synced = (u, spec, what) => u.until(async () => (await u.all(spec)).length, what, SYNC);
const vanished = (u, spec, what) => u.until(async () => !(await u.all(spec)).length, what, SYNC);

/** The texts of all elements that match. */
async function texts(u, spec) {
  const found = [];
  for (const el of await u.all(spec)) found.push(await u.driver.run("text", el));
  return found;
}

/** Quit `b`, let `onA` happen, quit `a`, let `onB` happen, then run both. */
async function apart(a, b, onA, onB) {
  await b.driver.close();
  await onA();
  await a.driver.close();
  await b.driver.open();
  await onB();
  await a.driver.open();
}

const ticks = { css: 'input[type="checkbox"]' };
const notes = { css: 'nav[aria-label="Notes"]' };
const area = { css: "textarea:not([disabled])", name: "Note text" };

export const twoSteps = [
  {
    id: "p3",
    name: "two copies pair by code and find each other again after a restart",
    real: true,
    async run(a, b, pairUp) {
      await a.add("task", "Before pairing");
      await pairUp();
      await synced(b, b.row(b.tasks, "Before pairing"), "the task did not arrive");
      await a.driver.restart();
      await b.driver.restart();
      for (const u of [a, b]) {
        await u.open("Devices");
        await synced(u, online, "not online again");
        await u.open("Tasks/Events");
        await u.find(u.row(u.tasks, "Before pairing"));
      }
    },
  },
  {
    id: "p6",
    name: "a tick of a daily task reaches the other copy",
    async run(a, b, pairUp) {
      await pairUp();
      await a.add("task", "Shared daily", { date: day(), repeat: "FREQ=DAILY" });
      await synced(b, b.row(b.tasks, "Shared daily"), "the task did not arrive");
      await a.click({ ...ticks, name: "Done: Shared daily", in: a.tasks });
      const rows = b.row(b.tasks, "Shared daily");
      await b.until(async () => {
        const boxes = await b.all({ ...ticks, in: rows });
        if (boxes.length !== 2) return false;
        return (await b.driver.run("checked", boxes[0])) && !(await b.driver.run("checked", boxes[1]));
      }, "not ticked, or no next day", SYNC);
    },
  },
  {
    id: "p7",
    name: "a skipped date of a weekly event is gone on both",
    async run(a, b, pairUp) {
      await pairUp();
      await a.add("event", "Shared weekly", { date: day(1), repeat: "FREQ=WEEKLY" });
      await synced(b, b.row(b.events, "Shared weekly"), "the event did not arrive");
      const rows = a.row(a.events, "Shared weekly");
      const first = (await texts(a, rows))[0];
      await a.click({ css: "button", name: "skip", in: rows });
      for (const u of [a, b]) {
        await u.until(async () => {
          const now = await texts(u, u.row(u.events, "Shared weekly"));
          return now.length && !now.includes(first);
        }, "the skipped date is still listed", SYNC);
      }
    },
  },
  {
    id: "p8",
    name: "ticks of different dates made apart are both kept",
    async run(a, b, pairUp) {
      await pairUp();
      await a.add("task", "Apart daily", { date: day(-1), repeat: "FREQ=DAILY" });
      await synced(b, b.row(b.tasks, "Apart daily"), "the task did not arrive");
      const rows = (u) => u.row(u.tasks, "Apart daily");
      const tick = async (u, pick) => {
        await u.find({ ...ticks, in: rows(u) });
        await u.driver.click((await u.all({ ...ticks, in: rows(u) })).at(pick));
        await pause(800);
      };
      // Yesterday's on one (it then leaves the list), today's on the other.
      await apart(a, b, () => tick(a, 0), () => tick(b, -1));
      for (const u of [a, b]) {
        await u.until(async () => {
          const boxes = await u.all({ ...ticks, in: rows(u) });
          if (boxes.length !== 2) return false;
          return (await u.driver.run("checked", boxes[0])) && !(await u.driver.run("checked", boxes[1]));
        }, "one of the ticks is missing", SYNC);
      }
    },
  },
  {
    id: "p10",
    name: "Delete all on one copy empties the other's too",
    async run(a, b, pairUp) {
      await pairUp();
      const titles = ["Shared gone one", "Shared gone two"];
      for (const title of titles) {
        await a.add("task", title);
        await synced(b, b.row(b.tasks, title), `${title} did not arrive`);
        await a.click({ css: "button", name: `Trash ${title}`, in: a.tasks });
        await vanished(b, b.row(b.tasks, title), `${title} is not trashed there`);
      }
      await a.openTrash();
      await a.click({ css: "button", name: "Delete all", in: a.manage });
      await a.click({ css: "button.all", name: "Sure?", in: a.manage });
      await b.openTrash();
      for (const title of titles) await vanished(b, b.row(b.manage, title), `${title} is still in the trash`);
    },
  },
  {
    id: "p11",
    name: "a checklist edited on both copies apart keeps both changes",
    // Only two copies merge: the stand-in's second edit replaces the first.
    merges: true,
    async run(a, b, pairUp) {
      await pairUp();
      const entry = { css: "li button", starts: "- one", in: notes };
      const write = async (u, text) => {
        await u.choose(area, text);
        await pause(1500);
      };
      const open = async (u) => {
        await u.open("Notes");
        await synced(u, entry, "the note did not arrive");
        await u.click(entry);
        await u.until(async () => (await u.read("value", area)).startsWith("- one"), "the note did not open");
      };
      await a.open("Notes");
      await a.click({ css: "button", name: "+ New", in: notes });
      await a.until(async () => (await a.read("value", area)) === "", "no empty note");
      await write(a, "- one\n- two");
      await open(b);
      await apart(
        a,
        b,
        async () => {
          await open(a);
          await write(a, "- one, done\n- two");
        },
        async () => {
          await open(b);
          await write(b, "- one\n- two\n- three");
        },
      );
      for (const u of [a, b]) {
        await open(u);
        await u.until(async () => (await u.read("value", area)) === "- one, done\n- two\n- three", "a change is missing", SYNC);
      }
    },
  },
  {
    id: "p38",
    name: "a revoked copy gets and sends nothing any more",
    real: true,
    async run(a, b, pairUp) {
      await pairUp();
      await a.open("Devices");
      await a.click({ css: "summary", name: "Manage", in: devices });
      await a.click(button("Revoke"));
      await a.click(button("Click again: permanent, on all devices"));
      await synced(a, { css: "li", contains: "revoked", in: devices }, "not shown as revoked");
      // The revoked copy is told, and sent nothing else.
      await synced(b, { css: '[role="alert"]', contains: "This device has been revoked" }, "no warning on the revoked copy");
      await a.open("Tasks/Events");
      await b.open("Devices");
      await vanished(b, online, "the revoked copy is still online");
      await b.open("Tasks/Events");
      await a.add("task", "After revoking");
      await b.add("task", "From the revoked one");
      await pause(8000);
      if ((await b.all(b.row(b.tasks, "After revoking"))).length) throw new Error("the revoked copy got a new task");
      if ((await a.all(a.row(a.tasks, "From the revoked one"))).length) throw new Error("the revoked copy sent a task");
    },
  },
  {
    id: "p39",
    name: "Erase all data empties both copies, which stay paired",
    async run(a, b, pairUp) {
      await pairUp();
      await a.add("task", "Shared erased", { date: day(1) });
      await synced(b, b.row(b.tasks, "Shared erased"), "the task did not arrive");
      await a.open("Settings");
      await a.click({ css: "button", name: "Erase all data…" });
      await a.click({ css: "button", name: "Erase everything" });
      for (const u of [a, b]) await vanished(u, u.row(u.tasks, "Shared erased"), "the task is still there");
      await b.open("Devices");
      await b.find({ css: "li", in: devices });
    },
  },
  {
    id: "p50",
    name: "a series split on one copy keeps a date deleted on the other",
    async run(a, b, pairUp) {
      await pairUp();
      await a.add("event", "Split series", { date: day(1), repeat: "FREQ=WEEKLY" });
      await synced(b, b.row(b.events, "Split series"), "the event did not arrive");
      const rows = (u) => u.row(u.events, "Split series");
      let skipped;
      await apart(
        a,
        b,
        async () => {
          // From the second date on: daily.
          await a.until(async () => (await a.all(rows(a))).length > 2, "not listed");
          await a.driver.click((await a.all({ css: "button.text", in: rows(a) }))[1]);
          await a.click({ css: "button", name: "All dates", in: a.manage });
          const form = { css: 'form[aria-label="Edit event"]' };
          // Disabled until the series is loaded, which would undo the choice.
          await a.choose({ css: "select:not([disabled])", name: "Repeat", in: form }, "FREQ=DAILY");
          await a.click({ css: "button.submit:not([disabled])", in: form });
          await a.gone(form);
          await pause(800);
        },
        async () => {
          await b.until(async () => (await b.all(rows(b))).length > 2, "not listed");
          skipped = (await texts(b, rows(b)))[1];
          await b.driver.click((await b.all({ css: "button", name: "skip", in: rows(b) }))[1]);
          await pause(800);
        },
      );
      for (const u of [a, b]) {
        let now = [];
        await u.until(async () => {
          now = await texts(u, rows(u));
          return now.length > 2 && !now.includes(skipped);
        }, "the deleted date is back", SYNC);
        if (new Set(now).size !== now.length) throw new Error(`a date is listed twice: ${now.join(" | ")}`);
      }
    },
  },
];
