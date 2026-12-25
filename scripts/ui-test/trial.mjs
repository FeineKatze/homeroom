// The first step of docs/plans/pc-ui-tests.md: start the app, add a task, take a
// screenshot. Run it with scripts/ui-test.sh.
import { spawn } from "node:child_process";
import { writeFileSync, openSync } from "node:fs";
const [app, out] = process.argv.slice(2);
const log = openSync(`${out}/driver.log`, "w");
const driver = spawn("WebKitWebDriver", ["--port=4444"], {
  stdio: ["ignore", log, log],
  env: { ...process.env, TAURI_AUTOMATION: "true", TAURI_WEBVIEW_AUTOMATION: "true" },
});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function call(method, path, body) {
  const res = await fetch(`http://127.0.0.1:4444${path}`, {
    method, body: body && JSON.stringify(body), signal: AbortSignal.timeout(30000),
    headers: body && { "content-type": "application/json" },
  });
  const { value } = await res.json();
  if (!res.ok) throw new Error(`${method} ${path}: ${value.error} ${value.message}`);
  return value;
}
try {
  await sleep(1000);
  const { sessionId } = await call("POST", "/session", {
    capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: app, args: [] } } },
  });
  const s = `/session/${sessionId}`;
  const run = (script, ...args) => call("POST", `${s}/execute/sync`, { script, args });
  const find = async (css) => Object.values(await call("POST", `${s}/element`, { using: "css selector", value: css }))[0];
  // Wait for the element to appear: the first start takes a while.
  await call("POST", `${s}/timeouts`, { implicit: 20000 });
  const title = await find('input[aria-label="Title"]');
  await call("POST", `${s}/element/${title}/value`, { text: "Trial task" });
  await call("POST", `${s}/element/${await find("button.submit")}/click`, {});
  await sleep(2000);
  console.log((await run("return document.body.innerText")).slice(0, 1200));
  writeFileSync(`${out}/shot.png`, Buffer.from(await call("GET", `${s}/screenshot`), "base64"));
  await call("DELETE", s);
} catch (e) {
  console.log("FAILED:", e.message);
  process.exitCode = 1;
} finally {
  driver.kill();
}
