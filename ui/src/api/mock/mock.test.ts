import { beforeAll, expect, test } from "vitest";

import { controls, mockBackend } from ".";
import { dateKey } from "./time";

const { commands } = mockBackend;
const today = dateKey(new Date());
const later = dateKey(new Date(Date.now() + 60 * 86_400_000));
const events = async () =>
  (await commands.listEvents(today, later, 0, 500)).items;

beforeAll(() => controls.latency(0));

test("startup is ready unless asked to fail", async () => {
  expect((await commands.startupStatus()).ready).toBe(true);
});

test("one date can be moved, cancelled, restored and reset", async () => {
  const lesson = (await events()).find((e) => e.title.startsWith("Sport"))!;
  const find = async () =>
    (await events()).find((e) => e.id === lesson.id && e.date === lesson.date);

  await commands.editOccurrence(
    lesson.id,
    lesson.date!,
    "Sport outside",
    null,
    null,
    null,
    null,
    null,
    null,
  );
  await commands.skipOccurrence(lesson.id, lesson.date!);
  expect(await find()).toBeUndefined();
  expect(
    (await commands.cancelledOccurrences(lesson.id)).map((i) => i.title),
  ).toEqual(["Sport outside"]);

  await commands.restoreOccurrence(lesson.id, lesson.date!);
  expect((await find())?.title).toBe("Sport outside");
  await commands.resetOccurrence(lesson.id, lesson.date!);
  expect((await find())?.changed).toBe(false);
});

test("an edit changes only what it names", async () => {
  const before = (await events()).find((e) => e.title === "Dentist")!;
  await commands.updateEvent(
    before.id,
    "Orthodontist",
    null,
    null,
    null,
    null,
    null,
    null,
  );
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
  const attempt = commands.pair("HR1SLOWSLOW");
  const refused = expect(attempt).rejects.toMatchObject({
    code: "pairing_cancelled",
  });
  await new Promise((resolve) => setTimeout(resolve, 20));
  await commands.cancelPair();
  await refused;
});

test("color and description", async () => {
  await commands.addTask("Painted", null, null, "UTC", null, null, null);
  const find = async () =>
    (await commands.listTasks(today, null, null, "all", 0, 500)).items.find(
      (i) => i.title === "Painted",
    )!;
  const { id, color } = await find();
  expect(color).toBe("#808080");
  await commands.updateTask(id, null, null, null, "#FF8800", "Glue", null);
  expect(await find()).toMatchObject({ color: "#ff8800", description: "Glue" });
  await commands.updateTask(id, null, null, null, "", "", null);
  expect(await find()).toMatchObject({ color: "#808080", description: null });
  await expect(
    commands.updateTask(id, null, null, null, "red", null, null),
  ).rejects.toMatchObject({
    code: "invalid_color",
  });
});

test("presets color what follows them", async () => {
  const preset = await commands.addPreset(null, "#AA0000");
  await commands.addTask("Sheet", null, null, "UTC", null, null, preset);
  const find = async () =>
    (await commands.listTasks(today, null, null, "all", 0, 500)).items.find(
      (i) => i.title === "Sheet",
    )!;
  expect(await find()).toMatchObject({ color: "#aa0000", preset });
  await commands.updatePreset(preset, "Art", "#00aa00");
  expect(await find()).toMatchObject({ color: "#00aa00", preset });
  await commands.deletePreset(preset);
  expect(await find()).toMatchObject({ color: "#00aa00", preset: null });
});

test("notes: saving from an old version keeps what arrived, deleting is undoable", async () => {
  const id = await commands.addNote("Shared", null, null);
  const open = await commands.getNote(id);
  controls.remoteNote("Shared", "from the phone");
  const saved = await commands.saveNote(id, "typed here\n", open.version);
  expect(saved.note.text).toBe("typed here\nfrom the phone\n");
  // Still typing: saving from `base` keeps the other line once.
  const again = await commands.saveNote(id, "typed here, more\n", saved.base);
  expect(again.note.text).toBe("typed here, more\nfrom the phone\n");

  await commands.deleteNote(id);
  expect((await commands.listNotes(true)).map((n) => n.id)).toContain(id);
  await commands.restoreNote(id);
  expect((await commands.listNotes(false)).map((n) => n.id)).toContain(id);
});

test("WebUntis: set up, a week as Monday to Friday, offline shows the saved week, disconnect forgets", async () => {
  controls.reset();
  controls.latency(0);
  expect(await commands.getUntis()).toBeNull();
  await expect(commands.untisWeek("2026-12-16", false)).rejects.toMatchObject({
    code: "untis_not_set_up",
  });
  await expect(
    commands.connectUntis(
      "my-school.webuntis.com",
      "my-school",
      "anna",
      "wrong",
    ),
  ).rejects.toMatchObject({
    code: "untis_login_failed",
  });
  expect(await commands.getUntis()).toBeNull();

  await commands.connectUntis(
    " my-school.webuntis.com ",
    "my-school",
    "anna",
    "secret",
  );
  expect(await commands.getUntis()).toEqual({
    server: "my-school.webuntis.com",
    school: "my-school",
    user: "anna",
  });
  expect(await commands.untisCachedWeek("2026-12-16", false)).toBeNull();

  const fresh = await commands.untisWeek("2026-12-16", false); // a Wednesday
  expect(fresh.stale).toBe(false);
  expect(fresh.table.days.map((d) => d.date)).toEqual([
    "2026-12-14",
    "2026-12-15",
    "2026-12-16",
    "2026-12-17",
    "2026-12-18",
  ]);
  expect((await commands.untisCachedWeek("2026-12-18", false))?.week_start).toBe(
    "2026-12-14",
  );

  controls.untisOffline(true);
  expect((await commands.untisWeek("2026-12-14", false)).stale).toBe(true);
  await expect(commands.untisWeek("2026-12-21", false)).rejects.toMatchObject({
    code: "untis_unavailable",
  });

  await commands.disconnectUntis();
  expect(await commands.getUntis()).toBeNull();
  expect(await commands.untisCachedWeek("2026-12-14", false)).toBeNull();
  controls.reset();
  controls.latency(0);
});
