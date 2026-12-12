import { beforeAll, expect, test } from "vitest";

import { controls, mockBackend } from ".";
import { dateKey } from "./time";

const { commands } = mockBackend;
const today = dateKey(new Date());
const later = dateKey(new Date(Date.now() + 60 * 86_400_000));
const events = async () => (await commands.listEvents(today, later, 0, 500)).items;

beforeAll(() => controls.latency(0));

test("startup is ready unless asked to fail", async () => {
  expect((await commands.startupStatus()).ready).toBe(true);
});

test("one date can be moved, cancelled, restored and reset", async () => {
  const lesson = (await events()).find((e) => e.title.startsWith("Sport"))!;
  const find = async () => (await events()).find((e) => e.id === lesson.id && e.date === lesson.date);

  await commands.editOccurrence(lesson.id, lesson.date!, "Sport outside", null, null, null);
  await commands.skipOccurrence(lesson.id, lesson.date!);
  expect(await find()).toBeUndefined();
  expect((await commands.cancelledOccurrences(lesson.id)).map((i) => i.title)).toEqual(["Sport outside"]);

  await commands.restoreOccurrence(lesson.id, lesson.date!);
  expect((await find())?.title).toBe("Sport outside");
  await commands.resetOccurrence(lesson.id, lesson.date!);
  expect((await find())?.changed).toBe(false);
});

test("an edit changes only what it names", async () => {
  const before = (await events()).find((e) => e.title === "Dentist")!;
  await commands.updateEvent(before.id, "Orthodontist", null, null, null);
  const after = await commands.getItem(before.id);
  expect(after.title).toBe("Orthodontist");
  expect(after.when).toEqual(before.when);
  expect(after.end).toEqual(before.end);
});

test("lists come in pages over a range", async () => {
  const all = await commands.listEvents(today, later, 0, 500);
  const second = await commands.listEvents(today, later, 2, 2);
  expect(second.total).toBe(all.total);
  expect(second.items).toEqual(all.items.slice(2, 4));
  await expect(commands.listEvents(later, today, 0, 10)).rejects.toMatchObject({
    code: "invalid_range",
  });
  const open = await commands.listTasks(today, null, null, "open", 0, 500);
  expect(open.items.some((i) => i.done)).toBe(false);
});

test("a pairing attempt can be cancelled", async () => {
  const attempt = commands.pair("SS1SLOWSLOW");
  const refused = expect(attempt).rejects.toMatchObject({ code: "pairing_cancelled" });
  await new Promise((resolve) => setTimeout(resolve, 20));
  await commands.cancelPair();
  await refused;
});
