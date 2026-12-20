#!/usr/bin/env node
// Tries the ways to WebUntis's timetable against your school, one after another.
//
//   node probe.mjs                     all of them, for this week
//   node probe.mjs reach               only what needs no login
//   node probe.mjs jsonrpc rest        some of them
//   node probe.mjs errors              a refused login and an ended session
//   node probe.mjs teachers            which teachers come without a full name
//   node probe.mjs --week 2026-09-21   another week (any day in it)
import { config } from "./lib/config.mjs";
import { monday } from "./lib/dates.mjs";
import * as probes from "./lib/probes.mjs";

const args = process.argv.slice(2);
const at = args.indexOf("--week");
const day = at >= 0 ? new Date(`${args.splice(at, 2)[1]}T12:00`) : new Date();
const week = monday(day);
const names = args.length ? args : ["reach", "jsonrpc", "rest", "extras"];

console.log(`${config.server} (school "${config.school}"), week of ${week}\n`);
for (const name of names) {
  const probe = probes[name];
  if (!probe) {
    console.log(`${name}: no such probe (${Object.keys(probes).join(", ")})`);
    continue;
  }
  try {
    const { ok, note } = await probe(week);
    console.log(`${ok ? "OK  " : "FAIL"} ${name}\n      ${note}\n`);
  } catch (error) {
    console.log(`FAIL ${name}\n      ${error.cause?.code ?? error.message}\n`);
  }
}
