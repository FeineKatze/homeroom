// Which tabs are where, arranged by the user, for this device. A PC has a main
// and a side panel, a phone a bottom and a top bar; `first` and `second` are
// those, and `hidden` holds the tabs that are not shown.

export const TAB_IDS = ["manage", "calendar", "webuntis", "notes", "settings", "lists", "devices"] as const;
export type TabId = (typeof TAB_IDS)[number];

export const SLOTS = ["hidden", "first", "second"] as const;
export type Slot = (typeof SLOTS)[number];
export type Arrangement = Record<Slot, TabId[]>;

/** Why an arrangement is not possible. */
export type Refusal = "fixed" | "empty" | "full";

const DEFAULTS: Record<"pc" | "phone", Arrangement> = {
  pc: { hidden: [], first: ["manage", "calendar", "webuntis", "notes", "settings"], second: ["lists", "devices"] },
  // Adding is a screen of its own on a phone, not a tab.
  phone: { hidden: [], first: ["lists", "calendar", "webuntis", "notes"], second: ["devices", "settings"] },
};

/** These cannot be hidden: without them there is no way back, or no way to add.
    (A phone's + button is on the Tasks tab.) */
const FIXED = { pc: ["settings", "manage"], phone: ["settings", "lists"] };
/** How many fit in a phone's bars. */
const PHONE_ROOM = { first: 5, second: 3 };

const kind = (phone: boolean) => (phone ? "phone" : "pc");
const key = (phone: boolean) => `tabs.${kind(phone)}`;
const copy = (a: Arrangement): Arrangement => ({ hidden: [...a.hidden], first: [...a.first], second: [...a.second] });

function refusal(a: Arrangement, phone: boolean): Refusal | undefined {
  if (a.hidden.some((id) => FIXED[kind(phone)].includes(id))) return "fixed";
  // WebUntis is only there with a login: it cannot be the only one.
  if (!a.first.some((id) => id !== "webuntis")) return "empty";
  if (phone && (a.first.length > PHONE_ROOM.first || a.second.length > PHONE_ROOM.second)) return "full";
}

/** What was stored, as far as it makes sense: a tab it does not know of (from a
    newer version) is dropped, one it misses is put where it is by default. */
function load(phone: boolean): Arrangement {
  const fallback = DEFAULTS[kind(phone)];
  const all = SLOTS.flatMap((slot) => fallback[slot]);
  try {
    const stored = JSON.parse(globalThis.localStorage?.getItem(key(phone)) ?? "null") as Arrangement | null;
    if (!stored) return copy(fallback);
    const seen: TabId[] = [];
    const result: Arrangement = { hidden: [], first: [], second: [] };
    for (const slot of SLOTS)
      for (const id of stored[slot] ?? [])
        if (all.includes(id) && !seen.includes(id)) {
          seen.push(id);
          result[slot].push(id);
        }
    for (const slot of SLOTS) result[slot].push(...fallback[slot].filter((id) => !seen.includes(id)));
    return refusal(result, phone) ? copy(fallback) : result;
  } catch {
    return copy(fallback);
  }
}

const tabs = $state({ pc: load(false), phone: load(true) });

export const arrangement = (phone: boolean): Arrangement => tabs[kind(phone)];

/** Puts a tab at `index` of a slot, or says why that cannot be. */
export function moveTab(phone: boolean, id: TabId, slot: Slot, index: number): Refusal | undefined {
  const next = copy(arrangement(phone));
  for (const s of SLOTS) next[s] = next[s].filter((other) => other !== id);
  next[slot].splice(index, 0, id);
  const why = refusal(next, phone);
  if (why) return why;
  tabs[kind(phone)] = next;
  globalThis.localStorage?.setItem(key(phone), JSON.stringify(next));
}

export function resetTabs(phone: boolean) {
  tabs[kind(phone)] = copy(DEFAULTS[kind(phone)]);
  globalThis.localStorage?.removeItem(key(phone));
}

/** The tabs of `ids` there are now: WebUntis only with a login. */
export const available = (ids: readonly TabId[], untis: boolean): TabId[] =>
  ids.filter((id) => id !== "webuntis" || untis);
