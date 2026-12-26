// Steps of docs/testing-homeroom.md for the phone, under their numbers there.
// `u` is a `ui` of ../ui-test/steps.mjs; `phone` is what only a phone does:
// `back`, `start`, `home`, `forceStop`, `kill`, `notified`, `now`, `note`.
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
];
