# UI API

The contract between a frontend and the Tauri shell
(`app/src-tauri/src/lib.rs`). Everything a UI can ask or be told is here.
**⚠ n** marks something unclear or inconsistent; see [the list](#open-points).

The TypeScript types are generated from the Rust code into
`ui/src/api/bindings.ts`; a UI imports `api` from `ui/src/api` and nothing else.
The `When`, `Item`, `StoredItem`, `PeerStatus` and `Snapshot` there match the
ones below.
After changing a command or one of these types, run

```sh
UPDATE_BINDINGS=1 cargo test -p homeroom-app --features typegen bindings
```

and commit the result; CI fails otherwise. Rust types are annotated behind the
`specta` feature of `core`, which only this export turns on.

This describes the code as it is. It does not promise behaviour the code does not
have.

## Platforms

"All" means Linux, Windows and Android. There is no iOS or macOS build.

| Feature | Linux | Windows | Android |
|---|---|---|---|
| All commands and events below | yes | yes | yes |
| `start_pairing` returns a QR code | yes | yes | no (`qr_svg` is `""`) |
| Scanning a QR code (web view camera, not a command) | no | no | yes |
| `format_locale` returns a tag | usually | yes | no (`null`) |
| Peers found through `tailscale status` | yes | yes | no (stored addresses only) |
| Data key in the OS keystore | if a Secret Service runs | yes | yes |

## Conventions

- **Calling.** `invoke(name, args)`. Argument names are camelCase in JavaScript:
  Rust's `peer_id` is `peerId`. Fields of returned values and event payloads stay
  snake_case.
- **Errors.** A failing command rejects with an `AppError`: a stable `code`
  and an English `message` with the details. Decide by the code; see
  [error codes](#error-codes). Tauri itself rejects with a string (a wrong
  argument, say); `toAppError` in `ui/src/api` turns either into an `AppError`.
- **Times.** `utc_ms`, `last_sync` and `LogLine.time` are Unix milliseconds.
- **Dates** are `YYYY-MM-DD`. **Local date-times** are `YYYY-MM-DDTHH:MM` (a
  space instead of `T` also works), read in the zone passed as `tz`.
- **Time zones** are IANA names (`Europe/Berlin`).
- **IDs** are opaque strings.
- **Text from other devices** (titles, device names) is untrusted. Show it as
  text, never as HTML.

## Types

```ts
type DiscoveryMode = "lan" | "auto" | "known";
type ConnPath = "lan" | "tailnet" | "manual";

interface When {
  utc_ms: number;
  tz: string;        // the zone it was entered in
  all_day: boolean;  // a date without time; utc_ms is the start of that day in tz
}

/** One line of a list: a one-off record, or one date of a repeating one. */
interface Item {
  id: string;            // the record or series
  date: string | null;   // which occurrence; null if it does not repeat
  title: string;
  when: When | null;     // task: due; event: start. null only for undated tasks
  end: When | null;      // events only (⚠ 2)
  rrule: string | null;  // without the "RRULE:" prefix
  done: boolean;         // always false for events
  color: string;         // "#rrggbb", "#808080" unless set
  preset: string | null; // id of the preset the color comes from
  description: string | null;
  changed: boolean;      // this date was moved or renamed
}

/** A task or event as stored: for a series, the series rather than one date. */
interface StoredItem {
  id: string;
  kind: "task" | "event";
  title: string;
  when: When | null;
  end: When | null;
  rrule: string | null;
  done: boolean;       // only one-off tasks
  color: string;
  preset: string | null;
  description: string | null;
}

interface PeerStatus {
  id: string;
  name: string;
  online: boolean;
  path: ConnPath | null;   // while online
  addr: string | null;     // while online, "ip:port" or "[v6]:port"
  synced: boolean;         // online and both have the same data
  newer_format: boolean;   // online, but it uses newer data: nothing is synced
  last_sync: number | null;
  addresses: { addr: string; tailnet: boolean }[];  // reported by the peer
  manual_addresses: string[];                       // typed in by the user
  revoked: RevokedDevice | null;  // set: refused everywhere, for good
}

interface RevokedDevice {
  id: string;             // device ID, or certificate fingerprint if unknown
  name: string | null;
  revoked_at: number | null;
  revoked_by: string | null;  // device ID
  this_device: boolean;
}

interface Snapshot {
  device_id: string;
  name: string;              // this device
  port: number;              // UDP
  discovery: DiscoveryMode;
  peers: PeerStatus[];       // empty if networking is off
  pairing_active: boolean;   // a code is waiting to be used
  this_device_revoked: boolean;  // another device shut this one out
  network_error: AppError | null;  // set: networking is off, data still works
  key_warning: string | null;    // set: the data key is only in a file
  settings_reset: boolean;       // settings.json was damaged at this start
}

interface AppError { code: ErrorCode; message: string }
interface PairingOffer { code: string; qr_svg: string }
interface LogLine { time: number; message: string; error: boolean }
```

## Commands

### Reading

#### `snapshot() → Snapshot`

Settings, peers and state, without the lists. All platforms.

#### `list_tasks({ today, from, to, status, offset, limit }) → ItemPage`

```ts
type TaskStatus = "all" | "open" | "done";
interface ItemPage { items: Item[]; total: number }  // total: before paging
```

- **Without a range** (`from` and `to` both `null`): what is current on `today`.
  Every one-off task, done or not; for a repeating task the unfinished dates of
  the last 7 days, then the next date (and the one after it once that is done),
  looking up to 800 days ahead.
- **With a range** (both dates, inclusive): everything due in it, **every** date
  of a repeating task included. Undated tasks are left out.

Sorted by due time, undated last; equal ones by creation. Cancelled dates are
absent. `limit` is 1 to 500.

Errors: `invalid_date`, `invalid_range` (backwards, over 1100 days, only one end,
or a bad `limit`).

#### `list_events({ from, to, offset, limit }) → ItemPage`

Every event touching the range, inclusive, by start time: one that began earlier
and is still going on is included, and every date of a repeating event. Errors as
above.

Paging is by position, so a change between two pages can shift an entry. After
`tasks_changed`, fetch the visible pages again.

#### `log_lines() → LogLine[]`

The last 300 log lines, oldest first. All platforms. No errors. Lines written
during startup have `time: 0`.

#### `format_locale() → string | null`

The system's regional format as a tag such as `de-DE`, for `Intl`. `null` means
use the web view's default. Linux: from `LC_ALL`, `LC_TIME` or `LANG`, `null` for
`C`/`POSIX`. Windows: the user's regional format (not hand-customised patterns).
Android: always `null`. No errors.

#### `set_keep_running(on: boolean, open: string, quit: string) → boolean`

Whether closing the window leaves the app running with a tray icon; `open` and `quit`
name its menu entries. The UI stores the choice and sends it after every start.
`false` if no tray icon could be made (and always on Android); closing then quits.
No errors, and it works even when startup failed.

#### `notification_icon() → string | null`

A file to show in notifications, on Linux only; `null` elsewhere. No errors.

#### `autostart(set: boolean | null) → boolean`

Whether the app starts at login (with `--hidden`), after changing that if `set` is not
`null`. The system holds the setting; a result unlike `set` means it could not be
changed. Always `false` on Android.

#### `background_sync(set: boolean | null, title: string, text: string, stop: string) → boolean`

Android: whether the app syncs in the background (a service with a permanent
notification), after changing that if `set` is not `null`. `title`, `text` and `stop`
are the words of the notification, kept on the phone as the service shows it without
the UI. The UI calls it with `null` at every start. Always `false` on a computer.
No errors.

#### `set_reminder_options(on: boolean, date_format: string) → null`

Tells the core whether this device reminds and how dates are written (a date format of
the settings), so that on Android it can ring reminders without the UI. The UI sends it
at every start and when either changes; only Android needs it. Errors: startup failed.

#### `open_app_settings() → null`

Android: opens this app's page in the phone's settings (battery use). No errors.

#### `show_window() → null`

Shows the window. A start with `--hidden` has none until the UI calls this or keeps
the app in the tray. No errors.

### Notes

Plain text, synced, merged character by character. Changes send `tasks_changed`.

```ts
interface NoteInfo {
  id: string;
  name: string | null;       // optional
  preview: string;           // first non-empty line, at most 80 characters
  color: string;             // "#rrggbb"
  preset: string | null;
  created_at: number;
  updated_at: number;
  deleted_at: number | null; // set while in "Recently deleted"
}
interface Note extends NoteInfo { text: string; version: string }
interface SavedNote { base: string; note: Note }
```

- `list_notes({ deleted }) → NoteInfo[]`: oldest first, or with `deleted`, last
  deleted first.
- `get_note({ id }) → Note`
- `add_note({ name, color, preset }) → string`, the new id. All optional.
- `update_note({ id, name, color, preset })`: as for items, `null` leaves a field
  and `""` removes it.
- `save_note({ id, content, version }) → SavedNote`
- `delete_note({ id })`, `restore_note({ id })`
- `purge_note({ id })`: for good; only a deleted note.

Errors: `not_found`, `invalid_input` (unknown version, or purging a note that is
not deleted), `invalid_color`, `newer_data`.

**Saving.** `content` is the whole text, and `version` is the version it was
written against: what `get_note` or the last save returned. Text that arrived
from elsewhere since then is merged in, not overwritten. In the answer:

- if the editor still shows `content`, show `note.text` and save next from
  `note.version`;
- if the user has typed on meanwhile, leave the editor and save next from `base`.

When `tasks_changed` arrives for an open note with unsaved text, save first; the
answer holds the merged text. Keeping the cursor in place is up to the UI. Save
when typing pauses, not on every key.

A note deleted on one device and written in on another stays deleted, with the
new text, and can be restored.

### Color presets

```ts
interface ColorPreset { id: string; name: string | null; color: string; created_at: number }
```

Synced like everything else; changes send `tasks_changed`.

- `list_presets() → ColorPreset[]`, oldest first.
- `add_preset({ name, color }) → string`, the new id. The name is optional.
- `update_preset({ id, name, color })`: `null` leaves a field alone, `name: ""`
  removes the name.
- `delete_preset({ id })`: whatever followed it keeps its color as its own.

Errors: `invalid_color`, `not_found`.

### Tasks and events

All platforms. All commands that change data fail with `newer_data` when the data
is newer than the app, and with `storage` if the file cannot be written.

**Color and description** belong to a task or event, and for a repeating one to
the whole series unless a date has its own (`edit_occurrence`).

- `preset` is the id of a [color preset](#color-presets). The item then follows
  it: recoloring the preset recolors the item.
- `color` is a color of its own, `#rrggbb` (`invalid_color`), and ends following
  a preset. `""` removes it, leaving `#808080`. Sending both a color and a preset
  is `invalid_input`.
- `preset: ""` stops following and keeps the color shown.
- `description` is free text, trimmed; `""` removes it.

Leaving one out (or `null`) does not set or change it. The generated TypeScript
functions want all of them, so pass `null` there.

**Times are optional.** `YYYY-MM-DD` means no time (`all_day` is true);
`YYYY-MM-DDTHH:MM` has one. This holds for task due dates and event starts and
ends.

#### `add_task({ title, due, rrule, tz, color?, description?, preset? }) → void`

`title: string`, `due: string | null` (date or local date-time), `rrule: string |
null`, `tz: string`. Empty strings count as null. The title is trimmed.

Errors: `empty_title`, `invalid_date`, `unknown_time_zone` (only checked when
`due` is given), `invalid_rrule`, `date_required` (a repeating task).

#### `add_event({ title, start, end, rrule, tz, color?, description?, preset? }) → void`

`start: string` (a date means all day), `end: string | null`.

Errors: `empty_title`, `invalid_date`, `unknown_time_zone`, `invalid_rrule`,
`end_before_start`.

For all-day events, `end` is the **last** day, inclusive (**⚠ 2**).

Rules: `FREQ=DAILY|WEEKLY|MONTHLY|YEARLY` plus RFC 5545 parts such as `BYDAY`,
`COUNT`, `UNTIL`, `INTERVAL`. `BYHOUR`, `BYMINUTE` and `BYSECOND` are refused.

For an event, the start and the end both have a time or neither has
(`invalid_input`). `add_event` returns the new event's id.

#### `set_repeat({ id, date, rrule }) → string`

Change how a task or event repeats, from the date `date` on (`null`: all of it).
`rrule: ""` means once. A series is split: the old one ends the day before, the
new one takes the later dates' ticks and changes. Returns the id of the record
that has `date` afterwards. Errors: `not_found`, `invalid_rrule`,
`date_required`, `not_an_occurrence`, `invalid_date`.

#### `preview_calendar({ source }) → CalendarPreview`, `import_calendar({ text, options }) → Imported`

Adding a calendar (`.ics`). `source` is the pasted text of one, or an `https://` or
`webcal://` link to one, which is downloaded (at most 10 MB; `http://` is refused).
Nothing is saved by the preview. Its `entries` are events and to-dos, earliest first:
`past` ones are over, `known` ones were imported before; `skipped` lists what the app
cannot hold, with a `reason`. Show `past` and `known` ones as left out.

`import_calendar` takes the preview's `text`, so a link is not downloaded twice, and
`options`: `color` or `preset` for all of them, `include_past`, and `standard_reminders`
(without it, entries with no alarm of their own do not remind). `link` is the preview's
`source`: if it is a link, the group keeps it for refreshing (pasted text is ignored).
The link is synced to the paired devices like the entries. It returns how many
were `added`, `known` and `past`. Entries are matched by the file's `UID`, or within a
group by kind, title and start (some sites make new `UID`s for every download), so
importing again never overwrites; deleted ones count as known until removed for good.

Errors: `not_a_calendar`, `calendar_unavailable`, `invalid_input` (too large).

**Groups.** What comes from one calendar belongs to a group, named by the calendar
(`preview.name`). With `options.group` the group follows one color preset of that name
(made if missing; `options.color`, or the color of `options.preset`, which is then not
followed itself), and entries imported earlier move to it too:
`preview.ungrouped` says how many, `group_color` the color the group has.
The result's `recolored` counts them and `ids` lists what was added.

- `list_imports() → ImportGroup[]` (`id`, `name`, `count`, `linked`).
- `refresh_import({ id }) → Imported`: downloads a `linked` group's calendar again and
  adds what is new and not past, in the group's color. It changes and removes nothing.
  Errors as for the preview.
- `delete_import({ id })`: removes the group's tasks and events **for good**, not to
  "Recently deleted", so that the file can be imported again.
- `undo_import({ ids })`: the same for what one import added. Colors it changed stay.

A group left empty is removed, with the preset the import made if nothing else follows it.

#### `empty_trash({ notes: boolean }) → null`

Deletes for good everything in "Recently deleted": the notes, or else the tasks and
events. Single skipped dates of series stay.

#### `erase_all() → null`

Removes all tasks, events, notes, color presets and import groups for good, "Recently
deleted" included, **on every paired device** once synced. Paired devices, settings and
the WebUntis login stay. Ask before calling it.

#### `get_notify_on_start() → boolean`, `set_notify_on_start(on) → null`

Whether the forms tick "Also notify when it starts" for new items. Kept with the data, so
it is the same on all devices. Items that exist are not changed.

#### `set_reminder({ id, remind }) → void`

Tasks and events. `""`: the standard time (15 minutes before, or 08:00 on the
day for one without a time). `"off"`: none. Minutes before it is due or starts,
negative for after it (`"-480"`). `"d2@18:00"`: at 18:00, 2 days before. Items
carry it as `remind`, `null` for standard. Any of these may end in `+start` (`"30+start"`,
`"off+start"`, `"+start"` for standard): it also rings at the start, for something with a
time; a whole day has no start. `add_task` returns the new task's id.
Errors: `not_found`, `invalid_input`.

#### Recently deleted

`delete_task` and `delete_event` only mark the record. It is then left out of
every list and `get_item` says `not_found`.

```ts
interface Trashed { kind: "task" | "event"; item: Item; deleted_at: number | null }
```

- `list_trash() → Trashed[]`: deleted records, last deleted first; then the
  skipped dates of series (`item.date` set, `deleted_at` null).
- `restore_item({ id })`: a record. A skipped date: `restore_occurrence`.
- `purge_item({ id })`: for good; only a deleted record (`invalid_input`).
- `get_trash_days() → number`, `set_trash_days({ days })`: after how long deleted
  tasks, events and notes are removed for good. Default 30, 0 for never. Synced.
  Skipped dates are not removed. `list_trash` does the removing.

#### `set_task_done({ id, done: boolean }) → void`

For one-off tasks. Errors: `not_found`, `repeating_task`.

#### `set_occurrence_done({ id, date, done }) → void`

For one date of a repeating task. Errors: `not_found` (unknown, or not a task),
`not_repeating`, `not_an_occurrence`, `invalid_date`.

#### `skip_occurrence({ id, date }) → void`

Cancel one date of a repeating task or event. Errors as above.

#### `restore_occurrence({ id, date }) → void`

Bring a cancelled date back, with any changes it had.

#### `edit_occurrence({ id, date, title, start, end, tz, color, preset, description }) → void`

`color`, `preset` and `description` work as above, but for this date only, and
`""` for `color` or `description` goes back to what the series has.

Move or rename one date of a repeating task or event. `date` is the date the rule
gives it, even if it was already moved. `null` leaves a field as it is.

- `title`: `""` follows the series' title again.
- `start`: date or local date-time. The length is kept unless `end` is given.
- `end`: events only; `""` means this date has no end.
- `tz`: the zone of `start` and `end`. Alone, it moves the current clock times
  into that zone.

Errors: `not_repeating`, `not_an_occurrence`, `invalid_date`,
`unknown_time_zone`, `end_before_start`, `invalid_input` (an end for a task).

#### `reset_occurrence({ id, date }) → void`

Drop every change to one date, cancelling included.

#### `cancelled_occurrences({ id }) → Item[]`

The cancelled dates of a series, oldest first, so that they can be shown and
restored. Lists do not contain them.

#### `get_item({ id }) → StoredItem`

To fill an edit form: an `Item` of a series shows one date, not the series.
Errors: `not_found`.

#### `update_task({ id, title, due, tz, color?, description?, preset? }) → void`

`null` leaves a field as it is, so send only what the user changed: a field sent
unchanged can overwrite an edit from another device that has arrived meanwhile.
`due: ""` removes the date. `tz` alone keeps the clock time in the new zone.

Errors: `not_found`, `empty_title`, `invalid_date`, `unknown_time_zone`,
`date_required` (a repeating task).

#### `update_event({ id, title, start, end, tz, color?, description?, preset? }) → void`

As above. Moving `start` keeps the length unless `end` is given; `end: ""`
removes the end. Changing between all day and timed drops the end unless one is
given.

For a series, both commands change **every** date. Changes to single dates stay
attached to their date: after moving a series to another weekday they no longer
show, and they come back if it is moved back. A moved occurrence keeps its own
time when the series' time changes. The rule is changed with `set_repeat`.

#### Concurrent edits

Devices that edit while apart merge field by field:

| Both changed | Result |
|---|---|
| different fields (title and time; move and rename of one date) | both kept |
| the same field | one of the two, the same on every device |
| cancel a date / edit it | cancelled; restoring shows the edit |
| delete / edit a record | deleted |

Start and end are one field, so they always come from the same device.

#### `delete_task({ id }) → void`, `delete_event({ id }) → void`

Deletes the record, or the whole series with its exceptions and ticks. Deletion
wins over a concurrent edit on another device. Error: `not_found`.

### Pairing and devices

#### `start_pairing() → PairingOffer`

All platforms. Opens a 5-minute window for one device. Calling again replaces the
code. `qr_svg` is an SVG document on desktop and `""` on Android.

Errors: `network_unavailable`.

The window closes when a device pairs, after 5 wrong attempts, after 5 minutes,
or on `cancel_pairing`. Each sends `pairing_ended`.

#### `cancel_pairing() → void`

Errors: `storage`.

#### `pair({ code: string }) → string`

Join using another device's code; returns that device's name. Case, spaces and
dashes in the code are ignored. Takes seconds, up to about 20 when nothing
answers; `cancel_pair` gives up.

Errors:

| Code | Cause |
|---|---|
| `invalid_pairing_code` | wrong or truncated text |
| `own_pairing_code` | this device's own code |
| `peer_revoked` | |
| `peer_unreachable` | not on the same network, firewall, app closed |
| `pairing_timeout` | |
| `pairing_rejected` | code used or expired, or the other side does not know the secret |
| `pairing_cancelled` | `cancel_pair` was called |
| `network_unavailable` | networking is off |

#### `cancel_pair() → void`

Give up on a `pair` still under way, which then rejects with `pairing_cancelled`.
This is for the joining side; `cancel_pairing` withdraws a code being shown.
In the last instant, after this device has proven itself to the other, it is too
late and `pair` succeeds. Without an attempt it does nothing. Errors:
`network_unavailable`.

#### `add_address({ peerId, address }) → void`

`address`: `ip`, `host`, with optional `:port`, IPv6 as `[..]:port`. Retries
unreachable peers at once. Errors: `invalid_address`, `unknown_peer`.

#### `remove_address({ peerId, address }) → void`

Removes a typed-in address. An unknown address succeeds silently. Errors:
`unknown_peer`.

#### `remove_peer({ peerId }) → void`

"Unpair": this device only forgets the peer. Errors: `unknown_peer`.

#### `revoke_peer({ peerId }) → void`

All platforms. Shuts the peer out of **every** paired device, permanently; it can
only come back with a new identity. Ask the user twice. Errors: `unknown_peer`, `newer_data`.

The peer stays in `peers` with `revoked` set, offline and without addresses.
Don't offer unpair, revoke or addresses for it.

#### `revoked_devices() → RevokedDevice[]`

Every revoked device, oldest revocation first, including this one if it was
revoked. Also devices this one never paired with: their names come with the
revocation. Revocations made before schema version 5 may have no name. No errors.

### Settings

#### `set_discovery({ mode: DiscoveryMode }) → void`

`lan`: only what LAN discovery finds. `auto`: known addresses after a few seconds
without a connection. `known`: both at once. All platforms. Sends
`discovery_changed`.

#### `set_name({ name: string }) → void`

Error: `empty_name` (after trimming). Sends `name_changed`. Peers
learn the new name within about 5 seconds.

#### `refresh() → void`

Retry unreachable peers now. Call when the app returns to the foreground. Never
fails; does nothing if networking is off.

### WebUntis

Optional. Nothing happens until `connect_untis` has succeeded. The login is the
student's own; the plan and the research are in
[plans/webuntis.md](plans/webuntis.md). Settings (`server`, `school`, `user`)
are a per-device plain setting, never synced; the **password is only in the OS
keystore** (and not at all if the keystore is turned off), never in a file and
never returned. Fetched weeks are cached in an encrypted file next to the data.

The commands that talk to the network (`connect_untis`, `disconnect_untis`,
`untis_week`) can take several seconds; show that something is happening.

#### `get_untis() → UntisConfig | null`

`{ server, school, user }`, or `null` if WebUntis is not set up. No errors.

#### `connect_untis({ server, school, user, password }) → Identity`

Logs in to check the settings. Only if that works they are kept (and the password
goes into the keystore, replacing earlier ones, and the saved weeks of any earlier
account are deleted). `server` may be a host (`my-school.webuntis.com`) or the
address copied from the browser; `school` is the school name in WebUntis (the
`?school=` of its links). Returns `{ person_type, person_id, class_id }` (5 is a student; class 0 if there is none).

Errors: `invalid_input` (no password, no school or user, the server does not look
like a host), `untis_login_failed`, `untis_unavailable`,
`keystore_unavailable` (no keystore to keep the password in; nothing is kept).

#### `disconnect_untis() → void`

Logs out and forgets the settings, the password and the saved weeks. Fine to call
when nothing is set up.

#### `untis_cached_week({ day, wholeClass }) → WeekTable | null`

The week that has `day` (`YYYY-MM-DD`, any day of it) as it was fetched last, with
no network: for showing something at once. `null` if it never was. Error:
`invalid_date`.

#### `untis_week({ day, wholeClass }) → { table: WeekTable, stale: boolean }`

The week from WebUntis (one's own lessons, or with `wholeClass` every lesson of
one's class), and saved for offline. If WebUntis cannot be reached and
the week was fetched before, that one with `stale: true`.

Errors: `untis_not_set_up` (including a password that is gone from the keystore:
set up again), `untis_login_failed` (for example the password was changed at
school; the saved weeks can still be read with `untis_cached_week`),
`untis_unavailable` (no network, or WebUntis answered something unexpected, and
nothing saved), `untis_not_allowed` (a date the school does not allow, for example
before its school years), `invalid_date`.

`WeekTable` is `{ week_start, days, grid, status_colors, fetched_at, class_name }`: always
five `days` (Monday to Friday, empty ones included), each `{ date, lessons }`;
lessons are sorted by start time, and a double period is one lesson. A lesson has
`start` and `end` (`HH:MM`), `subjects`, `teachers`, `rooms`, `classes` (each
`{ id, name, long_name, instead_of }`; `instead_of` is the short name of the
teacher or room this one replaces, else empty, and a dropped teacher is named
`---`), `text`, `substitution`, `activity`, `status`
(`regular`, `cancelled`, `irregular`) and `colors` (`{ back, fore }`, `RRGGBB`
without `#`, `null` if the subject has none). `grid` is the school's periods
(`{ name, start, end }`); `status_colors` has the colors WebUntis uses for
cancelled and irregular lessons. Nothing from WebUntis is HTML: show it as text.

#### `send_untis({ peerId }) → void`

Offers this device's WebUntis login to a paired device that is connected. Returns
once it was accepted there and that device logged in with it, which can take a
couple of minutes. Errors: `untis_not_set_up`, `unknown_peer`, `peer_unreachable`
(not connected), `untis_peer_outdated` (its app is too old), `untis_declined`,
`untis_no_answer` (nobody answered within two minutes, or it is busy with another
offer), `untis_peer_failed` (accepted, but it could not log in or has no keystore).

#### `untis_offer() → UntisOffer | null`

The login another device offers: `{ id, from, server, user, replaces }`, never the
password. Ask the user when the event `untis_offered` arrives, and close the
question on `untis_offer_ended`.

#### `answer_untis_offer({ id, accept }) → void`

Declines, or logs in with the offered login and keeps it. Errors as for
`connect_untis`, and `not_found` if the offer was withdrawn meanwhile.

#### `add_untis_presets() → number`

Adds a color preset for each subject of one's own timetable that has none by that
name (full name, the school's color), and returns how many. Looks at the weeks
from last week to three ahead and every saved one. Errors as for `untis_week`.

## Error codes

Codes are stable: new ones may appear, existing ones keep their meaning. Treat an
unknown code like `internal`.

| Code | Meaning |
|---|---|
| `untis_declined`, `untis_no_answer`, `untis_peer_outdated`, `untis_peer_failed` | sending the WebUntis login to another device did not work, see `send_untis` |
| `empty_title`, `empty_name` | required text is blank |
| `invalid_date`, `unknown_time_zone` | |
| `invalid_rrule` | recurrence rule not understood or not allowed |
| `date_required` | this needs a date |
| `end_before_start` | |
| `invalid_input` | a combination that makes no sense, such as an end for a task |
| `invalid_address` | a typed peer address |
| `invalid_range` | a list query's dates or page size |
| `invalid_color` | a color not written `#rrggbb` |
| `not_found` | no task or event with that ID |
| `not_repeating`, `not_an_occurrence` | no such series, or no such date in it |
| `repeating_task` | ticked as a whole instead of by date |
| `newer_data` | the data is from a newer version: update |
| `unknown_peer`, `peer_revoked` | |
| `network_unavailable` | networking is off, e.g. the port is taken |
| `peer_unreachable` | could not connect to the other device |
| `connection_rejected` | refused an incoming connection (event only) |
| `invalid_pairing_code`, `own_pairing_code` | |
| `pairing_timeout`, `pairing_rejected`, `pairing_cancelled` | |
| `untis_not_set_up` | WebUntis has no settings or password yet |
| `untis_login_failed` | WebUntis refused the user name or password |
| `untis_unavailable` | cannot reach WebUntis, or its answer is unexpected |
| `untis_not_allowed` | the school does not allow that (for example a date outside its school years) |
| `keystore_unavailable` | locked or not running: unlock and retry |
| `key_missing` | the key that reads this data is gone |
| `data_damaged` | a file cannot be read |
| `storage` | reading or writing files failed |
| `internal` | unexpected |

## Events

Listen with `listen(name, handler)`. There are two channels.

### `core-event`

Payload: an object tagged by `type`.

| `type` | Other fields | When |
|---|---|---|
| `listening` | `port` | Networking started. Sent during startup, usually before the UI listens. |
| `peer_found` | `peer_id`, `name`, `addr`, `via` | A paired peer appeared in LAN discovery, or its addresses changed. `addr` may be several, joined by `", "` (**⚠ 11**). `via` is `"mDNS"`. |
| `paired` | `peer_id`, `name` | Pairing succeeded, on both sides. |
| `connected` | `peer_id`, `name`, `path`, `addr` | |
| `disconnected` | `peer_id`, `name`, `reason` | Followed by `peers_changed`. |
| `sync_started` | `peer_id`, `name` | Exchange began, or the two fell out of step again. |
| `sync_finished` | `peer_id`, `name` | Both have the same data. |
| `revoked` | `peer_id`, `name`, `this_device` | A device was revoked, here or elsewhere. `this_device`: it is this one. Followed by `peers_changed`. |
| `pairing_ended` | `reason` | The code this device showed stopped working: `used`, `expired`, `cancelled` or `too_many_attempts`. Not sent when a new code replaces it. |
| `peer_renamed` | `peer_id`, `name`, `old_name` | A paired device reports a new name. |
| `name_changed` | `name` | This device's name changed, here or by the CLI. |
| `discovery_changed` | `mode` | The discovery mode changed, here or by the CLI. |
| `tasks_changed` | | The data changed: tasks **or events**, locally, by sync, or by the CLI (**⚠ 13**). |
| `peers_changed` | | Peers or their addresses changed. |
| `info` | `message` | Declared but never sent (**⚠ 14**). |
| `error` | `code`, `message` | Something failed in the background. |

### `log`

Payload: `LogLine`. Sent for every core event **except** `tasks_changed` and
`peers_changed`; `message` is its readable form. A revoked device that keeps
trying is reported once per ten minutes, not on every attempt.

## Startup

1. The shell opens the data directory, reading or creating the identity and data
   key. **If this fails** (locked keystore, lost key, damaged file) the app
   still starts, without data: `startup_status` says why, and every command that
   needs the data rejects with the same error.
2. It starts networking. If that fails (for example the port is taken), the app
   runs anyway; `startup_status` and `snapshot` have `network_error`.
3. The web view loads. Events sent before this are gone.

#### `startup_status() → StartupStatus`

```ts
interface StartupStatus {
  ready: boolean;                  // the data is open
  error: AppError | null;          // why not
  network_error: AppError | null;  // open, but networking is off
}
```

Never fails. Ask first; if not `ready`, show an error screen with `error`. Codes
to expect: `keystore_unavailable` (offer to retry after unlocking),
`key_missing`, `data_damaged`, `storage`, `internal`.

#### `retry_startup() → StartupStatus`

Try again whatever failed, the data or only networking. May take as long as the
user needs to unlock a keystore. Does nothing if all is well. `log_lines`,
`format_locale` and `refresh` work even when startup failed.

The UI should then:

0. `startup_status()`, and stop at an error screen if not `ready`.
1. `listen("log")` and `listen("core-event")`, holding back log lines.
2. `log_lines()`, then add the held lines not already in it, matching on
   `time` and `message` (**⚠ 16**).
3. `format_locale()`.
4. `snapshot()`, and the lists the screen shows.

The snapshot carries settings and peers; `list_tasks` and `list_events` the rest.

## Live updates

Events say **that** something changed; they do not carry the new data. On any
`core-event`, fetch `snapshot` and the visible lists again.

Also fetch one:

- after every command that changes something;
- now and then (the old UI uses 3 seconds) for what has no event: relative
  times, and the change of `today` at midnight;
- when the app returns to the foreground, after calling `refresh()`.

Events can be dropped without notice if they arrive faster than they are
forwarded (**⚠ 17**), so periodic snapshots are the safety net.

## Outside this API

These use web platform features directly.

- **Camera** (`getUserMedia`), Android only. The page must be served from
  `http://tauri.localhost` or `localhost`. Android asks for permission on first
  use; denial rejects with `NotAllowedError`.
- **Clipboard**, to copy the pairing code.
- **Today and the current zone:** `Date` and
  `Intl.DateTimeFormat().resolvedOptions().timeZone`.

## Open points

| ⚠ | Point |
|---|---|
| 2 | `end` for all-day events is inclusive by the old UI's and the expansion's convention; nothing states or enforces it. |
| 11 | `peer_found.addr` is a joined string rather than a list. |
| 13 | `tasks_changed` also covers events and revocations. |
| 14 | The `info` event is never emitted. |
| 16 | Log lines have no ID; two identical lines in one millisecond look the same. |
| 17 | The shell skips events it lags behind on, without telling the UI. |
