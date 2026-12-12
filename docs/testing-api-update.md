# Testing the API update

Do the parts in order. Every command is run on the Linux PC, in the project
folder `~/Projects/apps/multi-school-app`, unless it says Windows. Write `ok` or
what you saw in **Result**.

| Part | Tests | Where | What runs |
|---|---|---|---|
| A | The app with buttons | Linux, Windows, Android | The built apps (old UI) |
| B | Editing and other things with no button yet | Linux, checked on the phone | Development app, console |
| C | Startup errors | Linux | The built app |
| D | Command line | Linux, Windows | The built command-line tool |
| E | Fake backend | Linux browser | No app |

## Part A: the apps

### A0. Build (once)

Stop `tauri dev` and `tauri android dev` if running, then:

```sh
UI=legacy scripts/build-all.sh test linux windows android
```

It must end with `ok` for `test`, `linux`, `windows` and `android`. `UI=legacy`
puts the old UI, which has buttons, into the apps.

### A1. Install

Update all three: the data format changed, and an older build will not sync.

**Linux**

```sh
out/linux/homeroom
```

**Android** (phone plugged in, USB debugging on)

```sh
adb install -r out/android/homeroom-debug.apk
```

Then open Homeroom on the phone.

**Windows**

1. Quit Homeroom on the laptop.
2. Copy the whole `out/windows` folder to the laptop.
3. Double-click `homeroom.exe`. If the firewall asks, allow it.

### A2. Test

| # | On | Do | Expect | Result |
|---|---|---|---|---|
| A1 | all | Open the app | Starts without errors; old data is there | |
| A2 | all | Read the first lines of **Debug log** | Both keys in the OS keystore; no red warning | |
| A3 | PC, phone | If not yet paired: **Pair: show code** on PC, **Pair: enter code** → **Scan QR code** on phone | Paired | |
| A4 | PC, laptop | Same, pasting the code and pressing **Pair** | Paired | |
| A5 | all | Add a task, tick it, delete it (✕ twice) | Same on all | |
| A6 | all | Add a weekly event, press **skip** on one date, then delete the series | Same on all | |
| A7 | all | Close and reopen each | Data kept; devices reconnect | |
| A8 | phone | Leave the app for a minute, return | Catches up | |
| A9 | PC | **Pair: show code**, wait 5 minutes | The panel closes or the code stops working | |
| A10 | PC, phone | Show a code on PC, then quit the PC app. Enter the code on the phone, press **Pair**, then **Cancel** | Stops at once; nothing new paired | |
| A11 | PC, phone | Click **rename** on the PC | Phone shows the new name | |

Leave revoking until Part D, so your real devices stay paired.

## Part B: console (Linux)

The new UI has no buttons yet, so you type commands. This uses the same data as
the app from Part A.

1. **Quit the Linux app** from Part A. Keep the phone app open.
2. Run:

```sh
npm --prefix ui install
cd app && npm run tauri dev
```

3. In the window that opens: right-click → **Inspect Element** → **Console**.
4. Paste this once:

```js
const c = api.commands, tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
const day = (n) => new Date(Date.now() + n * 864e5).toLocaleDateString("sv");
const today = day(0), next = day(7);
await api.events.onCoreEvent((e) => console.log("EVENT", e.type, e));
await c.addTask("Essay", today + "T18:00", null, tz);
await c.addEvent("Lecture", today + "T09:00", today + "T10:30", "FREQ=WEEKLY", tz);
const essay = (await c.listTasks(today, null, null, "all", 0, 100)).items.find((t) => t.title === "Essay").id;
const events = async () => (await c.listEvents(today, next, 0, 50)).items;
const lecture = (await events()).find((e) => e.title === "Lecture").id;
```

5. Paste the lines below one at a time. "Phone" means: look at the phone.

| # | Paste | Expect | Result |
|---|---|---|---|
| B1 | `await c.updateTask(essay, "Essay draft", today + "T20:00", tz)` | Phone: new title and time | |
| B2 | `await c.updateTask(essay, null, "", null)` | Phone: no due date, title kept | |
| B3 | `await c.updateEvent(lecture, null, today + "T11:00", null, null)` | Phone: every date at 11:00, 90 minutes long | |
| B4 | `await c.editOccurrence(lecture, today, "Guest", today + "T14:00", null, null)` | Phone: only today changes | |
| B5 | `await c.resetOccurrence(lecture, today)` | Phone: today like the others | |
| B6 | `await c.skipOccurrence(lecture, next); await c.cancelledOccurrences(lecture)` | Console lists the date; phone drops it | |
| B7 | `await c.restoreOccurrence(lecture, next)` | Phone: date is back | |
| B8 | `await events()` | A list containing Lecture | |
| B9 | `await c.listEvents(next, today, 0, 10).catch((e) => e)` | `invalid_range` | |
| B10 | `await c.addTask("", null, null, tz).catch((e) => e)` | `empty_title` | |
| B11 | `await c.getItem("nothing").catch((e) => e)` | `not_found` | |
| B12 | `await c.setDiscovery("lan"); await c.setDiscovery("auto")` | Console: `discovery_changed` | |

**B13, edits on both sides.** Turn off the phone's Wi-Fi and mobile data.
On the phone press **skip** on next week's Lecture. In the console:
`await c.editOccurrence(lecture, today, "Room 2", null, null, null)`.
Turn the network on. Expect both changes on both. Result:

**B14, networking off.** Quit the app (Ctrl-C in the terminal). In a second
terminal run `out/linux/homeroom-cli --data-dir /tmp/hr-port run` and leave it.
Run `npm run tauri dev` again (still in `app`), open the console and run
`await api.commands.startupStatus()`: `network_error` is filled in. Stop the
second terminal with Ctrl-C, then run `await api.commands.retryStartup()`:
`network_error` is `null`. Result:

Quit the app and `cd ..` when done.

## Part C: startup errors (Linux)

These use a throwaway folder, `/tmp/hr-test`. Your data is not touched. Quit
every other Homeroom first.

| # | Run | Expect | Result |
|---|---|---|---|
| C1 | `env SCHOOLAPP_DATA_DIR=/tmp/hr-test SCHOOLSYNC_KEYSTORE=file out/linux/homeroom` | Starts empty (with a key warning). Close it | |
| C2 | `rm /tmp/hr-test/data.key`, then the C1 command | Error with **Try again**, saying the data key is missing. Close it | |
| C3 | `rm -r /tmp/hr-test`, the C1 command, close, `echo junk > /tmp/hr-test/tasks.automerge`, the C1 command | Error saying the data is damaged. Close it | |
| C4 | Lock the login keyring (app "Passwords and Keys" → right-click **Login** → Lock), run `out/linux/homeroom`, dismiss the unlock prompt | Error with **Try again** | |
| C5 | Press **Try again** and unlock | Opens with all your data | |

Skip C4 and C5 if you do not have "Passwords and Keys".

## Part D: command line

### Linux

Open three terminals. In **each** of them, first paste:

```sh
bash
cd ~/Projects/apps/multi-school-app
export SCHOOLSYNC_KEYSTORE=file
a() { out/linux/homeroom-cli --data-dir /tmp/hr-a --loopback --port 47611 "$@"; }
b() { out/linux/homeroom-cli --data-dir /tmp/hr-b --loopback --port 47612 "$@"; }
```

A key warning on every command is expected.

Pair:

1. Terminal 1: `a init --name A; b init --name B; a pair-code`
2. Terminal 3: `b pair <the code from terminal 1>`

"Sync" below means: run `a run` in terminal 1 and `b run` in terminal 2, wait
five seconds, press Ctrl-C in both. Type everything else in terminal 3.

| # | Do | Expect | Result |
|---|---|---|---|
| D1 | `a add-event Lecture --start 2027-01-04T09:00 --end 2027-01-04T10:30 --repeat FREQ=WEEKLY`, then `a list` | Weekly dates. Note the ID; use it for `ID` below | |
| D2 | Sync. `a except ID 2027-01-04 --start 2027-01-04T14:00`, `b except ID 2027-01-04 --title Guest`, sync, `a list`, `b list` | Both show `Guest` at 14:00, `(changed)` | |
| D3 | `b except ID 2027-01-11 --cancel`, sync, `a list` | That date is `(cancelled)` | |
| D4 | `a except ID 2027-01-11 --restore`, `a except ID 2027-01-04 --reset`, `a list` | Back to normal | |
| D5 | `a edit ID --title Seminar --start 2027-01-04T11:00`, `a list` | All dates renamed, 11:00 to 12:30 | |
| D6 | `a peers`, `a revoke <ID shown for B>`, `a revoked`, `a peers` | B under revoked, with time; no paired devices | |
| D7 | Sync, then `b list` | B was told it is revoked (see terminal 2) | |

### Windows

Open PowerShell in the copied `windows` folder and run:

```powershell
.\homeroom-cli.exe --data-dir $env:TEMP\hr-cli init --name W
.\homeroom-cli.exe --data-dir $env:TEMP\hr-cli add-task Test
.\homeroom-cli.exe --data-dir $env:TEMP\hr-cli list
```

| # | Expect | Result |
|---|---|---|
| D8 | `list` shows `Test`; no errors | |

## Part E: fake backend (Linux browser)

```sh
npm --prefix ui install
npm --prefix ui run dev
```

Open <http://localhost:1420>, press F12, open **Console**, and paste:

```js
const c = api.commands;
```

| # | Do | Expect | Result |
|---|---|---|---|
| E1 | Look at the page | `mock backend: Study PC`, with counts | |
| E2 | `mock.remoteTask("x")` | Task count goes up | |
| E3 | `await c.pair("SS1OFFLINE").catch((e) => e)` | `peer_unreachable` | |
| E4 | `const p = c.pair("SS1SLOW").catch((e) => e); await c.cancelPair(); await p` | `pairing_cancelled` | |
| E5 | `mock.failNext("addTask", "storage"); await c.addTask("x", null, null, "UTC").catch((e) => e)` | `storage` | |
| E6 | `mock.revoke("tablet"); await c.revokedDevices()` | The tablet is listed | |
| E7 | Open <http://localhost:1420/?fail=keystore_unavailable>, press **Try again** | Error first, then the counts | |
