// A stand-in backend with fake data, behaving as docs/ui-api.md describes,
// including its quirks (which commands send no event, for instance). Nothing
// is saved. Control it from the browser console through `mock`.

import { createEvents, type Backend, type CoreEvent, type Commands } from "../backend";
import type { ColorPreset,
  Note,
  NoteInfo,
  Trashed, AppError, UntisOffer, ErrorCode, DiscoveryMode, Item, ItemPage, LogLine, PairingEnd, PeerStatus, RevokedDevice, Snapshot, StartupStatus, StoredItem, TaskStatus, UntisConfig, WeekTable, When } from "..";
import * as data from "./data";
import { calendarName, readCalendar } from "./calendarImport";
import { mondayOf, week as untisWeek } from "./untis";
import { addDays, appError, dateKey, occurrenceDays, parseWhen, when } from "./time";

let startsAtLogin = false;
let syncsInBackground = false;
const CHANNELS = { core: "core-event", log: "log" };

const listeners = new Map<string, Set<(payload: unknown) => void>>();
let log: LogLine[] = [];

interface State {
  name: string;
  discovery: DiscoveryMode;
  presets: ColorPreset[];
  notes: data.Note[];
  trashDays: number;
  notifyOnStart: boolean;
  /** Imported entries by their `UID`, and the calendars they came from. */
  imported: Map<string, { record: string; group: string }>;
  imports: { id: string; name: string; preset: string | null; made?: boolean; link?: string }[];
  trash: { kind: "task" | "event"; record: data.Task | data.CalendarEvent; deleted_at: number }[];
  tasks: data.Task[];
  events: data.CalendarEvent[];
  peers: PeerStatus[];
  pairingUntil: number;
  thisDeviceRevoked: boolean;
  networkError: AppError | null;
  keyWarning: string | null;
  /** WebUntis, once set up, and the weeks fetched so far. */
  untis: { config: UntisConfig; password: string } | null;
  /** The extra's switch; not chosen yet: on where there is a login. */
  untisOn: boolean | null;
  untisCache: Map<string, WeekTable>;
  untisOffline: boolean;
  untisOffer: (UntisOffer & { password: string; school: string }) | null;
}
let state: State;
let latency = 80;
let pairingMs = 5 * 60_000;
let expiry: ReturnType<typeof setTimeout> | undefined;
/** Rejects the pairing attempt under way. */
let giveUp: (() => void) | undefined;
const failures = new Map<keyof Commands, AppError>();

// `?fail=keystore_unavailable` (or another code) starts as if the data could
// not be opened. `retryStartup` then succeeds.
const failParam = new URLSearchParams(globalThis.location?.search ?? "").get("fail");
let startupError: AppError | null = failParam
  ? appError(failParam as ErrorCode, "cannot read the data key; unlock the OS keystore: locked")
  : null;
const ALWAYS_WORK: (keyof Commands)[] = ["startupStatus", "retryStartup", "logLines", "formatLocale"];

function send(channel: string, payload: unknown) {
  for (const handler of listeners.get(channel) ?? []) handler(structuredClone(payload));
}

/** The readable form the shell puts in the log. */
function describe(e: CoreEvent): string {
  switch (e.type) {
    case "listening":
      return `listening on UDP port ${e.port}`;
    case "peer_found":
      return `peer found: ${e.name} at ${e.addr} (${e.via})`;
    case "paired":
      return `paired with ${e.name} (${e.peer_id})`;
    case "connected":
      return `connected to ${e.name} via ${{ lan: "LAN", tailnet: "Tailnet", manual: "Manual" }[e.path]} (${e.addr})`;
    case "disconnected":
      return `disconnected from ${e.name}: ${e.reason}`;
    case "sync_started":
      return `sync with ${e.name} started`;
    case "sync_finished":
      return `sync with ${e.name} finished`;
    case "revoked":
      return e.this_device
        ? "this device has been revoked by another device"
        : `${e.name} was revoked and is now refused`;
    case "pairing_ended":
      return `pairing code ${e.reason.replaceAll("_", " ")}`;
    case "peer_renamed":
      return `${e.old_name} is now called ${e.name}`;
    case "name_changed":
      return `this device is now called ${e.name}`;
    case "discovery_changed":
      return `discovery set to ${e.mode}`;
    case "info":
      return e.message;
    case "error":
      return `error: ${e.message}`;
    default:
      return e.type.replace("_", " ");
  }
}

function emit(event: CoreEvent) {
  if (event.type !== "tasks_changed" && event.type !== "peers_changed") {
    const line = { time: Date.now(), message: describe(event), error: event.type === "error" };
    log = [...log, line].slice(-300);
    send(CHANNELS.log, line);
  }
  send(CHANNELS.core, event);
}

/** Close the pairing window, if it is open. */
function endPairing(reason: PairingEnd) {
  if (!state.pairingUntil) return;
  state.pairingUntil = 0;
  clearTimeout(expiry);
  emit({ type: "pairing_ended", reason });
}

const changed = () => emit({ type: "tasks_changed" });

/** Imported entries go for good, and a calendar with nothing left with them. */
function removeImported(ids: string[]) {
  state.events = state.events.filter((e) => !ids.includes(e.id));
  for (const [uid, r] of state.imported) if (ids.includes(r.record)) state.imported.delete(uid);
  const left = (g: { id: string }) => [...state.imported.values()].some((r) => r.group === g.id);
  // With the preset made for it, if nothing else follows that.
  const used = (preset: string) => [...state.tasks, ...state.events].some((r) => r.preset === preset);
  const gone = state.imports.filter((g) => !left(g) && g.made && !used(g.preset!)).map((g) => g.preset);
  state.presets = state.presets.filter((p) => !gone.includes(p.id));
  state.imports = state.imports.filter(left);
  changed();
  return null;
}
const peersChanged = () => emit({ type: "peers_changed" });

function reset() {
  clearTimeout(expiry);
  const today = new Date();
  state = {
    name: "Study PC",
    discovery: "auto",
    presets: data.presets(),
    notes: data.notes(Date.now()),
    trash: [],
    trashDays: 30,
    notifyOnStart: false,
    imported: new Map(),
    imports: [],
    tasks: data.tasks(today),
    events: data.events(today),
    peers: data.peers(Date.now()),
    pairingUntil: 0,
    thisDeviceRevoked: false,
    networkError: null,
    keyWarning: null,
    untis: null,
    untisOn: null,
    untisCache: new Map(),
    untisOffline: false,
    untisOffer: null,
  };
  const ago = (ms: number, message: string, error = false) => ({ time: Date.now() - ms, message, error });
  log = [
    { time: 0, message: "private key: OS keystore; data key: OS keystore", error: false },
    ago(3_600_000, "listening on UDP port 47600"),
    ago(900_000, "Lost phone was revoked and is now refused"),
    ago(300_000, "connected to School laptop via Tailnet (100.64.0.7:47600)"),
    ago(60_000, "error: cannot reach Old tablet: 192.168.1.40:47600: timed out", true),
    ago(12_000, "sync with Pixel phone finished"),
  ];
}
reset();

// --- what the lists show, as in the core ----------------------------------

/** A preset that still exists decides the color. */
function paint(of: { color: string; preset: string | null }): { color: string; preset: string | null } {
  const preset = state.presets.find((p) => p.id === of.preset);
  return preset ? { color: preset.color, preset: preset.id } : { color: of.color, preset: null };
}

/** The color of one date: its own, or the series'. */
function paintDate(record: data.Task | data.CalendarEvent, exception: data.Exception | undefined) {
  return exception?.color ? paint({ color: exception.color, preset: exception.preset ?? null }) : paint(record);
}

function item(
  record: data.Task | data.CalendarEvent,
  fields: Partial<Item>,
): Item {
  return {
    id: record.id,
    date: null,
    title: record.title,
    when: null,
    end: null,
    rrule: record.rrule,
    done: false,
    ...paint(record),
    description: record.description,
    changed: false,
    remind: record.remind,
    ...fields,
  };
}

const changes = (e: data.Exception | undefined) =>
  e !== undefined &&
  [e.start, e.end, e.title, e.color, e.description].some((field) => field !== undefined);

function endOf(exception: data.Exception | undefined, at: When, length: number | null): When | null {
  if (exception?.end !== undefined) return exception.end;
  return length === null ? null : { ...at, utc_ms: at.utc_ms + length };
}

/** The dates of a series as items, cancelled ones left out. */
function expand(record: data.Task | data.CalendarEvent, from: Date, to: Date): Item[] {
  const start = "start" in record ? record.start : record.due;
  if (!start || !record.rrule) return [];
  const first = new Date(start.utc_ms);
  const time = start.all_day ? undefined : first.toTimeString().slice(0, 5);
  const length = "end" in record && record.end ? record.end.utc_ms - start.utc_ms : null;
  return occurrenceDays(addDays(first, 0), record.rrule, addDays(to, 30))
    .map((day) => {
      const date = dateKey(day);
      const exception = record.exceptions.get(date);
      if (exception?.cancelled) return null;
      const at = exception?.start ?? when(day, time);
      return item(record, {
        date,
        title: exception?.title ?? record.title,
        ...paintDate(record, exception),
        description: exception?.description ?? record.description,
        when: at,
        end: endOf(exception, at, length),
        done: "doneDates" in record && record.doneDates.has(date),
        changed: changes(exception),
      });
    })
    .filter((i): i is Item => i !== null)
    .filter((i) => i.when!.utc_ms >= from.getTime() && i.when!.utc_ms < addDays(to, 1).getTime())
    .sort((a, b) => a.when!.utc_ms - b.when!.utc_ms);
}

function taskItems(today: Date): Item[] {
  return state.tasks.flatMap((task) => {
    if (!task.rrule) return [item(task, { title: task.title, when: task.due, done: task.done })];
    const shown: Item[] = [];
    for (const occurrence of expand(task, addDays(today, -7), addDays(today, 800))) {
      if (occurrence.when!.utc_ms < today.getTime()) {
        if (!occurrence.done) shown.push(occurrence);
        continue;
      }
      shown.push(occurrence);
      if (!occurrence.done) break;
    }
    return shown;
  });
}

/** By time, undated last, one page of it. */
function page(items: Item[], offset: number, limit: number): ItemPage {
  if (limit < 1 || limit > 500) throw appError("invalid_range", "a page holds 1 to 500 entries");
  const time = (i: Item) => i.when?.utc_ms ?? Number.MAX_SAFE_INTEGER;
  const sorted = [...items].sort((a, b) => time(a) - time(b));
  return { items: sorted.slice(offset, offset + limit), total: sorted.length };
}

function dateRange(from: string, to: string): [Date, Date] {
  const [a, b] = [new Date(parseWhen(from).utc_ms), new Date(parseWhen(to).utc_ms)];
  if (b < a || b > addDays(a, 1100)) {
    throw appError("invalid_range", "a range runs forwards, over at most 1100 days");
  }
  return [a, b];
}

const dayOf = (w: When) => dateKey(new Date(w.utc_ms));

// --- editing ---------------------------------------------------------------

/** The new start and end. `null` leaves a field alone, "" removes it. */
function times(
  start: string | null,
  end: string | null,
  oldStart: When | null,
  oldEnd: When | null,
): [When | null, When | null] {
  // The mock has one time zone, so a `tz` alone changes nothing here.
  const from = start === null ? oldStart : start === "" ? null : parseWhen(start);
  let to: When | null = null;
  if (from && end !== null) to = end === "" ? null : parseWhen(end);
  else if (from && oldStart && oldEnd && from.all_day === oldStart.all_day) {
    to = { ...from, utc_ms: from.utc_ms + (oldEnd.utc_ms - oldStart.utc_ms) };
  }
  if (end !== null || start !== null) checkEnds(from, to);
  if (from && to && to.utc_ms < from.utc_ms) throw appError("end_before_start", "an event cannot end before it starts");
  return [from, to];
}

function checkEnds(from: When | null, to: When | null) {
  if (from && to && from.all_day !== to.all_day) {
    throw appError("invalid_input", "give both the start and the end a time, or neither");
  }
}

function newTitle(title: string | null, old: string): string {
  if (title === null) return old;
  if (!title.trim()) throw appError("empty_title", "the title cannot be empty");
  return title.trim();
}

/** One date of a series as it stands, cancelled or not. */
function occurrence(record: data.Task | data.CalendarEvent, date: string): Item {
  const start = "start" in record ? record.start : record.due!;
  const time = start.all_day ? undefined : new Date(start.utc_ms).toTimeString().slice(0, 5);
  const length = "end" in record && record.end ? record.end.utc_ms - start.utc_ms : null;
  const exception = record.exceptions.get(date);
  const at = exception?.start ?? when(new Date(parseWhen(date).utc_ms), time);
  return item(record, {
    date,
    title: exception?.title ?? record.title,
    ...paintDate(record, exception),
    description: exception?.description ?? record.description,
    when: at,
    end: endOf(exception, at, length),
    done: "doneDates" in record && record.doneDates.has(date),
    changed: changes(exception),
  });
}

// --- commands --------------------------------------------------------------

function findTask(id: string) {
  const task = state.tasks.find((t) => t.id === id);
  if (!task) throw appError("not_found", `nothing with id ${id}`);
  return task;
}

function series(id: string, date: string) {
  const record = [...state.tasks, ...state.events].find((r) => r.id === id);
  if (!record?.rrule) throw appError("not_repeating", `nothing repeating with id ${id}`);
  const day = new Date(parseWhen(date).utc_ms);
  const start = "start" in record ? record.start : record.due!;
  if (!occurrenceDays(addDays(new Date(start.utc_ms), 0), record.rrule, day).some((d) => dateKey(d) === date)) {
    throw appError("not_an_occurrence", `the series does not occur on ${date}`);
  }
  return record;
}

function hexColor(color: string): string {
  const value = color.trim().toLowerCase();
  if (!/^#[0-9a-f]{6}$/.test(value)) throw appError("invalid_color", "a color is written #rrggbb");
  return value;
}

function findPreset(id: string) {
  const preset = state.presets.find((p) => p.id === id);
  if (!preset) throw appError("not_found", `no preset with id ${id}`);
  return preset;
}

/**
 * What to change of color, preset and description: `null` leaves it, `""`
 * clears it. `shown` is what there is now.
 */
function details(
  color: string | null,
  preset: string | null,
  description: string | null,
  shown?: { color: string; preset: string | null },
) {
  const changes: { color?: string; preset?: string | null; description?: string | null } = {};
  if (preset) {
    if (color?.trim()) throw appError("invalid_input", "give a color or a preset, not both");
    Object.assign(changes, { color: findPreset(preset).color, preset });
  } else if (color !== null) {
    Object.assign(changes, { color: color.trim() ? hexColor(color) : data.DEFAULT_COLOR, preset: null });
  } else if (preset === "" && shown) {
    Object.assign(changes, { color: paint(shown).color, preset: null });
  }
  if (description !== null) changes.description = description.trim() || null;
  return changes;
}

function findNote(id: string) {
  const note = state.notes.find((n) => n.id === id);
  if (!note) throw appError("not_found", `nothing with id ${id}`);
  return note;
}

function noteInfo(note: data.Note): NoteInfo {
  const line = note.text.split("\n").map((l) => l.trim()).find(Boolean) ?? "";
  const { id, name, created_at, updated_at, deleted_at } = note;
  return { id, name, preview: line.slice(0, 80), ...paint(note), created_at, updated_at, deleted_at };
}

const fullNote = (note: data.Note): Note => ({ ...noteInfo(note), text: note.text, version: `${note.revision}` });

function checkRule(rrule: string | null) {
  if (rrule && !/(^|;)FREQ=(DAILY|WEEKLY|MONTHLY|YEARLY)(;|$)/.test(rrule)) {
    throw appError("invalid_rrule", "an RRULE needs FREQ=DAILY, WEEKLY, MONTHLY or YEARLY");
  }
}

const offline = () => {
  if (state.networkError) throw state.networkError;
};

function addPeer(name: string): PeerStatus {
  const peer: PeerStatus = {
    id: data.newId(),
    name,
    online: true,
    path: "lan",
    addr: "192.168.1.50:47600",
    synced: true,
    newer_format: false,
    last_sync: Date.now(),
    addresses: [{ addr: "192.168.1.50:47600", tailnet: false }],
    manual_addresses: [],
    revoked: null,
  };
  state.peers.push(peer);
  emit({ type: "paired", peer_id: peer.id, name });
  peersChanged();
  return peer;
}

function revoke(peer: PeerStatus, by: string) {
  Object.assign(peer, data.revokedPeer(peer.id, peer.name, Date.now(), by));
  emit({ type: "revoked", peer_id: peer.id, name: peer.name, this_device: false });
  peersChanged();
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Pairing outcomes chosen by what the pasted code contains. */
async function pair(code: string): Promise<string> {
  offline();
  const clean = code.replace(/[\s-]/g, "").toUpperCase();
  if (!clean.startsWith("HR1")) throw appError("invalid_pairing_code", "not a pairing code (should start with HR1)");
  if (clean.length < 8) throw appError("invalid_pairing_code", "pairing code is incomplete");
  if (clean.includes("SELF")) throw appError("own_pairing_code", "that is this device's own pairing code");
  if (clean.includes("REVOKED")) throw appError("peer_revoked", "that device has been revoked");
  await new Promise<void>((resolve, reject) => {
    giveUp = () => reject(appError("pairing_cancelled", "pairing was cancelled"));
    // SLOW gives time to press cancel.
    setTimeout(resolve, clean.includes("SLOW") ? 15_000 : latency && 1500);
  });
  giveUp = undefined;
  if (clean.includes("OFFLINE")) throw appError("peer_unreachable", "could not reach the other device: 192.168.1.50:47600: timed out");
  if (clean.includes("EXPIRED")) throw appError("pairing_rejected", "the other device ended pairing (code expired or already used?)");
  return addPeer("New device").name;
}

/** A picture that looks like a QR code. It does not scan. */
function fakeQr(): string {
  let cells = "";
  for (let y = 0; y < 25; y++) {
    for (let x = 0; x < 25; x++) {
      if ((x * 7 + y * 13 + x * y) % 3 === 0) cells += `M${x} ${y}h1v1h-1z`;
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 25 25" width="220" height="220"><path d="${cells}"/></svg>`;
}

const startupStatus = (): StartupStatus => ({
  ready: startupError === null,
  error: startupError,
  network_error: startupError ? null : state.networkError,
});

const handlers = {
  async listNotes(deleted: boolean) {
    const notes = state.notes.filter((n) => (n.deleted_at !== null) === deleted);
    notes.sort((a, b) => (b.deleted_at ?? 0) - (a.deleted_at ?? 0) || a.created_at - b.created_at);
    return notes.map(noteInfo);
  },
  async getNote(id: string) {
    return fullNote(findNote(id));
  },
  async addNote(name: string | null, color: string | null, preset: string | null) {
    const note = data.newNote("", name?.trim() || null);
    Object.assign(note, details(color, preset, null));
    state.notes.push(note);
    changed();
    return note.id;
  },
  async updateNote(id: string, name: string | null, color: string | null, preset: string | null) {
    const note = findNote(id);
    Object.assign(note, details(color, preset, null, note), { updated_at: Date.now() });
    if (name !== null) note.name = name.trim() || null;
    changed();
    return null;
  },
  async saveNote(id: string, content: string, version: string) {
    const note = findNote(id);
    const at = Number(version);
    if (!Number.isInteger(at) || at < 1 || at > note.revision) {
      throw appError("invalid_input", "unknown version of the note");
    }
    // Stands in for the real merge: lines that arrived since are kept.
    const missed = note.remote.filter((r) => r.revision > at).map((r) => r.line);
    const merged = content + missed.join("");
    const base = missed.length ? at : note.revision + 1;
    if (merged !== note.text) {
      Object.assign(note, { text: merged, revision: note.revision + 1, updated_at: Date.now() });
      changed();
    }
    return { base: `${missed.length ? base : note.revision}`, note: fullNote(note) };
  },
  async deleteNote(id: string) {
    findNote(id).deleted_at = Date.now();
    changed();
    return null;
  },
  async restoreNote(id: string) {
    findNote(id).deleted_at = null;
    changed();
    return null;
  },
  async purgeNote(id: string) {
    if (findNote(id).deleted_at === null) throw appError("invalid_input", "delete the note first");
    state.notes = state.notes.filter((n) => n.id !== id);
    changed();
    return null;
  },
  async listPresets() {
    return structuredClone(state.presets);
  },
  async addPreset(name: string | null, color: string) {
    const id = data.newId();
    state.presets.push({ id, name: name?.trim() || null, color: hexColor(color), created_at: Date.now() });
    changed();
    return id;
  },
  async updatePreset(id: string, name: string | null, color: string | null) {
    const preset = findPreset(id);
    if (color !== null) preset.color = hexColor(color);
    if (name !== null) preset.name = name.trim() || null;
    changed();
    return null;
  },
  async deletePreset(id: string) {
    const { color } = findPreset(id);
    // What followed it keeps the color.
    for (const record of [...state.tasks, ...state.events]) {
      if (record.preset === id) Object.assign(record, { color, preset: null });
      for (const exception of record.exceptions.values()) {
        if (exception.preset === id) Object.assign(exception, { color, preset: null });
      }
    }
    for (const note of state.notes) {
      if (note.preset === id) Object.assign(note, { color, preset: null });
    }
    state.presets = state.presets.filter((p) => p.id !== id);
    changed();
    return null;
  },
  async startupStatus() {
    return startupStatus();
  },
  async retryStartup() {
    startupError = null;
    state.networkError = null;
    return startupStatus();
  },
  async listTasks(
    today: string,
    from: string | null,
    to: string | null,
    status: TaskStatus,
    offset: number,
    limit: number,
  ): Promise<ItemPage> {
    let items: Item[];
    if (from !== null && to !== null) {
      const [first, last] = dateRange(from, to);
      items = state.tasks.flatMap((task) => {
        if (task.rrule) return expand(task, first, last);
        const day = task.due && dayOf(task.due);
        if (!day || day < from || day > to) return [];
        return [item(task, { when: task.due, done: task.done })];
      });
    } else if (from === null && to === null) {
      items = taskItems(new Date(parseWhen(today).utc_ms));
    } else {
      throw appError("invalid_range", "give both from and to, or neither");
    }
    return page(
      items.filter((i) => status === "all" || i.done === (status === "done")),
      offset,
      limit,
    );
  },
  async listEvents(from: string, to: string, offset: number, limit: number): Promise<ItemPage> {
    const [first, last] = dateRange(from, to);
    const items = state.events.flatMap((event) =>
      event.rrule
        ? // A month back covers any occurrence still going on.
          expand(event, addDays(first, -31), last)
        : [item(event, { when: event.start, end: event.end })],
    );
    return page(
      items.filter((i) => dayOf(i.when!) <= to && dayOf(i.end ?? i.when!) >= from),
      offset,
      limit,
    );
  },
  async snapshot(): Promise<Snapshot> {
    return {
      device_id: "mockdevice000000",
      name: state.name,
      port: 47600,
      discovery: state.discovery,
      peers: state.networkError ? [] : state.peers,
      pairing_active: Date.now() < state.pairingUntil,
      this_device_revoked: state.thisDeviceRevoked,
      network_error: state.networkError,
      key_warning: state.keyWarning,
      settings_reset: false,
    };
  },
  async logLines() {
    return log;
  },
  async formatLocale() {
    return null;
  },
  async addTask(
    title: string,
    due: string | null,
    rrule: string | null,
    _tz: string,
    color: string | null = null,
    description: string | null = null,
    preset: string | null = null,
  ) {
    if (!title.trim()) throw appError("empty_title", "a task needs a title");
    checkRule(rrule);
    if (rrule && !due) throw appError("date_required", "a repeating task needs a date");
    const extra = details(color, preset, description);
    const added = Object.assign(data.newTask(title.trim(), due ? parseWhen(due) : null, rrule || null), extra);
    state.tasks.push(added);
    changed();
    return added.id;
  },
  async addEvent(
    title: string,
    start: string,
    end: string | null,
    rrule: string | null,
    _tz: string,
    color: string | null = null,
    description: string | null = null,
    preset: string | null = null,
  ) {
    if (!title.trim()) throw appError("empty_title", "an event needs a title");
    const from = parseWhen(start);
    const to = end ? parseWhen(end) : null;
    if (to && to.utc_ms < from.utc_ms) throw appError("end_before_start", "an event cannot end before it starts");
    checkEnds(from, to);
    checkRule(rrule);
    const extra = details(color, preset, description);
    const added = Object.assign(data.newEvent(title.trim(), from, to, rrule || null), extra);
    state.events.push(added);
    changed();
    return added.id;
  },
  async previewCalendar(source: string) {
    const name = calendarName(source);
    const group = state.imports.find((g) => g.name === name);
    const preset = state.presets.find((p) => p.id === group?.preset || p.name === name);
    let ungrouped = 0;
    const entries = readCalendar(source).map(({ uid, ...entry }) => {
      const before = state.imported.get(uid);
      const record = state.events.find((e) => e.id === before?.record);
      if (record && (!preset || record.preset !== preset.id)) ungrouped++;
      return { ...entry, known: !!before };
    });
    return { text: source, name, group_color: preset?.color ?? null, ungrouped, entries, skipped: [] };
  },
  async importCalendar(
    text: string,
    options: {
      color?: string | null;
      preset?: string | null;
      include_past: boolean;
      standard_reminders: boolean;
      group?: boolean;
      link?: string | null;
    },
  ) {
    const link = /^\s*(https|webcals?):\/\/\S+\s*$/i.test(options.link ?? "") ? options.link!.trim() : null;
    let paint = details(options.color ?? null, options.preset ?? null, null);
    const result = { added: 0, known: 0, past: 0, recolored: 0, ids: [] as string[] };
    const found = readCalendar(text);
    const name = calendarName(text);
    let group = state.imports.find((g) => g.name === name);
    let made = "";
    if (options.group) {
      // A preset picked for a group only lends it its color.
      const picked = state.presets.find((p) => p.id === options.preset)?.color ?? options.color;
      const own = state.presets.find((p) => p.id === group?.preset || p.name === name);
      const id = own?.id ?? data.newId();
      if (!own) state.presets.push({ id, name, color: hexColor(picked || data.DEFAULT_COLOR), created_at: Date.now() });
      else if (picked) own.color = hexColor(picked);
      if (!own) made = id;
      paint = details(null, id, null);
    }
    group ??= { id: data.newId(), name, preset: null };
    if (options.group) group.preset = paint.preset ?? null;
    if (link) group.link = link;
    if (made) group.made = true;
    for (const entry of found) {
      const before = state.imported.get(entry.uid);
      if (before) {
        result.known++;
        const record = state.events.find((e) => e.id === before.record);
        if (options.group && record && record.preset !== paint.preset) {
          Object.assign(record, paint);
          result.recolored++;
        }
      } else if (entry.past && !options.include_past) result.past++;
      else {
        const added = Object.assign(data.newEvent(entry.title, entry.start!), paint);
        if (!entry.alarm && !options.standard_reminders) added.remind = "off";
        state.events.push(added);
        state.imported.set(entry.uid, { record: added.id, group: group.id });
        result.ids.push(added.id);
        result.added++;
      }
    }
    if ((result.added || result.recolored) && !state.imports.includes(group)) state.imports.push(group);
    if (result.added || result.recolored) changed();
    return result;
  },
  async refreshImport(id: string) {
    const group = state.imports.find((g) => g.id === id)!;
    const result = { added: 0, known: 0, past: 0, recolored: 0, ids: [] as string[] };
    for (const entry of readCalendar(group.link!)) {
      if (state.imported.has(entry.uid)) result.known++;
      else if (entry.past) result.past++;
      else {
        const added = data.newEvent(entry.title, entry.start!);
        state.events.push(added);
        state.imported.set(entry.uid, { record: added.id, group: id });
        result.ids.push(added.id);
        result.added++;
      }
    }
    if (result.added) changed();
    return result;
  },
  async eraseAll() {
    [state.tasks, state.events, state.notes, state.presets, state.trash, state.imports] = [[], [], [], [], [], []];
    state.imported.clear();
    changed();
    return null;
  },
  async emptyTrash(notes: boolean) {
    if (notes) state.notes = state.notes.filter((n) => n.deleted_at === null);
    else state.trash = [];
    changed();
    return null;
  },
  async listImports() {
    return state.imports.map(({ id, name, link }) => {
      const count = [...state.imported.values()].filter((r) => r.group === id && state.events.some((e) => e.id === r.record));
      return { id, name, count: count.length, linked: !!link };
    });
  },
  async deleteImport(id: string) {
    const ids = [...state.imported.values()].filter((r) => r.group === id).map((r) => r.record);
    return removeImported(ids);
  },
  async undoImport(ids: string[]) {
    return removeImported(ids);
  },
  async deleteTask(id: string) {
    const record = findTask(id);
    state.trash.unshift({ kind: "task", record, deleted_at: Date.now() });
    state.tasks = state.tasks.filter((t) => t.id !== id);
    changed();
    return null;
  },
  async deleteEvent(id: string) {
    const record = state.events.find((e) => e.id === id);
    if (!record) throw appError("not_found", `nothing with id ${id}`);
    state.trash.unshift({ kind: "event", record, deleted_at: Date.now() });
    state.events = state.events.filter((e) => e.id !== id);
    changed();
    return null;
  },
  async setTaskDone(id: string, done: boolean) {
    const task = findTask(id);
    if (task.rrule) throw appError("repeating_task", "a repeating task is ticked off one date at a time");
    task.done = done;
    changed();
    return null;
  },
  async setOccurrenceDone(id: string, date: string, done: boolean) {
    findTask(id);
    const task = series(id, date) as data.Task;
    if (done) task.doneDates.add(date);
    else task.doneDates.delete(date);
    changed();
    return null;
  },
  async skipOccurrence(id: string, date: string) {
    const record = series(id, date);
    record.exceptions.set(date, { ...record.exceptions.get(date), cancelled: true });
    changed();
    return null;
  },
  async restoreOccurrence(id: string, date: string) {
    const record = series(id, date);
    record.exceptions.set(date, { ...record.exceptions.get(date), cancelled: false });
    changed();
    return null;
  },
  async resetOccurrence(id: string, date: string) {
    series(id, date).exceptions.delete(date);
    changed();
    return null;
  },
  async editOccurrence(
    id: string,
    date: string,
    title: string | null,
    start: string | null,
    end: string | null,
    _tz: string | null,
    color: string | null = null,
    preset: string | null = null,
    description: string | null = null,
  ) {
    const record = series(id, date);
    if (!("start" in record) && end !== null) throw appError("invalid_input", "a task has no end");
    const current = occurrence(record, date);
    const exception = { ...record.exceptions.get(date) };
    if (start !== null || end !== null) {
      const [from, to] = times(start, end, current.when, current.end);
      if (!from) throw appError("date_required", "an occurrence needs a date");
      Object.assign(exception, { start: from, end: to });
    }
    if (title !== null) exception.title = title.trim() || undefined;
    // Empty means: as the series has it.
    if (color === "") {
      delete exception.color;
      delete exception.preset;
    } else {
      const next = details(color, preset, null, current);
      if (next.color) Object.assign(exception, { color: next.color, preset: next.preset });
    }
    if (description !== null) exception.description = description.trim() || undefined;
    record.exceptions.set(date, exception);
    changed();
    return null;
  },
  async setRepeat(id: string, date: string | null, rrule: string) {
    checkRule(rrule || null);
    const task = state.tasks.find((t) => t.id === id);
    const record = task ?? state.events.find((e) => e.id === id);
    if (!record) throw appError("not_found", `nothing with id ${id}`);
    if ((record.rrule ?? "") === rrule) return id;
    const start = "start" in record ? record.start : record.due;
    if (!start) throw appError("date_required", "a repeating task needs a date");
    const first = dateKey(new Date(start.utc_ms));
    if (!record.rrule || !date || date <= first) {
      record.rrule = rrule || null;
      changed();
      return id;
    }
    // A simple split: enough to see what the UI does with it.
    const from = occurrence(record, date);
    const before = dateKey(addDays(new Date(parseWhen(date).utc_ms), -1)).replaceAll("-", "");
    const next = {
      ...record,
      id: `${id}.${date.replaceAll("-", "")}`,
      rrule: rrule || null,
      // Only a task has these: an event must not get the field at all.
      ...("doneDates" in record && { doneDates: new Set([...record.doneDates].filter((d) => d >= date)) }),
      exceptions: new Map([...record.exceptions].filter(([d]) => rrule && d >= date)),
    };
    if ("start" in next) Object.assign(next, { start: from.when, end: from.end });
    else Object.assign(next, { due: from.when });
    record.rrule = `${record.rrule.split(";")[0]};UNTIL=${before}`;
    if (task) state.tasks.push(next as data.Task);
    else state.events.push(next as data.CalendarEvent);
    changed();
    return next.id;
  },
  async setReminder(id: string, remind: string) {
    const record = [...state.tasks, ...state.events].find((r) => r.id === id);
    if (!record) throw appError("not_found", `nothing with id ${id}`);
    record.remind = remind || null;
    changed();
    return null;
  },
  async setKeepRunning(on: boolean, open: string, quit: string) {
    // There is no window to keep.
    void [on, open, quit];
    return true;
  },
  async autostart(set: boolean | null) {
    if (set !== null) startsAtLogin = set;
    return startsAtLogin;
  },
  async backgroundSync(set: boolean | null, title: string, text: string, stop: string) {
    void [title, text, stop];
    if (set !== null) syncsInBackground = set;
    return syncsInBackground;
  },
  async setReminderOptions(on: boolean, dateFormat: string) {
    void [on, dateFormat];
    return null;
  },
  async openAppSettings() {
    // There are no app settings.
  },
  async showWindow() {
    // There is no window to show.
  },
  async notificationIcon() {
    return null;
  },
  async getNotifyOnStart() {
    return state.notifyOnStart;
  },
  async setNotifyOnStart(on: boolean) {
    state.notifyOnStart = on;
    return null;
  },
  async getTrashDays() {
    return state.trashDays;
  },
  async setTrashDays(days: number) {
    state.trashDays = days;
    changed();
    return null;
  },
  async listTrash(): Promise<Trashed[]> {
    const deleted = state.trash.map(({ kind, record, deleted_at }) => {
      const when = "start" in record ? record.start : record.due;
      const end = "end" in record ? record.end : null;
      return { kind, item: item(record, { when, end }), deleted_at };
    });
    const skipped = [...state.tasks, ...state.events].flatMap((record) =>
      [...record.exceptions]
        .filter(([, e]) => e.cancelled)
        .map(([date]) => ({
          kind: "start" in record ? ("event" as const) : ("task" as const),
          item: occurrence(record, date),
          deleted_at: null,
        })),
    );
    return [...deleted, ...skipped];
  },
  async restoreItem(id: string) {
    const found = state.trash.find((t) => t.record.id === id);
    if (!found) throw appError("not_found", `nothing with id ${id}`);
    if (found.kind === "task") state.tasks.push(found.record as data.Task);
    else state.events.push(found.record as data.CalendarEvent);
    state.trash = state.trash.filter((t) => t !== found);
    changed();
    return null;
  },
  async purgeItem(id: string) {
    if (!state.trash.some((t) => t.record.id === id)) throw appError("invalid_input", "delete it first");
    state.trash = state.trash.filter((t) => t.record.id !== id);
    changed();
    return null;
  },
  async cancelledOccurrences(id: string) {
    const record = [...state.tasks, ...state.events].find((r) => r.id === id);
    if (!record) throw appError("not_found", `nothing with id ${id}`);
    return [...record.exceptions]
      .filter(([, e]) => e.cancelled)
      .map(([date]) => occurrence(record, date))
      .sort((a, b) => a.date!.localeCompare(b.date!));
  },
  async getItem(id: string): Promise<StoredItem> {
    const task = state.tasks.find((t) => t.id === id);
    const event = state.events.find((e) => e.id === id);
    const record = task ?? event;
    if (!record) throw appError("not_found", `nothing with id ${id}`);
    return {
      id,
      kind: task ? "task" : "event",
      title: record.title,
      when: task ? task.due : event!.start,
      end: event?.end ?? null,
      rrule: record.rrule,
      done: task?.done ?? false,
      ...paint(record),
      description: record.description,
      remind: record.remind,
    };
  },
  async updateTask(
    id: string,
    title: string | null,
    due: string | null,
    _tz: string | null,
    color: string | null = null,
    description: string | null = null,
    preset: string | null = null,
  ) {
    const task = findTask(id);
    const [from] = times(due, null, task.due, null);
    if (!from && task.rrule) throw appError("date_required", "a repeating task needs a date");
    const extra = details(color, preset, description, task);
    task.title = newTitle(title, task.title);
    Object.assign(task, extra);
    task.due = from;
    changed();
    return null;
  },
  async updateEvent(
    id: string,
    title: string | null,
    start: string | null,
    end: string | null,
    _tz: string | null,
    color: string | null = null,
    description: string | null = null,
    preset: string | null = null,
  ) {
    const event = state.events.find((e) => e.id === id);
    if (!event) throw appError("not_found", `nothing with id ${id}`);
    const [from, to] = times(start, end, event.start, event.end);
    if (!from) throw appError("date_required", "an event needs a start");
    const extra = details(color, preset, description, event);
    Object.assign(event, { title: newTitle(title, event.title), start: from, end: to, ...extra });
    changed();
    return null;
  },
  async startPairing() {
    offline();
    state.pairingUntil = Date.now() + pairingMs;
    clearTimeout(expiry);
    expiry = setTimeout(() => endPairing("expired"), pairingMs);
    return { code: "HR1MOCKCODEPASTEANYHR1TEXTONTHEOTHERSIDE234567", qr_svg: fakeQr() };
  },
  async cancelPairing() {
    endPairing("cancelled");
    return null;
  },
  pair,
  async cancelPair() {
    offline();
    giveUp?.();
    giveUp = undefined;
    return null;
  },
  async setDiscovery(mode: DiscoveryMode) {
    if (mode !== state.discovery) {
      state.discovery = mode;
      emit({ type: "discovery_changed", mode });
    }
    return null;
  },
  async setName(name: string) {
    if (!name.trim()) throw appError("empty_name", "the name cannot be empty");
    if (name.trim() !== state.name) {
      state.name = name.trim();
      emit({ type: "name_changed", name: state.name });
    }
    return null;
  },
  async getUntisOn() {
    return state.untisOn ?? !!state.untis;
  },
  async setUntisOn(on: boolean) {
    state.untisOn = on;
    if (!on && state.untisOffer) await handlers.answerUntisOffer(state.untisOffer.id, false);
    return null;
  },
  async getUntis() {
    return state.untis?.config ?? null;
  },
  /** Passwords to try: "wrong" is refused, "down" cannot reach WebUntis, anything else works. */
  async connectUntis(server: string, school: string, user: string, password: string) {
    if (!password) throw appError("invalid_input", "the password is needed");
    if (!/^(https?:\/\/)?[\w-]+(\.[\w-]+)+/.test(server.trim()))
      throw appError("invalid_input", "the WebUntis server should look like school.webuntis.com");
    if (!school.trim() || !user.trim()) throw appError("invalid_input", "the school and the user name are needed");
    await sleep(400);
    if (password === "down") throw appError("untis_unavailable", "cannot reach WebUntis: connection refused");
    if (password === "wrong") throw appError("untis_login_failed", "WebUntis refused the user name or password");
    state.untis = { config: { server: server.trim(), school: school.trim(), user: user.trim() }, password };
    state.untisCache.clear();
    return { person_type: 5, person_id: 3514, class_id: 1171 };
  },
  async addUntisPresets() {
    if (!state.untis) throw appError("untis_not_set_up", "WebUntis is not set up");
    const lessons = untisWeek(mondayOf(dateKey(new Date()))).days.flatMap((d) => d.lessons);
    let added = 0;
    for (const lesson of lessons) {
      const name = lesson.subjects[0]?.long_name;
      if (!name || state.presets.some((p) => p.name?.toLowerCase() === name.toLowerCase())) continue;
      await handlers.addPreset(name, `#${lesson.colors?.back ?? "808080"}`);
      added++;
    }
    return added;
  },
  /** The laptop declines; any other device that is online accepts. */
  async sendUntis(peerId: string) {
    const peer = state.peers.find((p) => p.id === peerId && !p.revoked);
    if (!peer) throw appError("unknown_peer", `no paired peer with id ${peerId}`);
    if (!state.untis) throw appError("untis_not_set_up", "WebUntis is not set up");
    if (!peer.online) throw appError("peer_unreachable", `${peer.name} is not connected`);
    await sleep(300);
    if (/laptop/i.test(peer.name)) throw appError("untis_declined", `${peer.name} declined`);
    return null;
  },
  async untisOffer() {
    const offer = state.untisOffer;
    if (!offer) return null;
    const { id, from, server, user, replaces } = offer;
    return { id, from, server, user, replaces };
  },
  async answerUntisOffer(id: number, accept: boolean) {
    const offer = state.untisOffer;
    if (offer?.id !== id) throw appError("not_found", "that offer is gone");
    state.untisOffer = null;
    emit({ type: "untis_offer_ended" });
    if (accept) await handlers.connectUntis(offer.server, offer.school, offer.user, offer.password);
    return null;
  },
  async disconnectUntis() {
    state.untisOn ??= true;
    state.untis = null;
    state.untisCache.clear();
    return null;
  },
  async untisCachedWeek(day: string, wholeClass = false) {
    return state.untisCache.get(mondayOf(day) + wholeClass) ?? null;
  },
  async untisWeek(day: string, wholeClass = false) {
    if (!state.untis) throw appError("untis_not_set_up", "WebUntis is not set up");
    const monday = mondayOf(day);
    if (state.untisOffline) {
      const saved = state.untisCache.get(monday + wholeClass);
      if (!saved) throw appError("untis_unavailable", "cannot reach WebUntis: connection refused");
      return { table: saved, stale: true };
    }
    await sleep(300);
    if (state.untis.password === "expired") throw appError("untis_login_failed", "WebUntis refused the user name or password");
    const table = untisWeek(monday, wholeClass);
    state.untisCache.set(monday + wholeClass, table);
    return { table, stale: false };
  },
  async addAddress(peerId: string, address: string) {
    if (!/^[\w.[\]:-]+$/.test(address.trim())) throw appError("invalid_address", `invalid address "${address.trim()}"`);
    const peer = state.peers.find((p) => p.id === peerId);
    if (!peer) throw appError("unknown_peer", `no paired peer with id ${peerId}`);
    if (!peer.manual_addresses.includes(address.trim())) peer.manual_addresses.push(address.trim());
    peersChanged();
    return null;
  },
  async removeAddress(peerId: string, address: string) {
    const peer = state.peers.find((p) => p.id === peerId);
    if (!peer) throw appError("unknown_peer", `no paired peer with id ${peerId}`);
    peer.manual_addresses = peer.manual_addresses.filter((a) => a !== address);
    peersChanged();
    return null;
  },
  async removePeer(peerId: string) {
    if (!state.peers.some((p) => p.id === peerId && !p.revoked)) {
      throw appError("unknown_peer", `no paired peer with id ${peerId}`);
    }
    state.peers = state.peers.filter((p) => p.id !== peerId || p.revoked);
    peersChanged();
    return null;
  },
  async revokePeer(peerId: string) {
    const peer = state.peers.find((p) => p.id === peerId && !p.revoked);
    if (!peer) throw appError("unknown_peer", `no paired peer with id ${peerId}`);
    revoke(peer, "mockdevice000000");
    changed();
    return null;
  },
  async revokedDevices(): Promise<RevokedDevice[]> {
    return state.peers.flatMap((p) => p.revoked ?? []);
  },
  async refresh() {},
} satisfies Commands;

/** Adds the delay, the forced failures and the copying of a real call. */
const commands = Object.fromEntries(
  Object.entries(handlers).map(([name, handler]) => [
    name,
    async (...args: unknown[]) => {
      await sleep(latency);
      if (startupError && !ALWAYS_WORK.includes(name as keyof Commands)) throw startupError;
      const failure = failures.get(name as keyof Commands);
      if (failure !== undefined) {
        failures.delete(name as keyof Commands);
        throw failure;
      }
      return structuredClone(await (handler as (...a: unknown[]) => Promise<unknown>)(...args));
    },
  ]),
) as unknown as Commands;

export const mockBackend: Backend = {
  commands,
  events: createEvents(async <T>(channel: string, handler: (payload: T) => void) => {
    const set = listeners.get(channel) ?? new Set();
    listeners.set(channel, set);
    set.add(handler as (payload: unknown) => void);
    return () => void set.delete(handler as (payload: unknown) => void);
  }, CHANNELS),
};

// --- console controls ------------------------------------------------------

function peerCalled(name: string): PeerStatus {
  const peer = state.peers.find(
    (p) => !p.revoked && p.name.toLowerCase().includes(name.toLowerCase()),
  );
  if (!peer) throw new Error(`no peer called ${name}: ${state.peers.map((p) => p.name).join(", ")}`);
  return peer;
}

export const controls = {
  help() {
    console.info(
      [
        'mock.peerOffline("pixel")        mock.peerOnline("tablet", "lan" | "tailnet" | "manual")',
        'mock.newerFormat("laptop")       mock.revoke("tablet")   // as if done on another device',
        "mock.revokeThisDevice()",
        'mock.remoteTask("title")         mock.remoteEvent("title")',
        "mock.pairingUsed()               // someone enters the code this device shows",
        'mock.pairingTime(5000)           mock.renamePeer("pixel", "New phone")',
        'mock.error("text")               mock.networkError("text" | null)    mock.keyWarning(true)',
        'mock.failNext("addTask", "storage") mock.latency(2000)',
        'mock.remoteNote("Pack", "a line")   // another device adds to a note',
        "mock.offerUntis()                 // a paired device offers its WebUntis login",
        "mock.untisOffline(true)          // WebUntis cannot be reached; saved weeks are shown as stale",
        "WebUntis passwords: \"wrong\" is refused, \"down\" cannot connect, \"expired\" works once set up, then is refused.",
        "mock.empty()                     mock.reset()",
        "Pairing codes to paste: HR1 plus OFFLINE, EXPIRED, REVOKED, SELF, SLOW, or anything else to succeed.",
      ].join("\n"),
    );
  },
  /** A paired device offers its WebUntis login. */
  offerUntis(from = "Pixel phone", password = "secret") {
    // With the extra off, an offer is declined unseen.
    if (!(state.untisOn ?? !!state.untis)) return;
    state.untisOffer = {
      id: 1,
      from,
      server: "my-school.webuntis.com",
      school: "my-school",
      user: "anna",
      replaces: state.untis !== null,
      password,
    };
    emit({ type: "untis_offered", peer_id: "phone0000000000a", name: from });
  },
  /** Another device adds a line to the note whose name or first line has `part`. */
  remoteNote(part: string, line: string) {
    const note = state.notes.find((n) => (n.name ?? noteInfo(n).preview).includes(part));
    if (!note) throw new Error(`no note matches ${part}`);
    note.revision++;
    note.remote.push({ revision: note.revision, line: `${line}\n` });
    Object.assign(note, { text: `${note.text}${line}\n`, updated_at: Date.now() });
    changed();
  },
  peerOffline(name: string) {
    const peer = peerCalled(name);
    Object.assign(peer, { online: false, path: null, addr: null, synced: false });
    emit({ type: "disconnected", peer_id: peer.id, name: peer.name, reason: "timed out" });
    peersChanged();
  },
  peerOnline(name: string, path: "lan" | "tailnet" | "manual" = "lan") {
    const peer = peerCalled(name);
    const addr = path === "tailnet" ? "100.64.0.40:47600" : "192.168.1.40:47600";
    Object.assign(peer, { online: true, path, addr, synced: false });
    emit({ type: "connected", peer_id: peer.id, name: peer.name, path, addr });
    peersChanged();
    emit({ type: "sync_started", peer_id: peer.id, name: peer.name });
    setTimeout(() => {
      Object.assign(peer, { synced: true, last_sync: Date.now() });
      emit({ type: "sync_finished", peer_id: peer.id, name: peer.name });
    }, 1200);
  },
  newerFormat(name: string) {
    const peer = peerCalled(name);
    Object.assign(peer, { newer_format: true, synced: false });
    emit({ type: "error", code: "newer_data", message: `not syncing with ${peer.name}: it uses data format 5, this app understands 4. Update this app.` });
  },
  revoke(name: string) {
    revoke(peerCalled(name), "laptop000000000b");
  },
  revokeThisDevice() {
    state.thisDeviceRevoked = true;
    emit({ type: "revoked", peer_id: "mockdevice000000", name: state.name, this_device: true });
    peersChanged();
  },
  remoteTask(title = "Added on another device") {
    state.tasks.push(data.newTask(title, when(addDays(new Date(), 1))));
    changed();
  },
  remoteEvent(title = "Added on another device") {
    state.events.push(data.newEvent(title, when(addDays(new Date(), 1), "12:00")));
    changed();
  },
  pairingUsed(name = "New device") {
    if (Date.now() >= state.pairingUntil) throw new Error("no code is being shown");
    endPairing("used");
    addPeer(name);
  },
  renamePeer(name: string, to: string) {
    const peer = peerCalled(name);
    emit({ type: "peer_renamed", peer_id: peer.id, name: to, old_name: peer.name });
    peer.name = to;
    peersChanged();
  },
  /** How long pairing codes shown from now on last. */
  pairingTime(ms: number) {
    pairingMs = ms;
  },
  error(message = "something went wrong in the background", code: ErrorCode = "internal") {
    emit({ type: "error", code, message });
  },
  networkError(message: string | null = "cannot listen on UDP port 47600 (already running?)") {
    state.networkError = message === null ? null : appError("network_unavailable", message);
    peersChanged();
  },
  keyWarning(on = true) {
    state.keyWarning = on ? "The key to your data is stored next to it, so encryption protects little on this device. Set up or unlock a keystore." : null;
    peersChanged();
  },
  failNext(
    command: keyof Commands,
    code: ErrorCode = "storage",
    message = "writing tasks.automerge: no space left on device",
  ) {
    failures.set(command, appError(code, message));
  },
  untisOffline(offline: boolean) {
    state.untisOffline = offline;
  },
  latency(ms: number) {
    latency = ms;
  },
  empty() {
    Object.assign(state, { tasks: [], events: [], peers: [] });
    changed();
    peersChanged();
    state.notes = [];
    state.trash = [];
  },
  reset() {
    reset();
    failures.clear();
    changed();
    peersChanged();
  },
};

(globalThis as { mock?: typeof controls }).mock = controls;
