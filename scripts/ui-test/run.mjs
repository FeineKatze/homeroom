// Runs the steps of steps.mjs (one copy of the app) and two.mjs (two) on the
// built app, each on fresh copies with their own data. Started by
// scripts/ui-test.sh:
//
//   node run.mjs <app> <temporary folder> <results folder> [steps...]
//
// A step is a number ("41"), or "p50" for one with two copies; "one" and "two"
// mean all of a kind.
import { spawn } from "node:child_process";
import { appendFileSync, mkdirSync, openSync, writeFileSync } from "node:fs";

import { inPage } from "./page.mjs";
import { steps, ui } from "./steps.mjs";
import { pair, twoSteps } from "./two.mjs";

const [app, tmp, out, ...only] = process.argv.slice(2);
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const KEYS = { ArrowLeft: "\uE012", ArrowUp: "\uE013", ArrowRight: "\uE014", ArrowDown: "\uE015" };

/** The process groups of the copies still running. */
const running = new Set();
const end = (pid) => {
  running.delete(pid);
  try {
    process.kill(-pid, "SIGKILL");
  } catch {
    // Gone already.
  }
};
// A group of its own outlives this script unless it is ended.
process.on("exit", () => [...running].forEach(end));
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit(1));

/** A WebKitWebDriver whose app keeps everything in `home`, on a hidden screen
    of its own: a window behind another one stops drawing, and cannot be closed. */
async function start(home, port, appPort, log) {
  const folders = { XDG_DATA_HOME: "share", XDG_CONFIG_HOME: "config", XDG_CACHE_HOME: "cache", SCHOOLAPP_DATA_DIR: "data" };
  const env = { ...process.env, TAURI_AUTOMATION: "true", TAURI_WEBVIEW_AUTOMATION: "true", SCHOOLAPP_PORT: String(appPort) };
  for (const [name, folder] of Object.entries(folders)) {
    env[name] = `${home}/${folder}`;
    mkdirSync(env[name], { recursive: true });
  }
  const output = openSync(log, "a");
  const screen = spawn("cage", ["--", "WebKitWebDriver", `--port=${port}`], { stdio: ["ignore", output, output], env, detached: true });
  running.add(screen.pid);

  async function call(method, path, body) {
    const res = await fetch(`http://127.0.0.1:${port}${path}`, {
      method,
      body: body && JSON.stringify(body),
      headers: body && { "content-type": "application/json" },
      signal: AbortSignal.timeout(30000),
    });
    const { value } = await res.json();
    if (!res.ok) throw new Error(`${value.error}: ${value.message}`);
    return value;
  }

  let session;
  const at = (path) => `/session/${session}${path}`;
  const element = (el, path, body) => call("POST", at(`/element/${el[ELEMENT]}${path}`), body);
  const driver = {
    run: (op, ...args) => call("POST", at("/execute/sync"), { script: `return (${inPage})(...arguments);`, args: [op, ...args] }),
    click: (el) => element(el, "/click", {}),
    async type(el, text, clear) {
      if (clear) await element(el, "/clear", {});
      await element(el, "/value", { text });
    },
    press: (el, key) => element(el, "/value", { text: KEYS[key] }),
    async screenshot(name) {
      writeFileSync(`${out}/${name}.png`, Buffer.from(await call("GET", at("/screenshot")), "base64"));
    },
    async open() {
      const made = await call("POST", "/session", {
        capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: app, args: [] } } },
      });
      session = made.sessionId;
      await ui(driver).find({ css: '[role="tab"]' });
      // Another program, or a copy left behind, has its port.
      if ((await driver.run("text", null)).includes("Networking is off")) throw new Error("this copy has no network");
    },
    async close() {
      if (session) await call("DELETE", at("")).catch(() => {});
      session = undefined;
    },
    async restart() {
      await driver.close();
      await sleep(1000);
      await driver.open();
    },
    async stop() {
      end(screen.pid);
      // Until its port is free again.
      await sleep(500);
    },
  };

  for (let tries = 0; ; tries++) {
    await sleep(100);
    try {
      await call("GET", "/status");
      return driver;
    } catch (e) {
      if (tries > 100) throw e;
    }
  }
}

const results = `${out}/results.log`;
const report = (line) => {
  console.log(line);
  appendFileSync(results, `${line}\n`);
};

const all = [...steps.map((s) => ({ ...s, kind: "one" })), ...twoSteps.map((s) => ({ ...s, kind: "two" }))];
const chosen = all.filter((s) => !only.length || only.includes(s.id) || only.includes(s.kind));

let failed = 0;
let port = 4444;
for (const step of chosen) {
  const drivers = [];
  const names = step.kind === "two" ? ["a", "b"] : [""];
  const began = Date.now();
  try {
    for (const [index, name] of names.entries()) {
      const home = `${tmp}/step-${step.id}${name}`;
      const driver = await start(home, port++, 45997 + index, `${out}/app-${step.id}${name}.log`);
      drivers.push(driver);
      await driver.open();
    }
    const [a, b] = drivers.map((d) => ui(d));
    if (step.kind === "two") await step.run(a, b, () => pair(a, b));
    else await step.run(a, drivers[0]);
    report(`PASS ${step.id} ${step.name} (${Math.round((Date.now() - began) / 1000)}s)`);
  } catch (e) {
    failed++;
    report(`FAIL ${step.id} ${step.name}: ${e.message}`);
    for (const [index, driver] of drivers.entries()) {
      const file = `fail-${step.id}${names[index]}`;
      try {
        await driver.screenshot(file);
        writeFileSync(`${out}/${file}.txt`, await driver.run("text", null));
      } catch {
        report(`     (no picture of copy ${names[index] || "1"}: it was not running)`);
      }
    }
  } finally {
    for (const driver of drivers) {
      await driver.close();
      await driver.stop();
    }
  }
}
report(`${chosen.length - failed} of ${chosen.length} passed`);
