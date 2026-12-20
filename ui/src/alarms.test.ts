import { expect, test } from "vitest";

import { alarmId, createAlarms, type Alarm } from "./alarms";
import type { Item } from "./api";

const at = (local: string) => new Date(local).getTime();

function event(id: string, start: string, more: Partial<Item> = {}): Item {
  const when = { utc_ms: at(start), tz: "Europe/Vienna", all_day: false };
  return { id, date: start.slice(0, 10), title: id, when, remind: null, done: false, ...more } as Item;
}

function fake(allowed = true) {
  const set: Alarm[][] = [];
  const cancelled: number[][] = [];
  const system = {
    ready: async () => allowed,
    set: async (alarms: Alarm[]) => void set.push(alarms),
    cancel: async (ids: number[]) => void cancelled.push(ids),
  };
  return { system, set, cancelled };
}

const body = () => "";
const now = at("2027-03-01T07:00");
const math = event("math", "2027-03-01T10:00");
const id = alarmId("math/2027-03-01");

test("what is to come is handed over once, and again after a start", async () => {
  localStorage.clear();
  const { system, set } = fake();
  const alarms = createAlarms(system);
  await alarms.sync([math], body, now);
  await alarms.sync([math], body, now);
  expect(set).toEqual([[{ id, title: "math", body: "", at: at("2027-03-01T09:45") }]]);
  await createAlarms(system).sync([math], body, now);
  expect(set).toHaveLength(2);
});

test("a change is set again, and what is gone or off is cancelled", async () => {
  localStorage.clear();
  const { system, set, cancelled } = fake();
  const alarms = createAlarms(system);
  await alarms.sync([math], body, now);
  await alarms.sync([event("math", "2027-03-01T11:00")], body, now);
  expect(set[1]![0]!.at).toBe(at("2027-03-01T10:45"));
  await alarms.sync([event("math", "2027-03-01T11:00", { done: true })], body, now);
  expect(cancelled).toEqual([[id]]);
  await alarms.sync([math], body, now);
  await alarms.sync([], body, now);
  expect(cancelled).toEqual([[id], [id]]);
});

test("one that has rung is not cancelled, and is known to have been handed over", async () => {
  localStorage.clear();
  const { system, cancelled } = fake();
  await createAlarms(system).sync([math], body, now);
  const later = createAlarms(system);
  await later.sync([math], body, at("2027-03-01T09:50"));
  expect(cancelled).toEqual([]);
  expect(later.handed(`math/2027-03-01/${at("2027-03-01T10:00")}`, at("2027-03-01T09:45"))).toBe(true);
});

test("nothing is handed over without the system's leave", async () => {
  localStorage.clear();
  const { system, set } = fake(false);
  const alarms = createAlarms(system);
  await alarms.sync([math], body, now);
  expect(set).toEqual([]);
  expect(alarms.handed(`math/2027-03-01/${at("2027-03-01T10:00")}`, at("2027-03-01T09:45"))).toBe(false);
});
