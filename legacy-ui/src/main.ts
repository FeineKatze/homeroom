import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { scanner } from "./scan";
import "./style.css";

// Mirrors the structs serialized by the core.
type Path = "lan" | "tailnet" | "manual";

interface When {
  utc_ms: number;
  tz: string;
  all_day: boolean;
}

/** One line of the agenda; `date` names an occurrence of a series. */
interface Item {
  id: string;
  date: string | null;
  title: string;
  when: When | null;
  end: When | null;
  rrule: string | null;
  done: boolean;
  changed: boolean;
}

interface Peer {
  id: string;
  name: string;
  online: boolean;
  path: Path | null;
  addr: string | null;
  synced: boolean;
  newer_format: boolean;
  last_sync: number | null;
  addresses: { addr: string; tailnet: boolean }[];
  manual_addresses: string[];
  revoked: { revoked_at: number | null } | null;
}

interface AppError {
  code: string;
  message: string;
}

/** Commands reject with an AppError; anything else is shown as it is. */
const errorText = (e: unknown) => (e as AppError | null)?.message ?? String(e);

interface Snapshot {
  device_id: string;
  name: string;
  port: number;
  discovery: "lan" | "auto" | "known";
  peers: Peer[];
  pairing_active: boolean;
  network_error: AppError | null;
  key_warning: string | null;
}

interface LogLine {
  time: number;
  message: string;
  error: boolean;
}

const PATH_LABEL: Record<Path, string> = { lan: "LAN", tailnet: "Tailnet", manual: "Manual" };

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

/** Build an element. Text is always set as text, never parsed as HTML: task
 *  titles and device names come from other devices. */
function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function showError(error: unknown) {
  const banner = $("banner");
  banner.textContent = errorText(error);
  banner.hidden = false;
  setTimeout(() => (banner.hidden = true), 8000);
}

/** Call a command, show any error, and refresh the view. */
async function run(command: string, args?: Record<string, unknown>): Promise<boolean> {
  try {
    await invoke(command, args);
    return true;
  } catch (e) {
    showError(e);
    return false;
  } finally {
    await render();
  }
}

function ago(ms: number): string {
  const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
  if (s < 60) return `${s}s ago`;
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
}

/** The zone that the date and time inputs are meant in. */
const localZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** The system's regional format; unset means the web view's own. */
let formatLocale: string | undefined;

const DATE: Intl.DateTimeFormatOptions = { day: "2-digit", month: "2-digit", year: "numeric" };

/** A timed value is shown in this device's zone. A date stays the same date. */
function formatWhen(when: When): string {
  const at = new Date(when.utc_ms);
  return when.all_day
    ? at.toLocaleDateString(formatLocale, { ...DATE, timeZone: when.tz })
    : at.toLocaleString(formatLocale, { ...DATE, hour: "2-digit", minute: "2-digit" });
}

const REPEATS: Record<string, string> = {
  "FREQ=DAILY": "Daily",
  "FREQ=WEEKLY": "Weekly",
  "FREQ=MONTHLY": "Monthly",
  "FREQ=YEARLY": "Yearly",
};

/** The name on its own line, so that long details cannot squeeze it. */
function record(item: Item) {
  const parts = [
    item.when ? formatWhen(item.when) + (item.end ? ` – ${formatWhen(item.end)}` : "") : "",
    item.rrule ? (REPEATS[item.rrule] ?? item.rrule) : "",
    item.changed ? "changed" : "",
  ].filter(Boolean);
  return el(
    "span",
    { className: "title" },
    item.title,
    ...(parts.length
      ? [el("span", { className: "muted details", textContent: parts.join(" · ") })]
      : []),
  );
}

/** For a series: skip this date, or (after a second click) delete all of it. */
function removeButtons(item: Item, command: "delete_task" | "delete_event") {
  const remove = el("button", { textContent: "✕", ariaLabel: `Delete ${item.title}` });
  if (!item.date) {
    remove.onclick = () => run(command, { id: item.id });
    return [remove];
  }
  const skip = el("button", { className: "link", textContent: "skip" });
  skip.onclick = () => run("skip_occurrence", { id: item.id, date: item.date });
  remove.onclick = () => {
    if (remove.dataset.armed) run(command, { id: item.id });
    else {
      remove.dataset.armed = "1";
      remove.textContent = "Delete all?";
    }
  };
  return [skip, remove];
}

function eventItem(event: Item) {
  return el("li", { className: "task" }, record(event), ...removeButtons(event, "delete_event"));
}

function taskItem(task: Item) {
  const box = el("input", { type: "checkbox", checked: task.done, ariaLabel: "Done" });
  box.onchange = () =>
    task.date
      ? run("set_occurrence_done", { id: task.id, date: task.date, done: box.checked })
      : run("set_task_done", { id: task.id, done: box.checked });
  return el(
    "li",
    { className: task.done ? "task done" : "task" },
    box,
    record(task),
    ...removeButtons(task, "delete_task"),
  );
}

// Half-typed addresses survive re-rendering.
const drafts = new Map<string, string>();
const expanded = new Set<string>();

function peerItem(peer: Peer) {
  if (peer.revoked) {
    return el(
      "li",
      {},
      el("div", {}, el("strong", { textContent: peer.name })),
      el("div", { className: "muted", textContent: "revoked" }),
    );
  }
  const progress = peer.newer_format
    ? " · not syncing: update this app"
    : peer.synced
      ? ""
      : " · syncing…";
  const status = peer.online
    ? `online via ${PATH_LABEL[peer.path!]} (${peer.addr})${progress}`
    : "offline";
  const last = peer.last_sync ? `last sync ${ago(peer.last_sync)}` : "never synced";

  const addresses = el("ul", { className: "muted" });
  for (const a of peer.addresses) {
    addresses.append(el("li", { textContent: `${a.tailnet ? "tailnet" : "local"}: ${a.addr}` }));
  }
  for (const address of peer.manual_addresses) {
    const remove = el("button", { className: "link", textContent: "remove" });
    remove.onclick = () => run("remove_address", { peerId: peer.id, address });
    addresses.append(el("li", {}, `manual: ${address} `, remove));
  }

  const input = el("input", {
    placeholder: "IP or host[:port]",
    ariaLabel: `Add address for ${peer.name}`,
    value: drafts.get(peer.id) ?? "",
  });
  input.id = `address-${peer.id}`;
  input.oninput = () => drafts.set(peer.id, input.value);
  const form = el("form", { className: "row" }, input, el("button", { textContent: "Add address" }));
  form.onsubmit = async (e) => {
    e.preventDefault();
    const address = input.value.trim();
    if (!address) return;
    drafts.delete(peer.id);
    input.value = "";
    await run("add_address", { peerId: peer.id, address });
  };

  // Two clicks: window.confirm is not available in every web view.
  const confirmed = (label: string, warning: string, command: string) => {
    const button = el("button", { className: "link", textContent: label });
    button.onclick = () => {
      if (button.dataset.armed) run(command, { peerId: peer.id });
      else {
        button.dataset.armed = "1";
        button.textContent = warning;
      }
    };
    return button;
  };
  const unpair = confirmed("Unpair", "Click again to unpair (this device only)", "remove_peer");
  const revoke = confirmed("Revoke", "Click again: permanent, on all devices", "revoke_peer");

  const details = el(
    "details",
    { open: expanded.has(peer.id) },
    el("summary", { className: "muted", textContent: "Addresses" }),
    addresses,
    form,
    el("div", { className: "row" }, unpair, revoke),
  );
  details.ontoggle = () => (details.open ? expanded.add(peer.id) : expanded.delete(peer.id));

  return el(
    "li",
    { className: peer.online ? "online" : "" },
    el("div", {}, el("span", { className: "dot" }), el("strong", { textContent: peer.name })),
    el("div", { textContent: status }),
    el("div", { className: "muted", textContent: last }),
    details,
  );
}

let pairingShown = false;
let shownTasks = "";
let shownPeers = "";
let shownEvents = "";

async function render() {
  const s = await invoke<Snapshot>("snapshot");
  const page = { offset: 0, limit: 500 };
  const list = (command: string, args: object) =>
    invoke<{ items: Item[] }>(command, { ...page, ...args }).then((p) => p.items);
  const taskList = await list("list_tasks", { today: today(), from: null, to: null, status: "all" });
  const eventList = await list("list_events", { from: today(), to: inDays(60) });
  $("self").textContent = `${s.name} · ${s.device_id} · port ${s.port}`;
  $<HTMLSelectElement>("discovery").value = s.discovery;
  if (s.network_error) {
    $("banner").textContent = `Networking is off: ${s.network_error.message}`;
    $("banner").hidden = false;
  }

  $("key-warning").hidden = !s.key_warning;
  $("key-warning").textContent = s.key_warning;

  // Rebuild lists only when they change, so focus and clicks are not lost.
  const tasks = JSON.stringify(taskList);
  if (tasks !== shownTasks) {
    shownTasks = tasks;
    $("tasks").replaceChildren(...taskList.map(taskItem));
  }
  const events = JSON.stringify(eventList);
  if (events !== shownEvents) {
    shownEvents = events;
    $("events").replaceChildren(...eventList.map(eventItem));
  }
  // The timestamp bucket refreshes "5s ago" labels.
  const peers = JSON.stringify([s.peers, Math.floor(Date.now() / 10000)]);
  if (peers !== shownPeers) {
    shownPeers = peers;
    const focused = document.activeElement?.id;
    $("peers").replaceChildren(
      ...(s.peers.length
        ? s.peers.map(peerItem)
        : [el("li", { className: "muted", textContent: "No paired devices yet." })]),
    );
    if (focused?.startsWith("address-")) $(focused)?.focus();
  }

  // The code was used or expired.
  if (pairingShown && !s.pairing_active) hideOffer();
}

// Only the phone is offered scanning; pasting the code works everywhere.
const scan = scanner(
  $<HTMLVideoElement>("scan-view"),
  (text) => ($("scan-status").textContent = text),
  (code) => {
    $<HTMLTextAreaElement>("join-code").value = code;
    $<HTMLFormElement>("join").requestSubmit();
  },
);

function stopScanning() {
  scan.stop();
  $("scan-status").textContent = "";
}

function hideOffer() {
  pairingShown = false;
  $("offer").hidden = true;
  $<HTMLTextAreaElement>("offer-code").value = "";
}

function appendLog(line: LogLine) {
  const log = $("log");
  const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 20;
  const time = line.time ? new Date(line.time).toLocaleTimeString() : "";
  log.append(el("div", { className: line.error ? "error" : "", textContent: `${time}  ${line.message}` }));
  while (log.childElementCount > 300) log.firstElementChild!.remove();
  if (atBottom) log.scrollTop = log.scrollHeight;
}

const isAndroid = navigator.userAgent.includes("Android");
const field = (id: string) => $<HTMLInputElement>(id);

/** Today as a date input writes it, in local time. */
function today(): string {
  return inDays(0);
}

function inDays(days: number): string {
  const d = new Date();
  d.setDate(d.getDate() + days);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

// Android has a good time picker. The Linux web view's is hard to use, so
// desktop gets a box for the hour and one for the minute.
for (const prefix of ["event-start", "event-end"]) {
  field(`${prefix}-time`).hidden = !isAndroid;
  $(`${prefix}-hm`).hidden = isAndroid;
  const hour = field(`${prefix}-hour`);
  const minute = field(`${prefix}-minute`);
  // Refuse a keystroke that would make an impossible number.
  const limit = (input: HTMLInputElement, max: number) => {
    let digits = input.value.replace(/\D/g, "").slice(0, 2);
    if (Number(digits) > max) digits = digits.slice(0, -1);
    input.value = digits;
  };
  minute.oninput = () => limit(minute, 59);
  hour.oninput = () => {
    limit(hour, 23);
    if (hour.value.length === 2) minute.focus();
  };
  minute.onkeydown = (e) => {
    if (e.key === "Backspace" && !minute.value) {
      e.preventDefault();
      hour.focus();
    }
  };
}

/** `HH:MM`, or nothing if no time was entered. */
function timeValue(prefix: string): string {
  if (isAndroid) return field(`${prefix}-time`).value;
  const hour = field(`${prefix}-hour`).value.trim();
  const minute = field(`${prefix}-minute`).value.trim();
  if (!hour && !minute) return "";
  const valid = (text: string, max: number) => /^\d{1,2}$/.test(text) && Number(text) <= max;
  if (!valid(hour, 23) || !valid(minute || "0", 59)) {
    throw new Error(`Not a time: hours go from 0 to 23, minutes from 0 to 59.`);
  }
  return `${hour.padStart(2, "0")}:${(minute || "0").padStart(2, "0")}`;
}

/** A disabled input is left out of the form, so a task needs no date. */
function showTaskDate(shown: boolean) {
  const due = field("task-due");
  due.hidden = due.disabled = !shown;
  due.value = shown ? today() : "";
  $("task-date-toggle").textContent = shown ? "no date" : "+ date";
  // Only a task with a date can repeat.
  const repeat = $<HTMLSelectElement>("task-repeat");
  repeat.hidden = repeat.disabled = !shown;
  repeat.value = "";
}
$("task-date-toggle").onclick = () => showTaskDate(field("task-due").disabled);

$("add-task").onsubmit = async (e) => {
  e.preventDefault();
  const title = field("task-title");
  const due = field("task-due").value || null;
  const rrule = $<HTMLSelectElement>("task-repeat").value || null;
  if (await run("add_task", { title: title.value, due, rrule, tz: localZone() })) {
    title.value = "";
    showTaskDate(false);
  }
};

/** `date` or `dateTtime`, from a pair of inputs. Null if both are empty. */
function dateTime(prefix: string, fallbackDate = ""): string | null {
  const time = timeValue(prefix);
  const date = field(`${prefix}-date`).value || (time ? fallbackDate : "");
  if (!date) return null;
  return time ? `${date}T${time}` : date;
}

const resetEventDates = () => (field("event-start-date").value = today());
resetEventDates();

$("add-event").onsubmit = async (e) => {
  e.preventDefault();
  let start: string | null;
  let end: string | null;
  try {
    start = dateTime("event-start");
    end = dateTime("event-end", start?.slice(0, 10));
    if (!start) throw new Error("An event needs a start date.");
  } catch (error) {
    showError((error as Error).message);
    return;
  }
  const added = await run("add_event", {
    title: field("event-title").value,
    start,
    end,
    rrule: field("event-repeat").value || null,
    tz: localZone(),
  });
  if (added) {
    $<HTMLFormElement>("add-event").reset();
    resetEventDates();
  }
};

$("show-code").onclick = async () => {
  try {
    const offer = await invoke<{ code: string; qr_svg: string }>("start_pairing");
    stopScanning();
    $("join").hidden = true;
    $<HTMLTextAreaElement>("offer-code").value = offer.code;
    const qr = $<HTMLImageElement>("qr");
    qr.hidden = !offer.qr_svg;
    if (offer.qr_svg) qr.src = `data:image/svg+xml,${encodeURIComponent(offer.qr_svg)}`;
    $("offer").hidden = false;
    pairingShown = true;
  } catch (e) {
    showError(e);
  }
};

$("copy-code").onclick = async () => {
  const code = $<HTMLTextAreaElement>("offer-code");
  code.select();
  try {
    await navigator.clipboard.writeText(code.value);
  } catch {
    document.execCommand("copy");
  }
};

$("close-offer").onclick = async () => {
  hideOffer();
  await run("cancel_pairing");
};

$("enter-code").onclick = () => {
  hideOffer();
  $("join").hidden = false;
  $("join-code").focus();
};
function showJoinError(text: string) {
  $("join-error").textContent = text;
  $("join-error").hidden = !text;
}

$("close-join").onclick = () => {
  invoke("cancel_pair").catch(() => {});
  stopScanning();
  $<HTMLTextAreaElement>("join-code").value = "";
  showJoinError("");
  $("join").hidden = true;
};
$("scan").hidden = !navigator.userAgent.includes("Android");
$("scan").onclick = () => scan.start();

$("join").onsubmit = async (e) => {
  e.preventDefault();
  stopScanning();
  const button = $<HTMLButtonElement>("join-submit");
  const code = $<HTMLTextAreaElement>("join-code");
  button.disabled = true;
  button.textContent = "Pairing…";
  showJoinError("");
  try {
    await invoke("pair", { code: code.value });
    code.value = "";
    $("join").hidden = true;
  } catch (error) {
    const code = (error as AppError).code;
    const unreachable = code === "peer_unreachable" || code === "pairing_timeout";
    const hint = unreachable ? " Check that both devices are on the same network." : "";
    showJoinError(`${errorText(error)}.${hint}`);
  }
  await render();
  button.disabled = false;
  button.textContent = "Pair";
};

$<HTMLSelectElement>("discovery").onchange = (e) =>
  run("set_discovery", { mode: (e.target as HTMLSelectElement).value });

$("rename").onclick = () => {
  const input = el("input", { ariaLabel: "Device name", placeholder: "Device name" });
  const form = el("form", { className: "row" }, input, el("button", { textContent: "Save" }));
  $("rename").hidden = true;
  $("rename").after(form);
  input.focus();
  form.onsubmit = async (e) => {
    e.preventDefault();
    if (input.value.trim() && !(await run("set_name", { name: input.value }))) return;
    form.remove();
    $("rename").hidden = false;
  };
};

// Reconnect promptly when the app comes back to the foreground.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") run("refresh");
});

async function start() {
  const status = await invoke<{ ready: boolean; error: AppError | null }>("startup_status");
  if (!status.ready) {
    const retry = el("button", { textContent: "Try again" });
    retry.onclick = async () => {
      await invoke("retry_startup");
      location.reload();
    };
    $("banner").replaceChildren(`${errorText(status.error)} `, retry);
    $("banner").hidden = false;
    return;
  }
  const locale = await invoke<string | null>("format_locale");
  // An unusual system setting must not break every date.
  try {
    if (locale) formatLocale = Intl.DateTimeFormat.supportedLocalesOf(locale)[0];
  } catch {
    formatLocale = undefined;
  }
  // Collect events that arrive while the backlog loads, to avoid duplicates.
  let pending: LogLine[] | null = [];
  await listen<LogLine>("log", (e) => (pending ? pending.push(e.payload) : appendLog(e.payload)));
  const backlog = await invoke<LogLine[]>("log_lines");
  backlog.forEach(appendLog);
  const seen = new Set(backlog.map((l) => `${l.time} ${l.message}`));
  pending.filter((l) => !seen.has(`${l.time} ${l.message}`)).forEach(appendLog);
  pending = null;

  await listen("core-event", () => render());
  await render();
  // Catches changes that have no event, such as the pairing code expiring.
  setInterval(render, 3000);
}

start().catch(showError);
