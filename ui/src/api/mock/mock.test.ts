import { beforeAll, expect, test } from "vitest";

import { controls, mockBackend } from ".";
import { dateKey } from "./time";

const { commands } = mockBackend;
const today = dateKey(new Date());
const events = async () => (await commands.snapshot(today)).events;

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
