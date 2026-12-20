import { expect, test } from "vitest";

import { addColon, emptyFields, fromReminder, joinWhen, parseTime, shiftDate, toReminder } from "./itemForm";

test("times are read the way they are typed", () => {
  expect(["8", "815", "08:15", "8.15", " "].map(parseTime)).toEqual(["08:00", "08:15", "08:15", "08:15", ""]);
  expect(["24:00", "8:60", "noon", "1:2"].map(parseTime)).toEqual([null, null, null, null]);
});

test("a time needs a date, and an end moves with its start", () => {
  expect(joinWhen("2026-12-20", "9", "Start")).toBe("2026-12-20T09:00");
  expect(joinWhen("2026-12-20", "", "Start")).toBe("2026-12-20");
  expect(() => joinWhen("", "9", "Start")).toThrow("needs a date");
  expect(shiftDate("2026-12-31", "2026-12-30", "2027-01-06")).toBe("2027-01-07");
});

test("a colon appears once the hour is certain", () => {
  expect(["8", "17", "1", "2", "25", "8::", "815"].map(addColon)).toEqual(["8:", "17:", "1", "2", "25", "8:", "815"]);
  expect(["8:", "17:", "8:15"].map(parseTime)).toEqual(["08:00", "17:00", "08:15"]);
});

test("reminders come back as they were stored", () => {
  for (const [stored, allDay] of [["", false], ["off", true], ["1440", false], ["960", true], ["d2@18:00", true], ["120", false], ["90", false], ["30", false], ["1500", false], ["1445", false], ["5", false], ["+start", false], ["off+start", false], ["30+start", false], ["d2@18:00+start", false]] as const) {
    expect(fromReminder(toReminder(stored, allDay), allDay)).toBe(stored);
  }
  expect(toReminder("30+start")).toMatchObject({ choice: "custom", amount: "30", unit: "minutes", atStart: true });
  // Nothing starts at a time when there is none.
  expect(fromReminder({ ...toReminder("+start"), atStart: true }, true)).toBe("");
  expect(toReminder("1500")).toMatchObject({ choice: "custom", mode: "before", days: "1", amount: "1", unit: "hours" });
  expect(toReminder("90")).toMatchObject({ amount: "1.5", unit: "hours" });
  expect(toReminder("1445")).toMatchObject({ days: "1", amount: "5", unit: "minutes" });
  expect(fromReminder({ ...toReminder("5"), amount: "3000" }, false)).toBeNull();
  expect(fromReminder({ ...toReminder("d1@18:00"), time: "" }, false)).toBeNull();
  expect(fromReminder({ ...toReminder("d1@18:00"), days: "99" }, false)).toBeNull();
});

test("a new custom reminder counts hours before", () => {
  expect(toReminder(null)).toMatchObject({ mode: "before", unit: "hours" });
});

test("a new item starts without a reminder", () => {
  expect(emptyFields().remind.choice).toBe("off");
  expect(fromReminder(emptyFields().remind, true)).toBe("off");
});
