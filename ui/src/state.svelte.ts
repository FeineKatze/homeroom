// What the backend says, kept current for every component.

import { layout } from "./layout.svelte";
import { arrangement, available, type TabId } from "./tabs.svelte";
import {
  api,
  toAppError,
  type AppError,
  type ColorPreset,
  type Commands,
  type Item,
  type ItemPage,
  type NoteInfo,
  type Snapshot,
  type UntisConfig,
  type UntisOffer,
  type Trashed,
} from "./api";
import { useLocale } from "./format";
import { i18n } from "./i18n/index.svelte";
import { MAX_REMIND_DAYS } from "./itemForm";
import { backgroundSync, canSyncInBackground } from "./backgroundSync";
import { applyKeepRunning, keepRunningStored } from "./keepRunning";
import { sendReminderOptions } from "./reminderOptions";
import { remindersStored } from "./reminders";

/** How far ahead the event list looks. */
export const EVENT_DAYS = 60;
/** The most one query returns. */
const PAGE = 500;

export const app = $state<{
  status: "loading" | "ready" | "failed";
  snapshot?: Snapshot;
  tasks: ItemPage;
  events: ItemPage;
  notes: NoteInfo[];
  deletedNotes: NoteInfo[];
  presets: ColorPreset[];
  /** Whether this device reminds of tasks and events. */
  reminders: boolean;
  /** Whether closing the window leaves the app running in the tray. */
  keepRunning: boolean;
  /** Open tasks with a date, as far ahead as a reminder can reach. */
  due: Item[];
  /** Deleted tasks, events and single dates. */
  trash: Trashed[];
  /** After how many days the trash is emptied; 0 for never. */
  trashDays: number;
  /** New items start with "Also notify when it starts" ticked. Shared by all devices. */
  notifyOnStart: boolean;
  /** The WebUntis login, if set up. The password is not here, only in the keystore. */
  untis: UntisConfig | null;
  /** The WebUntis extra is switched on. Off, `untis` is `null` here too. */
  untisOn: boolean;
  /** Another device's WebUntis login, waiting to be accepted or declined. */
  untisOffer: UntisOffer | null;
  /** Why the data could not be opened or read. */
  error?: AppError;
  /** A problem the backend reported that stays until the app restarts. */
  notice?: AppError;
  /** Why the last action failed, shown for a moment. */
  failed?: AppError;
}>({
  status: "loading",
  tasks: { items: [] as Item[], total: 0 },
  events: { items: [] as Item[], total: 0 },
  notes: [],
  deletedNotes: [],
  presets: [],
  reminders: remindersStored(),
  keepRunning: keepRunningStored(),
  due: [],
  trash: [],
  trashDays: 30,
  notifyOnStart: false,
  untis: null,
  untisOn: false,
  untisOffer: null,
});

/** `YYYY-MM-DD`, in local time. */
function day(offset: number): string {
  const now = new Date();
  const date = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() + offset,
  );
  return date.toLocaleDateString("sv");
}

/** A row that was clicked to be changed. */
export interface Editing {
  kind: "task" | "event";
  item: Item;
}

/** What the panels show, where one has a say in the other. */
export const view = $state<{
  /** The tab chosen in the left panel (on a phone, the one tab), and in the
      right one. See `shown` for what is on screen. */
  left?: string;
  right?: string;
  editing?: Editing;
  /** The left tab that was open before something was opened for editing. */
  from?: string;
  /** A day to add something on. A new object each time it is asked for. */
  adding?: { date: string };
}>({});

export type Side = "left" | "right";

/** The tabs that can be open on a side. A phone has one, with all its tabs. */
export function panel(side: Side): TabId[] {
  const { first, second } = arrangement(layout.phone);
  const ids: TabId[] = !layout.phone
    ? side === "left" ? first : second
    : side === "left" ? [...first, ...second, "manage"] : [];
  return available(ids, !!app.untis);
}

const sideOf = (id: TabId): Side => (!layout.phone && arrangement(false).second.includes(id) ? "right" : "left");

/** The tab on screen: the chosen one, if it is (still) there, else the first. */
export function shown(side: Side): TabId | undefined {
  const tabs = panel(side);
  return tabs.find((t) => t === view[side]) ?? tabs[0];
}

export const isShown = (id: TabId) => shown(sideOf(id)) === id;

export function showTab(id: TabId) {
  view[sideOf(id)] = id;
}

/** To the add forms, remembering what they cover. */
function openManage() {
  const side = sideOf("manage");
  if (!isShown("manage")) view.from = shown(side);
  view[side] = "manage";
}

/** Done with what was being edited: back to where it was opened from. */
export function closeEdit() {
  view.editing = undefined;
  // Unless another tab has been chosen meanwhile.
  if (isShown("manage")) view[sideOf("manage")] = view.from;
}

/** Open the add forms, to come back to where this was asked for. */
export function startAdd() {
  view.editing = undefined;
  view.adding = undefined;
  openManage();
}

export function addOn(date: string) {
  view.editing = undefined;
  openManage();
  view.adding = { date };
}

export function edit(kind: Editing["kind"], item: Item) {
  if (!view.editing || !isShown("manage")) view.from = shown(sideOf("manage"));
  view[sideOf("manage")] = "manage";
  const open = view.editing?.item;
  // Clicking the open row again keeps what has been typed.
  if (open?.id !== item.id || open.date !== item.date)
    view.editing = { kind, item };
}

let latest = 0;
/** Actions of the user that are still waiting for the backend. */
let pending = 0;
/** Counts every action that has finished, to tell a reload that began before it. */
let finished = 0;
/** An event (other than a change of the data) came while an action was waiting. */
let missed = false;

/** A core event: reload, unless an action of the user is under way. Its own
    changes are announced too, and its reload follows anyway, with less to ask for. */
function onEvent(type: string) {
  if (pending === 0) return void load();
  if (type !== "tasks_changed") missed = true;
}

/** After an action: what came meanwhile and was not asked for. */
function catchUp() {
  if (!missed || pending > 0) return;
  missed = false;
  void load();
}

/** What a reload brings: after something is done to tasks and events only those
    need asking for, which is a good deal faster on a phone. */
export type Scope = "items" | "notes" | "all";

const FETCH = {
  items: async () => {
    const [tasks, events, due, trash] = await Promise.all([
      api.commands.listTasks(day(0), null, null, "all", 0, PAGE),
      api.commands.listEvents(day(0), day(EVENT_DAYS), 0, PAGE),
      api.commands.listTasks(day(0), day(-1), day(MAX_REMIND_DAYS), "open", 0, PAGE),
      api.commands.listTrash(),
    ]);
    return { tasks, events, due: due.items, trash };
  },
  notes: async () => {
    const [notes, deletedNotes] = await Promise.all([api.commands.listNotes(false), api.commands.listNotes(true)]);
    return { notes, deletedNotes };
  },
  rest: async () => {
    const [snapshot, presets, trashDays, notifyOnStart, untisOn, untis, untisOffer] = await Promise.all([
      api.commands.snapshot(),
      api.commands.listPresets(),
      api.commands.getTrashDays(),
      api.commands.getNotifyOnStart(),
      api.commands.getUntisOn(),
      api.commands.getUntis(),
      api.commands.untisOffer(),
    ]);
    const login = untisOn ? untis : null;
    return { snapshot, presets, trashDays, notifyOnStart, untisOn, untis: login, untisOffer };
  },
};
type Group = keyof typeof FETCH;
/** The newest reload that asked for each group; an older answer is dropped. */
const newest: Record<Group, number> = { items: 0, notes: 0, rest: 0 };

/** Reload what `scope` covers. An answer is only used if nothing the user did
    has happened since it was asked for: it may still show what they just changed
    the other way. The reload after that action then brings the newest. */
export async function load(scope: Scope = "all") {
  const mine = ++latest;
  const seen = finished;
  const groups: Group[] = scope === "all" ? ["items", "notes", "rest"] : [scope];
  for (const group of groups) newest[group] = mine;
  try {
    if (scope === "all") {
      const status = await api.commands.startupStatus();
      if (status.error) {
        app.status = "failed";
        app.error = status.error;
        return;
      }
    }
    const answers = await Promise.all(groups.map((group) => FETCH[group]()));
    // Not while the user's own changes are on their way, or were made meanwhile.
    if (pending > 0 || finished !== seen) return;
    let used = false;
    groups.forEach((group, i) => {
      // A newer reload of the same part has started; its answer counts.
      if (newest[group] !== mine) return;
      Object.assign(app, answers[i]);
      used = true;
    });
    if (used && scope === "all") Object.assign(app, { status: "ready", error: undefined });
  } catch (e) {
    app.status = "failed";
    app.error = toAppError(e);
  }
}

let forget: ReturnType<typeof setTimeout> | undefined;

/** Take an item out of the lists at once, before the backend has answered: the
    reload that follows puts it back if the deletion failed. */
export function hideItem(id: string) {
  hideWhere((i) => i.id === id);
}

/** Like [`hideItem`], for one date of a series. */
export function hideDate(id: string, date: string) {
  hideWhere((i) => i.id === id && i.date === date);
}

function hideWhere(gone: (item: Item) => boolean) {
  const without = (page: ItemPage): ItemPage => {
    const items = page.items.filter((i) => !gone(i));
    return { items, total: Math.max(0, page.total - (page.items.length - items.length)) };
  };
  app.tasks = without(app.tasks);
  app.events = without(app.events);
  app.due = app.due.filter((i) => !gone(i));
}

/** Show a task as done or open at once, as [`hideItem`] does for deleting. With
    a `date`, that date of a series. */
export function markDone(id: string, date: string | null, done: boolean) {
  const mark = (i: Item) => (i.id === id && (!date || i.date === date) ? { ...i, done } : i);
  app.tasks = { ...app.tasks, items: app.tasks.items.map(mark) };
  // Open tasks only: one that is done leaves this list.
  app.due = done ? app.due.filter((i) => i.id !== id || (date !== null && i.date !== date)) : app.due.map(mark);
}

export function hideNote(id: string) {
  app.notes = app.notes.filter((n) => n.id !== id);
}

/** Take a line out of "Recently deleted" at once, as [`hideItem`] does. Without a
    `date` every line of the item goes. */
export function hideTrashed(id: string, date?: string | null) {
  app.trash = app.trash.filter((t) => t.item.id !== id || (date != null && t.item.date !== date));
}

/** Empty one of the "Recently deleted" lists at once, as [`hideItem`] does.
    Single dates of series can only be restored, so they stay. */
export function hideAllTrashed() {
  app.trash = app.trash.filter((t) => t.item.date);
}

export function hideAllDeletedNotes() {
  app.deletedNotes = [];
}

export function hideDeletedNote(id: string) {
  app.deletedNotes = app.deletedNotes.filter((n) => n.id !== id);
}

/** Do something the user asked for, show why if it fails, and reload what it
    can have changed (`scope`). */
export async function act(action: (commands: Commands) => Promise<unknown>, scope: Scope = "all") {
  pending++;
  try {
    await action(api.commands);
    app.failed = undefined;
  } catch (e) {
    app.failed = toAppError(e);
    clearTimeout(forget);
    forget = setTimeout(() => (app.failed = undefined), 8000);
  } finally {
    pending--;
    finished++;
  }
  await load(scope);
  catchUp();
}

/** Like [`act`], for a form that says itself why it did not work: returns the
    reason instead of showing it across the top. */
export async function attempt(
  action: (commands: Commands) => Promise<unknown>,
  scope: Scope = "all",
): Promise<string | undefined> {
  let failed: AppError | undefined;
  pending++;
  try {
    await action(api.commands);
  } catch (e) {
    failed = toAppError(e);
  } finally {
    pending--;
    finished++;
  }
  await load(scope);
  catchUp();
  if (!failed) return;
  return (
    (i18n.t.errors as Partial<Record<string, string>>)[failed.code] ??
    failed.message
  );
}

export async function retry() {
  app.status = "loading";
  await api.commands.retryStartup();
  await load();
}

/** Load, and reload on every change. Returns what stops it. */
export function start(): () => void {
  // Nothing from an earlier run is shown before it has been read again.
  app.status = "loading";
  app.reminders = remindersStored();
  app.keepRunning = keepRunningStored();
  Object.assign(view, {
    left: undefined,
    right: undefined,
    editing: undefined,
    from: undefined,
    adding: undefined,
  });
  const stops = [
    api.events.onCoreEvent((event) => onEvent(event.type)),
    api.events.onError((e) => {
      // Other errors, such as an unreachable device, only belong in the log.
      if (e.code === "newer_data")
        app.notice = { code: e.code, message: e.message };
    }),
  ];
  const onVisible = () => {
    if (document.visibilityState !== "visible") return;
    void api.commands.refresh();
    // It may have been stopped from its notification.
    if (canSyncInBackground()) void backgroundSync(null);
  };
  document.addEventListener("visibilitychange", onVisible);
  // The date changes at midnight, which no event announces.
  const timer = setInterval(() => void load(), 60_000);
  void Promise.all(stops)
    .then(() => api.commands.formatLocale())
    .then(useLocale)
    .finally(() => {
      void load();
      // Without a tray this time the choice is kept for the next start.
      // The notification's words may have changed; the phone starts the service.
      if (canSyncInBackground()) void backgroundSync(null);
      sendReminderOptions(app.reminders);
      void (async () => {
        if (app.keepRunning) app.keepRunning = await applyKeepRunning(true);
        // A start at login is hidden; without the tray it must not stay so.
        if (!app.keepRunning) await api.commands.showWindow();
      })();
    });
  return () => {
    clearInterval(timer);
    document.removeEventListener("visibilitychange", onVisible);
    for (const stop of stops) void stop.then((s) => s());
  };
}
