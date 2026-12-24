# What to carry over from the old UI

**Historic:** written before the new UI, as the list of behaviour in `legacy-ui/` worth
keeping. Still useful as a list of edge cases; what the app does now is in
[ui-design.md](ui-design.md).
Line numbers are those of the files as first archived (commit f7a335d); since
then the old UI has had small patches to keep up with the API. For what the backend does, see
[ui-api.md](ui-api.md).

## Scanning a QR code

`legacy-ui/src/scan.ts`, `scanner()`; wired up at `src/main.ts:313-317` and
`489-490`; `<video>` and status line at `index.html:86-87`. Needs the `jsqr`
package (`legacy-ui/package.json`), which `ui/` does not have yet.

- Offered on Android only (`main.ts:489`, by user agent). Pasting the code works
  everywhere and is the fallback for every camera problem.
- `getUserMedia` with the back camera preferred and width 1280 (`scan.ts:59`).
  The permission prompt appears on first use; the manifest already declares
  `CAMERA`, and the camera is optional for installing.
- Denied (`NotAllowedError`) and other failures give different messages, both
  ending "Paste the code instead." (`scan.ts:75-82`).
- A `session` counter (`scan.ts:18`, `63`, `75`) closes a camera that opens after
  the user has already cancelled. Keep this; it is easy to lose.
- Frames are scaled to at most 1024 px and decoded every 150 ms
  (`scanFrame`). Only text starting `SS1` is accepted; another QR code gets a
  message and scanning goes on.
- The camera stops when the app goes to the background (`scan.ts:86`), when the
  form is cancelled or submitted, and when this device shows its own code.
- `<video playsinline muted>`; without these the preview may not play in a web
  view.
- A scanned code is submitted straight away (`main.ts:302-311`).

## Dates, times and locale

- **Regional format comes from the backend.** `format_locale` is applied once at
  start (`start()`, `main.ts:536`), checked with
  `Intl.DateTimeFormat.supportedLocalesOf` so that an odd system setting cannot
  break every date. The interface language stays as it is; only date and time
  formats change. Linux web views otherwise ignore `LC_TIME`
  (`app/src-tauri/src/locale.rs`).
- Dates are shown as two-digit day and month, four-digit year (`DATE`,
  `main.ts:109`).
- **Time entry differs by platform** (`main.ts:345-368`). Android uses
  `<input type="time">`. Desktop uses separate HH and MM boxes, because the Linux
  web view's picker is hard to use:
  - digits only, two at most; a keystroke that would exceed 23 or 59 is refused;
  - two digits in the hour box move on to the minute box;
  - backspace in an empty minute box goes back to the hour box;
  - an hour without minutes means `:00`; minutes without an hour is an error
    (`timeValue`, `main.ts:370`).
- An empty start time means an all-day event. An end time without an end date
  means the start date (`dateTime`, `main.ts:407`).
- Date inputs give `YYYY-MM-DD`, which is what the commands take. Build "today"
  from local date parts, not `toISOString()`, which is UTC (`today`,
  `main.ts:337`).
- The new event's start date is prefilled with today and restored after adding
  (`resetEventDates`, `main.ts:414`).

## How tasks and events are presented

- The model: `When` is an instant (`utc_ms`) plus the zone it was entered in. The
  UI sends wall-clock text and `tz` = the device's zone (`localZone`,
  `main.ts:104`).
- Timed values are shown in **this device's** zone; all-day values in **their
  own** zone, so that a date stays the same date (`formatWhen`, `main.ts:112`).
- Each entry is a title with a details line under it: date or range, repeat
  label, and "changed" for an occurrence with an exception (`record`,
  `main.ts:127`). Long titles wrap (`style.css:108-111`).
- The four plain rules are labelled Daily / Weekly / Monthly / Yearly; any other
  RRULE is shown as it is (`REPEATS`, `main.ts:119`). The forms offer only those
  four.
- Only a task with a date can repeat: the repeat choice appears with the date
  (`showTaskDate`, `main.ts:383`). Tasks start without one.
- Ticking off an entry with a `date` calls `set_occurrence_done`, without it
  `set_task_done` (`taskItem`, `main.ts:166`).
- A repeating entry offers "skip" (this date) and a delete that needs a second
  press, "Delete all?" (`removeButtons`, `main.ts:144`).
- Done tasks are struck through and dimmed.

## Pairing

- Showing a code: QR as `data:image/svg+xml` from `qr_svg`, which is empty on
  Android; the text code with a copy button; Cancel calls `cancel_pairing`
  (`main.ts:442-471`). The CSP allows `img-src data:` for this.
- Copy falls back to `document.execCommand("copy")` (`main.ts:458`).
- The offer is closed when `pairing_active` turns false, which has no event, so
  the old UI also refreshes every 3 s (`main.ts:308`, `start`).
- `pair` can take several seconds: the button is disabled and reads "Pairing…"
  (`main.ts:492-512`).
- **Errors stay in the form**, not in the passing banner (`showJoinError`,
  `main.ts:478`), and the code stays filled in. For "could not reach" or "timed
  out" it adds "Check that both devices are on the same network." In the new UI,
  decide by the error code: `peer_unreachable` or `pairing_timeout`.

## Peers

- Status line: online via LAN / Tailnet / Manual with the address, plus
  "syncing…" or "not syncing: update this app"; or offline. Then "last sync 5m
  ago" or "never synced" (`peerItem`, `main.ts:185`; `ago`, `main.ts:95`).
- "ago" labels need a periodic redraw (`main.ts:292`).
- Unpair and Revoke need a second press, with the consequence spelled out:
  "unpair (this device only)" against "permanent, on all devices". No
  `window.confirm`: not every web view has it.
- Manual addresses can be added and removed; reported ones are read-only.

## Errors, warnings and the log

- A failed command shows its message for 8 s (`showError`, `main.ts:75`);
  `network_error` and `key_warning` stay visible while set (`render`).
- **Rate-limited rejected connections** are done in the core, so the UI has
  nothing to do: a repeat of the same rejection from the same IP is logged once
  per 10 minutes (`core/src/repeats.rs`, `accept_loop` in `core/src/node.rs`).
  Do not add an alert per `error` event, though: other errors can repeat.
- Log view (`appendLog`, `main.ts:324`): keeps 300 lines, follows the end only if
  already there, time 0 means no time, errors marked.
- Loading the log without gaps or duplicates: subscribe first, then fetch
  `log_lines`, then add what arrived meanwhile and is not in it (`start`).

## General behaviour

- **Text from other devices is never parsed as HTML** (`el`, `main.ts:65`). In
  Svelte: no `{@html}` for titles, names or messages.
- Call `refresh` when the app becomes visible again, to reconnect promptly
  (`main.ts:532`).
- Refresh on every core event, and redraw a list only if its data changed, so
  that focus and half-typed input survive (`render`, `main.ts:263`; `drafts` and
  `expanded`, `main.ts:182`). Svelte's keyed `{#each}` does most of this; key
  occurrences by `id` **and** `date`.
- After a command, take a new snapshot rather than editing local state. Not every
  change sends an event (`run`, `main.ts:83`).

## Android and web view workarounds

| Topic | Old UI | Notes |
|---|---|---|
| Safe areas | `body` padding with `env(safe-area-inset-top/bottom)` (`style.css:7`), `viewport-fit=cover` (`index.html:5`) | The activity is edge-to-edge (`MainActivity.kt`), so this is required. Left and right insets are not handled: a gap in landscape. |
| Scroll | The page scrolls to the camera preview when it opens (`scan.ts:71`) | Without it the preview can open out of sight. |
| Keyboard | Nothing special; `inputmode="numeric"` on HH/MM | Untested whether the keyboard covers inputs low on the page. |
| Back button | Nothing | Back leaves the app even with a panel open. `ui/` has a hook for this. |
| `[hidden]` | Forced with `!important` (`style.css`) | Class rules with `display` would otherwise beat the attribute. |
| `select` | Fixed minimum width (`style.css:78`) | Some web views squeeze it into a column. |
| Colour scheme | `color-scheme: light dark` | Makes native controls follow the system. |

Outside the UI and staying as they are: the multicast lock and the Android 17
local network permission (`MainActivity.kt`).
