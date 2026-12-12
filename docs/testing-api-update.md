# Testing the API update

Covers every feature on Linux, Windows and Android, the command line and the
mock backend. Write `ok` or what you saw in **Result**. **L W A** = Linux,
Windows, Android.

## Before you start

- **Update every device.** The data format is now version 5; an older build
  asks to be updated instead of syncing.
- Stop `tauri dev` / `tauri android dev`, then
  `scripts/build-all.sh test linux windows android` and install. The new files in
  `out/` are called `homeroom*`; `schoolsync*` files there are the old prototype.
- Do not run two things on one machine on port 47600 unless a step says so.

The new UI is still a placeholder, so most steps use one of two other ways in:

- **Old UI** (buttons): `UI=legacy scripts/build-all.sh ...`, or while
  developing `cd app && npm run tauri dev -- --config ../legacy-ui/tauri.legacy.conf.json`.
- **Console** (everything): `cd app && npm run tauri dev`, right-click →
  Inspect. On Android `npm run tauri android dev`, then `chrome://inspect` in a
  Chromium browser on the PC. Start with:

```js
const c = api.commands, tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
const today = new Date().toLocaleDateString("sv");
const tasks = async () => (await c.listTasks(today, null, null, "all", 0, 100)).items;
await api.events.onCoreEvent((e) => console.log("EVENT", e.type, e));
```

`api` exists only in development builds.

## 1. Basics (old UI)

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| 1.1 | L W A | Install and open | Starts without errors; data from before is there | |
| 1.2 | L W A | Debug log, first lines | Private key and data key in the OS keystore, no red warning | |
| 1.3 | A | Pair by scanning a QR code | Pairs | |
| 1.4 | L W | Pair by pasting a code | Pairs | |
| 1.5 | L W A | Restart each | Data kept, peers reconnect | |
| 1.6 | L W A | Add, tick, delete a task; add a weekly event, skip a date, delete the series | Same on all devices | |
| 1.7 | A | Put the app in the background for a minute, return | Catches up | |
| 1.8 | L A | Block mDNS or use another network, with Tailscale or a typed address | Still syncs | |

## 2. Editing (console; check the result on another device)

```js
await c.addTask("Essay", today + "T18:00", null, tz);
await c.addEvent("Lecture", today + "T09:00", today + "T10:30", "FREQ=WEEKLY", tz);
const essay = (await tasks()).find((t) => t.title === "Essay").id;
const next = new Date(Date.now() + 7 * 864e5).toLocaleDateString("sv");
const events = async () => (await c.listEvents(today, next, 0, 50)).items;
const lecture = (await events()).find((e) => e.title === "Lecture").id;
```

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| 2.1 | L W A | `await c.updateTask(essay, "Essay draft", today + "T20:00", tz)` | New title and time everywhere | |
| 2.2 | L | `await c.updateTask(essay, null, "", null)` | Due date gone, title kept | |
| 2.3 | L | `await c.updateEvent(lecture, null, today + "T11:00", null, null)` | Every date moves to 11:00, still 90 minutes long | |
| 2.4 | L | `await c.updateEvent(lecture, null, null, null, "Asia/Tokyo")` | 11:00 Tokyo time. Put it back with your `tz` | |
| 2.5 | L W A | `await c.editOccurrence(lecture, today, "Guest", today + "T14:00", null, null)` | Only today changes | |
| 2.6 | L | `await c.resetOccurrence(lecture, today)` | Today is like the series again | |
| 2.7 | L W A | `await c.skipOccurrence(lecture, next)`, then `await c.cancelledOccurrences(lecture)` | Date gone everywhere; listed | |
| 2.8 | L | `await c.restoreOccurrence(lecture, next)` | Date back | |
| 2.9 | two | Both offline: one moves today's lecture, the other renames it. Reconnect | Both changes on both | |
| 2.10 | two | Both offline: each moves the same date to a different time. Reconnect | Both show the same one of the two | |

## 3. Lists

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| 3.1 | L A | `await c.listEvents(today, next, 0, 1)` | One item; `total` counts all | |
| 3.2 | L | Add an event from yesterday to tomorrow, then `await c.listEvents(today, today, 0, 50)` | It is included | |
| 3.3 | L | `await c.listTasks(today, today, next, "open", 0, 100)` | Only unfinished tasks due this week | |
| 3.4 | L | `await c.listEvents(next, today, 0, 10)` | Rejects, `invalid_range` | |

## 4. Devices and pairing

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| 4.1 | L W A | Show a code, wait 5 minutes | `pairing_ended`, reason `expired` | |
| 4.2 | L | Show a code, close the dialog | reason `cancelled` | |
| 4.3 | two | Pair successfully | reason `used` on the side showing the code | |
| 4.4 | L A | Show a code on A, then quit A. Join on B and press Cancel (old UI) | Stops at once; nothing paired | |
| 4.5 | L | Same in the console: `const p = c.pair(code).catch((e) => e); await c.cancelPair(); await p` | `pairing_cancelled` | |
| 4.6 | two | `await c.setName("Desk")` on one | The other logs `peer_renamed` | |
| 4.7 | L | `await c.setDiscovery("lan")` | `discovery_changed` | |
| 4.8 | two | Quit one | The other logs `disconnected`, `peers_changed` | |
| 4.9 | three | Revoke C on A | A and B log `revoked`; `await c.revokedDevices()` lists C; C says it was revoked | |
| 4.10 | three | Restart A and B | C still listed as revoked; it cannot sync or pair again | |

## 5. Errors and startup

Use a throwaway folder so that your data is not touched. On Linux:

```sh
export SCHOOLAPP_DATA_DIR=$(mktemp -d) SCHOOLSYNC_KEYSTORE=file
cd app && npm run tauri dev -- --config ../legacy-ui/tauri.legacy.conf.json
```

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| 5.1 | L | Run once and quit. `rm $SCHOOLAPP_DATA_DIR/data.key`, run again | Window opens with an error and **Try again**; code `key_missing` | |
| 5.2 | L | New folder, run once, quit, `echo junk > $SCHOOLAPP_DATA_DIR/tasks.automerge`, run | Same, `data_damaged`; the file is left as it is | |
| 5.3 | L | New shell without the two variables. Lock the login keyring, start the app, refuse the unlock prompt | Error screen, `keystore_unavailable` | |
| 5.4 | L | Unlock, press **Try again** | Opens with all data | |
| 5.5 | L | Run `homeroom-cli --data-dir /tmp/ss-port run` first, then start the app | Tasks work; banner says networking is off | |
| 5.6 | L | Quit the CLI, `await c.retryStartup()` (new UI) | `network_error` is `null`, peers connect | |
| 5.7 | L W A | `await c.addTask("", null, null, tz).catch((e) => e)` | `{code: "empty_title", message: ...}` | |
| 5.8 | L | `await c.getItem("nothing").catch((e) => e)` | `not_found` | |

## 6. Command line

Two devices on one machine, without touching your data:

```sh
export SCHOOLSYNC_KEYSTORE=file      # warns on every command; expected here
a() { homeroom-cli --data-dir /tmp/ss-a --loopback --port 47611 "$@"; }
b() { homeroom-cli --data-dir /tmp/ss-b --loopback --port 47612 "$@"; }
a init --name A; b init --name B
a pair-code                          # leave running; in a second shell:
b pair <code>
```

To sync, run `a run` and `b run` in two shells for a few seconds, then stop them.

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| 6.1 | L W | `a add-event Lecture --start 2027-01-04T09:00 --end 2027-01-04T10:30 --repeat FREQ=WEEKLY`, `a list` | Weekly dates, with the ID | |
| 6.2 | L | `a except <id> 2027-01-04 --start 2027-01-04T14:00`, `b except <id> 2027-01-04 --title Guest`, sync | Both: `Guest` at 14:00, marked `(changed)` | |
| 6.3 | L | `b except <id> 2027-01-11 --cancel`, sync, `a list` | Listed as `(cancelled)` | |
| 6.4 | L | `a except <id> 2027-01-11 --restore`; `a except <id> 2027-01-04 --reset` | Back to normal | |
| 6.5 | L W | `a edit <id> --title Seminar --start 2027-01-04T11:00` | All dates renamed, 11:00 to 12:30 | |
| 6.6 | L | `a peers`, `a revoke <peer>`, `a revoked` | B listed with when and by whom | |

On Windows use `homeroom-cli.exe --data-dir <folder>` in place of `a`.

## 7. Mock backend (browser, any platform)

`cd ui && npm install && npm run dev`, open http://localhost:1420, open the
console, paste the snippet from the top. `mock.help()` lists the controls.

| # | Do | Expect | Result |
|---|---|---|---|
| 7.1 | Open the page | `mock backend: Study PC, ...` with counts | |
| 7.2 | Open with `?fail=keystore_unavailable`, press **Try again** | Error, then the counts | |
| 7.3 | `mock.remoteTask("x")` | Count goes up by itself | |
| 7.4 | Section 2's commands | Same outcomes. The mock knows one time zone and only the `FREQ` of a rule | |
| 7.5 | `await c.pair("SS1OFFLINE")`, then `EXPIRED`, `REVOKED`, `SELF` | Each rejects with its own code | |
| 7.6 | `const p = c.pair("SS1SLOW").catch((e) => e); await c.cancelPair(); await p` | `pairing_cancelled` | |
| 7.7 | `mock.pairingTime(3000)` after `await c.startPairing()` | `pairing_ended`, `expired` | |
| 7.8 | `mock.revoke("tablet")`, `await c.revokedDevices()` | Listed, with `revoked` event | |
| 7.9 | `mock.failNext("addTask", "storage")`, then add a task | Rejects once with `storage` | |
| 7.10 | `mock.peerOffline("pixel")`, `mock.renamePeer("pixel", "New")`, `mock.networkError("x")` | Matching events | |

## 8. Automated

| # | Do | Expect | Result |
|---|---|---|---|
| 8.1 | `scripts/build-all.sh test` | Rust tests, type drift check, UI lint and tests pass | |
