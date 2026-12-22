import { expect, test } from "vitest";

import { mockBackend } from "./mock";

const file = [
  "BEGIN:VCALENDAR",
  "BEGIN:VEVENT",
  "UID:a",
  "SUMMARY:Holiday",
  "DTSTART;VALUE=DATE:20991224",
  "END:VEVENT",
  "END:VCALENDAR",
].join("\r\n");

test("the mock previews a calendar and imports it once", async () => {
  const api = mockBackend.commands;
  const preview = await api.previewCalendar(file);
  expect(preview.entries.map((e) => [e.title, e.known])).toEqual([["Holiday", false]]);
  const options = { include_past: false, standard_reminders: false };
  expect(await api.importCalendar(preview.text, options)).toMatchObject({ added: 1, known: 0, past: 0 });
  expect(await api.importCalendar(preview.text, options)).toMatchObject({ added: 0, known: 1, past: 0 });
  expect((await api.previewCalendar(file)).entries[0]!.known).toBe(true);
  await expect(api.previewCalendar("hello")).rejects.toMatchObject({ code: "not_a_calendar" });
});
