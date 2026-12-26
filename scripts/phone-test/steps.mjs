// Steps of docs/testing-homeroom.md for the phone, under their numbers there.
// `u` is a `ui` of ../ui-test/steps.mjs; `phone` is what only a phone does (see
// run.mjs), and the PC that is paired with it.
// ui/src/walkthrough-phone.test.ts runs them against the stand-in backend.

import { pause } from "../ui-test/steps.mjs";

const two = (n) => String(n).padStart(2, "0");
const tag = () => Math.random().toString(36).slice(2, 6);
const button = (name) => ({ css: "button", name });

async function remindersOn(u) {
  await u.click(button("Settings"));
  const box = { css: 'input[type="checkbox"]', name: "Reminders" };
  if (!(await u.read("checked", box))) await u.click(box);
  await u.until(async () => u.read("checked", box), "reminders did not switch on");
}

/** A task whose reminder, 15 minutes before it, rings `minutes` from now. */
async function dueSoon(u, phone, title, minutes) {
  // The phone's clock, which may not be the computer's.
  const at = new Date((await phone.now()) + (15 + minutes) * 60_000);
  await u.open("Tasks");
  await u.click(button("Add task or event"));
  const form = { css: 'form[aria-label="Add task"]' };
  const field = { css: "input", name: "Title", in: form };
  await u.fill(field, title);
  await u.fill({ css: "input", name: "Due date", in: form }, `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`);
  await u.fill({ css: "input", name: "Due time", in: form }, `${two(at.getHours())}:${two(at.getMinutes())}`);
  // New items start without a reminder. "" is the one 15 minutes before.
  await u.choose({ css: "select:not([disabled])", name: "Reminder", in: form }, "");
  await u.click({ css: "button.submit", in: form });
  // The form closes, back to the list.
  const row = { css: "li", contains: title, in: { css: "#pane-lists" } };
  phone.note(`due ${two(at.getHours())}:${two(at.getMinutes())}, listed as: ${await u.read("text", row)}`);
  // Where the chain breaks, if it does: the core plans, Android takes it over.
  await phone.planned(title);
  await pause(phone.settle * 3);
  phone.note(`alarms Android holds for the app: ${await phone.alarms()}`);
  return at.getTime() - 15 * 60_000;
}

/** Switch "Sync in the background", and give what it was. */
async function background(u, on) {
  await u.click(button("Settings"));
  const box = { css: 'input[type="checkbox"]', name: "Sync in the background" };
  // Read from Android a moment after the screen opens.
  await pause(2500);
  const was = await u.read("checked", box);
  if (was !== on) {
    await u.click(box);
    await u.until(async () => (await u.read("checked", box)) === on, "background sync did not switch");
  }
  return was;
}

/** Wait for the ring of `at`, and say how late it was. */
async function rings(phone, title, at, grace) {
  await phone.notified(title, Math.max(0, at - (await phone.clock())) + grace);
  phone.note(`seen ${Math.max(0, Math.round(((await phone.clock()) - at) / 1000))}s after its time`);
}

/** A reminder while the phone sleeps, forced as deep as adb can. */
async function whileAsleep(u, phone, label, saver) {
  await remindersOn(u);
  await phone.back();
  let was;
  try {
    // The alarm alone must do it, with no process kept alive for syncing.
    was = await background(u, false);
    await phone.back();
    const title = `Ring ${label} ${tag()}`;
    const at = await dueSoon(u, phone, title, 3);
    await close(phone);
    try {
      await phone.sleep(saver);
      await rings(phone, title, at, 90_000);
    } finally {
      await phone.wake();
    }
  } finally {
    await phone.cleanUp(async () => {
      if (was === true) await background(u, true);
    });
  }
}

/** Leave the app as one does, and let Android end it. */
async function close(phone) {
  await phone.home();
  if (!(await phone.kill())) phone.note("the app's process stayed alive (background sync on?)");
}

const notes = { css: 'nav[aria-label="Notes"]' };
const area = { css: "textarea:not([disabled])", name: "Note text" };
const entry = (start) => ({ css: "li button", starts: start, in: notes });

export const phoneSteps = [
  {
    id: "25",
    name: "the test notification arrives",
    async run(u, phone) {
      await remindersOn(u);
      await u.click(button("Send test notification"));
      await phone.notified("Notifications work.", 20_000);
    },
  },
  {
    id: "40",
    name: "going back at once keeps each note's own text",
    async run(u, phone) {
      const [a, b] = [`A-${tag()}`, `B-${tag()}`];
      await u.open("Notes");
      const write = async (text) => {
        await u.fill(area, text);
      };
      const make = async (start) => {
        await u.click(button("New note"));
        await u.until(async () => (await u.read("value", area)) === "", "no empty note");
        await write(`${start} first`);
        await pause(phone.settle);
      };
      await make(a);
      await phone.back();
      await make(b);
      await phone.back();
      const last = {};
      // Type and leave without waiting, then straight into the other one.
      for (const [round, start] of [a, b, a, b].entries()) {
        await u.click(entry(start));
        await u.until(async () => (await u.read("value", area)).startsWith(start), "the other note's text is shown");
        last[start] = `${start} last words ${round}`;
        await write(last[start]);
        await phone.back();
      }
      await pause(phone.settle);
      for (const start of [a, b]) {
        await u.click(entry(start));
        await u.until(async () => (await u.read("value", area)) === last[start], `not "${last[start]}"`);
        await phone.back();
      }
    },
  },
  {
    id: "26",
    name: "a reminder rings with the app closed",
    real: true,
    async run(u, phone) {
      await remindersOn(u);
      await phone.back();
      const title = `Ring closed ${tag()}`;
      await dueSoon(u, phone, title, 3);
      await close(phone);
      await phone.notified(title, 4 * 60_000);
    },
  },
  {
    id: "46",
    name: "after Force stop and opening again, later reminders ring",
    real: true,
    async run(u, phone) {
      await remindersOn(u);
      await phone.back();
      const title = `Ring stopped ${tag()}`;
      await dueSoon(u, phone, title, 4);
      // Android cancels the app's alarms here.
      await phone.forceStop();
      await phone.start();
      await pause(phone.settle * 3);
      await close(phone);
      await phone.notified(title, 5 * 60_000);
    },
  },
  {
    id: "28",
    name: "a change on the PC reaches the closed app, and rings there",
    real: true,
    async run(u, phone) {
      await remindersOn(u);
      await phone.back();
      let was;
      try {
        await u.click(button("Devices"));
        const devices = { css: "#pane-devices" };
        await u.click({ css: "button", name: "Pair: show code", in: devices });
        const code = { css: "textarea", name: "Pairing code", in: devices };
        await u.until(async () => (await u.read("value", code)).startsWith("SS1"), "no pairing code");
        await phone.pc.pair(await u.read("value", code));
        await u.until(async () => (await u.all({ css: "li", contains: "online via", in: devices })).length, "the PC did not come online", 45_000);
        await phone.back();
        was = await background(u, true);
        await phone.home();
        await phone.kill();
        const title = `From the PC ${tag()}`;
        const at = (await phone.clock()) + 3 * 60_000;
        await phone.pc.addTask(title, at + 15 * 60_000);
        await rings(phone, title, at, 2 * 60_000);
      } finally {
        await phone.cleanUp(async () => {
          await phone.unpairPc(u);
          if (was === false) await background(u, false);
        });
      }
    },
  },
  {
    id: "44",
    androidOnly: true,
    name: "a reminder rings with the screen off and the phone asleep",
    real: true,
    async run(u, phone) {
      await whileAsleep(u, phone, "asleep", false);
    },
  },
  {
    id: "45",
    androidOnly: true,
    name: "the same with the battery saver on",
    real: true,
    async run(u, phone) {
      await whileAsleep(u, phone, "saving", true);
    },
  },
  {
    id: "27",
    also: ["29"],
    // Background sync is Android's: the stand-in has no switch for it.
    androidOnly: true,
    name: "after a restart the reminder rings, and the sync notification is back (29)",
    real: true,
    async run(u, phone) {
      await remindersOn(u);
      await phone.back();
      let was;
      try {
        was = await background(u, true);
        await phone.back();
        const title = `Ring restarted ${tag()}`;
        const at = await dueSoon(u, phone, title, 6);
        await phone.home();
        await phone.reboot();
        const missing = [];
        await phone.syncShown(90_000).catch((e) => missing.push(e.message));
        await rings(phone, title, at, 2 * 60_000).catch((e) => missing.push(e.message));
        if (missing.length) throw new Error(missing.join("; "));
      } finally {
        await phone.cleanUp(async () => {
          if (was === false) await background(u, false);
        });
      }
    },
  },
];
