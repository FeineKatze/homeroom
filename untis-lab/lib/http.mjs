// A small HTTP client that keeps cookies, and never writes secrets down.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { config } from "./config.mjs";

export class Session {
  cookies = new Map();
  bearer = "";

  async request(path, { method = "GET", json, form, headers = {} } = {}) {
    const h = { "user-agent": "untis-lab/0.1", accept: "application/json, */*", ...headers };
    let body;
    if (json !== undefined) {
      body = JSON.stringify(json);
      h["content-type"] = "application/json";
    } else if (form) {
      body = new URLSearchParams(form).toString();
      h["content-type"] = "application/x-www-form-urlencoded";
    }
    if (this.cookies.size) h.cookie = [...this.cookies].map(([k, v]) => `${k}=${v}`).join("; ");
    if (this.bearer) h.authorization = `Bearer ${this.bearer}`;
    const started = Date.now();
    const res = await fetch(`https://${config.server}${path}`, { method, headers: h, body, redirect: "manual" });
    for (const line of res.headers.getSetCookie?.() ?? []) {
      const [pair] = line.split(";");
      const at = pair.indexOf("=");
      this.cookies.set(pair.slice(0, at), pair.slice(at + 1));
    }
    const text = await res.text();
    let data;
    try {
      data = JSON.parse(text);
    } catch {
      data = undefined;
    }
    return { status: res.status, ms: Date.now() - started, text, data, location: res.headers.get("location") };
  }
}

const SECRET = /(session|token|jwt|bearer|password|secret)/i;

/** The same value with everything that looks like a secret blanked. */
export function redact(value) {
  if (Array.isArray(value)) return value.map(redact);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, SECRET.test(k) ? "<redacted>" : redact(v)]));
  }
  return value;
}

/** Keeps a response for later tests: samples/<name>.json (git ignores the folder). */
export function save(name, value) {
  mkdirSync(config.samples, { recursive: true });
  writeFileSync(join(config.samples, `${name}.json`), JSON.stringify(redact(value), null, 2));
}
