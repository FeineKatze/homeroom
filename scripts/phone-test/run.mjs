// Drives the debug app on a phone: adb for the phone itself, the web view's
// debugging port for the page. Started by scripts/phone-test.sh:
//
//   node run.mjs <results folder> <temporary folder> <command-line tool> [step numbers...]

import { execFile, execFileSync, spawn } from "node:child_process";
import { appendFileSync, writeFileSync } from "node:fs";
import { promisify } from "node:util";

import { inPage } from "../ui-test/page.mjs";
import { pause, ui } from "../ui-test/steps.mjs";
import { phoneSteps } from "./steps.mjs";

const APP = "io.github.feinekatze.schoolapp";
const [out, tmp, cli, ...only] = process.argv.slice(2);
const run = promisify(execFile);

const adb = async (...args) => (await run("adb", args, { maxBuffer: 64 * 1024 * 1024 })).stdout;
const shell = (command) => adb("shell", command);
const pid = async () => (await shell(`pidof ${APP} || true`)).trim().split(" ")[0];
const report = (line) => {
  console.log(line);
  appendFileSync(`${out}/results.log`, `${line}\n`);
};

/** The PC beside the phone: the command-line tool, with data of its own. */
const env = { ...process.env, SCHOOLSYNC_KEYSTORE: "file" };
let syncing;
const tool = (...args) => run(cli, ["--data-dir", `${tmp}/pc`, "--port", "45990", ...args], { env, timeout: 60_000 });
const local = (ms) => {
  const at = new Date(ms);
  return `${at.toLocaleDateString("sv")}T${at.toLocaleTimeString("sv").slice(0, 5)}`;
};
const pc = {
  async pair(code) {
    await tool("init", "--name", "Test PC");
    await tool("pair", code);
    syncing = spawn(cli, ["--data-dir", `${tmp}/pc`, "--port", "45990", "run"], { env, stdio: "ignore" });
  },
  addTask: (title, due) => tool("add-task", title, "--due", local(due)),
  stop() {
    syncing?.kill();
    syncing = undefined;
  },
};
process.on("exit", () => pc.stop());

/** In the page: run `inPage`, keeping the elements it returns for later calls. */
const harness = `(inPageSource, op, args) => {
  const inPage = (0, eval)("(" + inPageSource + ")");
  const kept = (window.__testElements ??= []);
  const back = (v) => (v && typeof v === "object" && "__element" in v ? kept[v.__element] : v);
  const give = (v) =>
    v instanceof Element ? { __element: kept.push(v) - 1 } : Array.isArray(v) ? v.map(give) : v;
  return give(inPage(op, ...args.map(back)));
}`;

/** The page of the running app. */
let page;

async function connect() {
  const end = Date.now() + 30_000;
  let last = "";
  while (Date.now() < end) {
    try {
      const process_ = await pid();
      if (!process_) throw new Error("the app is not running");
      const port = (await adb("forward", "tcp:0", `localabstract:webview_devtools_remote_${process_}`)).trim();
      const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const target = targets.find((t) => t.type === "page");
      if (!target) throw new Error("no page");
      const socket = new WebSocket(target.webSocketDebuggerUrl);
      await new Promise((done, failed) => {
        socket.onopen = done;
        socket.onerror = () => failed(new Error("cannot connect to the page"));
      });
      let next = 0;
      const waiting = new Map();
      socket.onmessage = ({ data }) => {
        const message = JSON.parse(data);
        waiting.get(message.id)?.(message);
        waiting.delete(message.id);
      };
      socket.onclose = () => waiting.forEach((answer) => answer({ error: { message: "the page is gone" } }));
      page = {
        socket,
        send(method, params) {
          const id = ++next;
          return new Promise((done, failed) => {
            const timer = setTimeout(() => failed(new Error(`${method} got no answer`)), 10_000);
            waiting.set(id, (message) => {
              clearTimeout(timer);
              if (message.error) failed(new Error(message.error.message));
              else done(message.result);
            });
            socket.send(JSON.stringify({ id, method, params }));
          });
        },
      };
      return;
    } catch (e) {
      last = e.message;
      await pause(500);
    }
  }
  throw new Error(`cannot reach the app's page: ${last}. Is the debug build installed?`);
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await page.send("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
}

const inApp = (op, ...args) =>
  evaluate(`(${harness})(${JSON.stringify(inPage.toString())}, ${JSON.stringify(op)}, ${JSON.stringify(args)})`);
const onElement = (el, code) => evaluate(`{ const el = window.__testElements[${el.__element}]; ${code} }`);

const driver = {
  run: inApp,
  click: (el) =>
    onElement(el, "if (document.activeElement !== el) document.activeElement?.blur(); el.focus(); el.click();"),
  async type(el, text, clear) {
    await onElement(el, `el.focus(); ${clear ? "el.select();" : ""}`);
    await page.send("Input.insertText", { text });
    // Fields that read what was typed when it is done.
    if (await onElement(el, 'el.tagName === "INPUT"')) await onElement(el, 'el.dispatchEvent(new Event("change", { bubbles: true }));');
  },
};

const notes = [];
const locked = async () => /(isKeyguardShowing|mDreamingLockscreen)=true/.test(await shell("dumpsys window"));

/** The app cannot be driven behind the lock screen: ask, and wait. */
async function unlocked() {
  await shell("input keyevent KEYCODE_WAKEUP");
  if (!(await locked())) return;
  console.log("\x07>>> Unlock the phone.");
  const end = Date.now() + 5 * 60_000;
  while (await locked()) {
    if (Date.now() > end) throw new Error("the phone stayed locked");
    await pause(2000);
  }
}

const phone = {
  pc,
  /** The phone's time, also while it sleeps. */
  clock: async () => Number((await shell("date +%s")).trim()) * 1000,
  async sleep(saver) {
    await shell("dumpsys battery unplug");
    if (saver) await shell("settings put global low_power 1");
    await shell("input keyevent KEYCODE_SLEEP");
    await pause(3000);
    await shell("dumpsys deviceidle force-idle");
  },
  async wake() {
    await shell("dumpsys deviceidle unforce");
    await shell("dumpsys battery reset");
    await shell(`settings put global low_power ${saverBefore}`);
    await shell("input keyevent KEYCODE_WAKEUP");
  },
  async reboot() {
    page?.socket.close();
    console.log("Restarting the phone...");
    await adb("reboot");
    await pause(5000);
    await adb("wait-for-device");
    const end = Date.now() + 3 * 60_000;
    while ((await shell("getprop sys.boot_completed").catch(() => "")).trim() !== "1") {
      if (Date.now() > end) throw new Error("the phone did not finish starting");
      await pause(2000);
    }
    await unlocked();
  },
  /** The permanent notification of the background sync. */
  async syncShown(ms) {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const records = (await shell("dumpsys notification --noredact")).split("NotificationRecord(");
      if (records.some((r) => r.includes(`pkg=${APP}`) && /channel=sync\b/.test(r))) return;
      await pause(3000);
    }
    throw new Error("no sync notification after the restart");
  },
  /** Put things back, from a fresh start of the app. A failure here is only said. */
  async cleanUp(what) {
    try {
      pc.stop();
      await unlocked();
      await phone.forceStop();
      await phone.start();
      await what();
    } catch (e) {
      notes.push(`could not put back afterwards: ${e.message}`);
    }
  },
  async unpairPc(u) {
    await u.click({ css: "button", name: "Devices" });
    const entry = { css: "li", contains: "Test PC", in: { css: "#pane-devices" } };
    if ((await u.all(entry)).length) {
      await u.click({ css: "summary", name: "Manage", in: entry });
      await u.click({ css: "button", name: "Unpair", in: entry });
      await u.click({ css: "button", name: "Click again to unpair (this device only)", in: entry });
      await u.gone(entry);
    }
    // Settings cannot be reached from Devices.
    await phone.back();
  },
  /** How long the app gets to save or plan something, in ms. */
  settle: 1500,
  note: (text) => notes.push(text),
  now: () => evaluate("Date.now()"),
  async back() {
    // With the keyboard up, the first press only closes it.
    if ((await shell("dumpsys input_method")).includes("mInputShown=true")) {
      await shell("input keyevent KEYCODE_BACK");
      await pause(300);
    }
    await shell("input keyevent KEYCODE_BACK");
    await pause(300);
  },
  async start() {
    await shell(`am start -n ${APP}/.MainActivity`);
    await pause(1000);
    await connect();
    await ui(driver).find({ css: '[role="tab"]' });
  },
  async home() {
    page?.socket.close();
    await shell("input keyevent KEYCODE_HOME");
    await pause(2000);
  },
  /** Whether the process could be ended without cancelling its alarms. */
  async kill() {
    await shell(`am kill ${APP}`);
    await pause(2000);
    return !(await pid());
  },
  async forceStop() {
    page?.socket.close();
    await shell(`am force-stop ${APP}`);
    await pause(2000);
  },
  /** Wait for the core's log to say that it set a reminder for `title`. */
  async planned(title) {
    const end = Date.now() + 20_000;
    let lines = [];
    while (Date.now() < end) {
      const log = await evaluate('window.__TAURI_INTERNALS__.invoke("log_lines")');
      lines = log.map((l) => l.message).filter((l) => l.startsWith("reminders:"));
      if (lines.some((l) => l.includes("reminders: set") && l.includes(title))) return;
      await pause(1000);
    }
    // What was set or shown names the user's own entries: only say that it was.
    const said = lines.map((l) => l.replace(/^(reminders: (set|show)) .*/, "$1 (other entries)"));
    // The test's own entry only, as the core has it.
    const entry = await evaluate(`(async () => {
      const today = new Date().toLocaleDateString("sv");
      const args = { today, from: null, to: null, status: "all", offset: 0, limit: 500 };
      const { items } = await window.__TAURI_INTERNALS__.invoke("list_tasks", args);
      const found = items.find((i) => i.title === ${JSON.stringify(title)});
      if (!found) return "not listed";
      const { utc_ms, tz, all_day } = found.when;
      const minutes = Math.round((utc_ms - Date.now()) / 60000);
      return "due in " + minutes + " min, zone " + tz + ", all day " + all_day + ", reminder setting " + found.remind;
    })()`);
    const stored = await evaluate('localStorage.getItem("reminders")');
    throw new Error(`the core planned no reminder for it. Entry: ${entry}. Switch: ${stored}. Log: ${said.join(" | ") || "nothing"}`);
  },
  async alarms() {
    const lines = (await shell("dumpsys alarm")).split("\n");
    return lines.filter((l) => l.includes(`${APP}/.ReminderReceiver`)).length;
  },
  /** Wait for a notification of this app that says `text`. */
  async notified(text, ms) {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const records = (await shell("dumpsys notification --noredact")).split("NotificationRecord(");
      if (records.some((r) => r.includes(`pkg=${APP}`) && r.includes(text))) return;
      await pause(3000);
    }
    throw new Error(`no notification "${text}" within ${Math.round(ms / 1000)}s`);
  },
};

await unlocked();
const saverBefore = Number((await shell("settings get global low_power")).trim()) || 0;
await shell(`pm grant ${APP} android.permission.POST_NOTIFICATIONS || true`);
const stayOn = (await shell("settings get global stay_on_while_plugged_in")).trim();
await shell("svc power stayon usb");

// Stopped by hand: the phone must not stay "unplugged" or in battery saver.
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => {
    const restore = [
      "dumpsys deviceidle unforce",
      "dumpsys battery reset",
      `settings put global low_power ${saverBefore}`,
      `settings put global stay_on_while_plugged_in ${Number(stayOn) || 0}`,
    ].join("; ");
    try {
      execFileSync("adb", ["shell", restore], { stdio: "ignore" });
    } finally {
      process.exit(1);
    }
  });
}

const chosen = phoneSteps.filter((s) => !only.length || [s.id, ...(s.also ?? [])].some((id) => only.includes(id)));
let failed = 0;
try {
  for (const step of chosen) {
    const began = Date.now();
    notes.length = 0;
    try {
      await unlocked();
      await phone.forceStop();
      await phone.start();
      await step.run(ui(driver), phone);
      report(`PASS ${step.id} ${step.name} (${Math.round((Date.now() - began) / 1000)}s)`);
    } catch (e) {
      failed++;
      report(`FAIL ${step.id} ${step.name}: ${e.message}`);
      try {
        // Only of the app: the rest of the phone is nobody's business.
        if ((await shell("dumpsys activity activities")).match(/ResumedActivity.*/)?.[0].includes(APP)) {
          const shot = await run("adb", ["exec-out", "screencap", "-p"], { encoding: "buffer", maxBuffer: 64 * 1024 * 1024 });
          writeFileSync(`${out}/fail-${step.id}.png`, shot.stdout);
        }
        const process_ = await pid();
        if (process_) writeFileSync(`${out}/app-${step.id}.log`, await adb("logcat", "-d", "-t", "400", `--pid=${process_}`));
      } catch {
        report("     (no picture or log)");
      }
    }
    for (const note of notes) report(`     note: ${note}`);
  }
} finally {
  page?.socket.close();
  await shell(`settings put global stay_on_while_plugged_in ${Number(stayOn) || 0}`);
  await adb("forward", "--remove-all");
}
report(`${chosen.length - failed} of ${chosen.length} passed`);
process.exit(0);
