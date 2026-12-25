// Runs the steps of steps.mjs on the built app, each on a fresh copy with its
// own data. Started by scripts/ui-test.sh:
//
//   node run.mjs <app> <temporary folder> <results folder> [step numbers...]
import { spawn } from "node:child_process";
import { appendFileSync, mkdirSync, openSync, writeFileSync } from "node:fs";

import { inPage } from "./page.mjs";
import { steps, ui } from "./steps.mjs";

const [app, tmp, out, ...only] = process.argv.slice(2);
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const KEYS = { ArrowLeft: "\uE012", ArrowUp: "\uE013", ArrowRight: "\uE014", ArrowDown: "\uE015" };

/** A WebKitWebDriver whose app keeps everything in `home`. */
async function start(home, port, log) {
  const folders = { XDG_DATA_HOME: "share", XDG_CONFIG_HOME: "config", XDG_CACHE_HOME: "cache", SCHOOLAPP_DATA_DIR: "data" };
  const env = { ...process.env, TAURI_AUTOMATION: "true", TAURI_WEBVIEW_AUTOMATION: "true", SCHOOLAPP_PORT: "45999" };
  for (const [name, folder] of Object.entries(folders)) {
    env[name] = `${home}/${folder}`;
    mkdirSync(env[name], { recursive: true });
  }
  const output = openSync(log, "a");
  const process_ = spawn("WebKitWebDriver", [`--port=${port}`], { stdio: ["ignore", output, output], env });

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
    resize: (width, height) => call("POST", at("/window/rect"), { width, height }).catch(() => {}),
    async screenshot(name) {
      writeFileSync(`${out}/${name}.png`, Buffer.from(await call("GET", at("/screenshot")), "base64"));
    },
    async open() {
      const made = await call("POST", "/session", {
        capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: app, args: [] } } },
      });
      session = made.sessionId;
      await ui(driver).find({ css: '[role="tab"]' });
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
    stop: () => process_.kill(),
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

let failed = 0;
const chosen = steps.filter((s) => !only.length || only.includes(s.id));
for (const [index, step] of chosen.entries()) {
  let driver;
  const began = Date.now();
  try {
    driver = await start(`${tmp}/step-${step.id}`, 4444 + index, `${out}/app-${step.id}.log`);
    await driver.open();
    await step.run(ui(driver), driver);
    report(`PASS ${step.id} ${step.name} (${Math.round((Date.now() - began) / 1000)}s)`);
  } catch (e) {
    failed++;
    report(`FAIL ${step.id} ${step.name}: ${e.message}`);
    try {
      await driver.screenshot(`fail-${step.id}`);
      writeFileSync(`${out}/fail-${step.id}.txt`, await driver.run("text", null));
    } catch {
      report(`     (no picture of it)`);
    }
  } finally {
    await driver?.close();
    driver?.stop();
    await sleep(500);
  }
}
report(`${chosen.length - failed} of ${chosen.length} passed`);
