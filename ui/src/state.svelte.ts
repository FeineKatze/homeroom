// What the backend says, kept current for every component.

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
  /** The WebUntis login, if set up. The password is not here, only in the keystore. */
  untis: UntisConfig | null;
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
  untis: null,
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
  left?: string;
  editing?: Editing;
  /** The left tab that was open before something was opened for editing. */
  from?: string;
  /** A day to add something on. A new object each time it is asked for. */
  adding?: { date: string };
}>({});

/** Done with what was being edited: back to where it was opened from. */
export function closeEdit() {
  view.editing = undefined;
  // Unless another tab has been chosen meanwhile.
  if (view.left === "manage") view.left = view.from;
}

/** Open the add forms, to come back to where this was asked for. */
export function startAdd() {
  view.editing = undefined;
  view.adding = undefined;
  if (view.left !== "manage") view.from = view.left;
  view.left = "manage";
}

export function addOn(date: string) {
  view.editing = undefined;
  if (view.left !== "manage") view.from = view.left;
  view.left = "manage";
  view.adding = { date };
}

export function edit(kind: Editing["kind"], item: Item) {
  if (!view.editing || (view.left ?? "manage") !== "manage")
    view.from = view.left;
  view.left = "manage";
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

/** Reload everything. The answer is only used if nothing the user did has
    happened since it was asked for: it may still show what they just changed the
    other way. The reload after that action then brings the newest. */
export async function load() {
  const mine = ++latest;
  const seen = finished;
  try {
    const status = await api.commands.startupStatus();
    if (status.error) {
      app.status = "failed";
      app.error = status.error;
      return;
    }
    const [
      snapshot,
      tasks,
      events,
      notes,
      deletedNotes,
      presets,
      due,
      trash,
      trashDays,
      untis,
      untisOffer,
    ] = await Promise.all([
      api.commands.snapshot(),
      api.commands.listTasks(day(0), null, null, "all", 0, PAGE),
      api.commands.listEvents(day(0), day(EVENT_DAYS), 0, PAGE),
      api.commands.listNotes(false),
      api.commands.listNotes(true),
      api.commands.listPresets(),
      api.commands.listTasks(
        day(0),
        day(-1),
        day(MAX_REMIND_DAYS),
        "open",
        0,
        PAGE,
      ),
      api.commands.listTrash(),
      api.commands.getTrashDays(),
      api.commands.getUntis(),
      api.commands.untisOffer(),
    ]);
    // A newer load has started; its answer is the one that counts. So is none
    // while the user's own changes are on their way, or were made meanwhile.
    if (mine !== latest || pending > 0 || finished !== seen) return;
    Object.assign(app, {
      status: "ready",
      snapshot,
      tasks,
      events,
      notes,
      deletedNotes,
      presets,
      due: due.items,
      trash,
      trashDays,
      untis,
      untisOffer,
      error: undefined,
    });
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

export function hideDeletedNote(id: string) {
  app.deletedNotes = app.deletedNotes.filter((n) => n.id !== id);
}

/** Do something the user asked for, show why if it fails, and reload. */
export async function act(action: (commands: Commands) => Promise<unknown>) {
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
  await load();
}

/** Like [`act`], for a form that says itself why it did not work: returns the
    reason instead of showing it across the top. */
export async function attempt(
  action: (commands: Commands) => Promise<unknown>,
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
  await load();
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
    editing: undefined,
    from: undefined,
    adding: undefined,
  });
  const stops = [
    api.events.onCoreEvent(() => void load()),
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
