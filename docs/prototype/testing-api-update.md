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
| A1 | all | Open the app | Starts without errors; old data is there | OK |
| A2 | all | Read the first lines of **Debug log** | Both keys in the OS keystore; no red warning | OK |
| A3 | PC, phone | If not yet paired: **Pair: show code** on PC, **Pair: enter code** → **Scan QR code** on phone | Paired | OK |
| A4 | PC, laptop | Same, pasting the code and pressing **Pair** | Paired | OK |
| A5 | all | Add a task, tick it, delete it (✕ twice) | Same on all | OK |
| A6 | all | Add a weekly event, press **skip** on one date, then delete the series | Same on all | OK |
| A7 | all | Close and reopen each | Data kept; devices reconnect | OK, reconnect fast, notice till devices go offline takes longer 7-8s |
| A8 | phone | Leave the app for a minute, return | Catches up | OK |
| A9 | PC | **Pair: show code**, wait 5 minutes | The panel closes or the code stops working | OK |
| A10 | PC, phone | Show a code on PC, then quit the PC app. Enter the code on the phone, press **Pair**, then **Cancel** | Stops at once; nothing new paired | OK |
| A11 | PC, phone | Click **rename** on the PC | Phone shows the new name | OK |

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
4. Paste this block and press Enter:

```js
c = api.commands;
run = (p) => { p.then((v) => console.log("OK", JSON.stringify(v)), (e) => console.log("ERR", JSON.stringify(e))); };
tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
day = (n) => new Date(Date.now() + n * 864e5).toLocaleDateString("sv");
today = day(0); next = day(7);
events = () => c.listEvents(today, next, 0, 50).then((p) => p.items);
(async () => {
  await api.events.onCoreEvent((e) => console.log("EVENT", e.type, JSON.stringify(e)));
  await c.addTask("Essay", today + "T18:00", null, tz);
  await c.addEvent("Lecture", today + "T09:00", today + "T10:30", "FREQ=WEEKLY", tz);
  essay = (await c.listTasks(today, null, null, "all", 0, 100)).items.find((t) => t.title === "Essay").id;
  lecture = (await events()).find((e) => e.title === "Lecture").id;
  console.log("READY");
})().catch((e) => console.log("SETUP FAILED", String(e), JSON.stringify(e)));
```

Wait for `READY`. If you see `SETUP FAILED`, stop and send me that line.

5. Paste the lines below one at a time. Each prints `OK` and the answer, or
   `ERR` and the error. "Phone" means: look at the phone.

| # | Paste | Expect | Result |
|---|---|---|---|
| B1 | `run(c.updateTask(essay, "Essay draft", today + "T20:00", tz))` | Phone: new title and time | OK |
| B2 | `run(c.updateTask(essay, null, "", null))` | Phone: no due date, title kept | OK |
| B3 | `run(c.updateEvent(lecture, null, today + "T11:00", null, null))` | Phone: every date at 11:00, 90 minutes long | OK |
| B4 | `run(c.editOccurrence(lecture, today, "Guest", today + "T14:00", null, null))` | Phone: only today changes | OK |
| B5 | `run(c.resetOccurrence(lecture, today))` | Phone: today like the others | OK |
| B6 | `run(c.skipOccurrence(lecture, next).then(() => c.cancelledOccurrences(lecture)))` | Console lists the date; phone drops it | ?, see Screenshot, phone dropped one weekly occurrence |
| B7 | `run(c.restoreOccurrence(lecture, next))` | Phone: date is back | OK |
| B8 | `run(events())` | A list containing Lecture | IG?, see screenshot 2 |
| B9 | `run(c.listEvents(next, today, 0, 10))` | `ERR` with `invalid_range` | OK |
| B10 | `run(c.addTask("", null, null, tz))` | `ERR` with `empty_title` | OK |
| B11 | `run(c.getItem("nothing"))` | `ERR` with `not_found` | OK |
| B12 | `run(c.setDiscovery("lan").then(() => c.setDiscovery("auto")))` | Console: `discovery_changed` | OK |

**B13, edits on both sides.** Turn off the phone's Wi-Fi and mobile data.
On the phone press **skip** on next week's Lecture. In the console:
`run(c.editOccurrence(lecture, today, "Room 2", null, null, null))`.
Turn the network on. Expect both changes on both. Result:
I skipped the Lecture on 20/12 from the phone. 20/12 still missing on phone and laptop, lecture on 13/12 changed name to room 2, also on the laptop

**B14, networking off.** Quit the app (Ctrl-C in the terminal). In a second
terminal run `out/linux/homeroom-cli --data-dir /tmp/hr-port run` and leave it.
Run `npm run tauri dev` again (still in `app`), open the console and run
`api.commands.startupStatus().then((v) => console.log(JSON.stringify(v)))`:
`network_error` is filled in. Stop the second terminal with Ctrl-C, then run
`api.commands.retryStartup().then((v) => console.log(JSON.stringify(v)))`:
`network_error` is `null`. Result:

1. {"ready":true,"error":null,"network_error":{"code":"network_unavailable","message":"cannot listen on UDP port 47600 (already running?): Address already in use (os error 98)"}}
2. {"ready":true,"error":null,"network_error":null}

Quit the app and `cd ..` when done.

## Part C: startup errors (Linux)

These use a throwaway folder, `/tmp/hr-test`. Your data is not touched. Quit
every other Homeroom first.

| # | Run | Expect | Result |
|---|---|---|---|
| C1 | `env SCHOOLAPP_DATA_DIR=/tmp/hr-test SCHOOLSYNC_KEYSTORE=file out/linux/homeroom` | Starts empty (with a key warning). **Add a task**, then close it | OK |
| C2 | `rm /tmp/hr-test/data.key`, then the C1 command | Error with **Try again**: "the data is encrypted, but its key is ... turned off". Close it | OK |
| C3 | `rm -r /tmp/hr-test`, the C1 command, close, `echo junk > /tmp/hr-test/tasks.automerge`, the C1 command | Error saying the data is damaged. Close it | OK?, Invalid magic bytes |
| C4 | Lock the login keyring (app "Passwords and Keys" → right-click **Login** → Lock), run `out/linux/homeroom`, dismiss the unlock prompt | Error with **Try again** | Skipped |
| C5 | Press **Try again** and unlock | Opens with all your data | Skipped |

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

Nothing:

```bash
user@host ~> bash
[user@host ~]$ cd Projects/apps/multi-school-app/
[user@host multi-school-app]$ export SCHOOLSYNC_KEYSTORE=file
[user@host multi-school-app]$ a() { out/linux/homeroom-cli --data-dir /tmp/hr-a --loopback --port 47611 "$@"; }
[user@host multi-school-app]$ b() { out/linux/homeroom-cli --data-dir /tmp/hr-b --loopback --port 47612 "$@"; }
[user@host multi-school-app]$
```

Pair:

1. Terminal 1: `a init --name A; b init --name B; a pair-code`
2. Terminal 3: `b pair <the code from terminal 1>`

"Sync" below means: run `a run` in terminal 1 and `b run` in terminal 2, wait
five seconds, press Ctrl-C in both. Type everything else in terminal 3.

| # | Do | Expect | Result |
|---|---|---|---|
| D1 | `a add-event Lecture --start 2027-01-04T09:00 --end 2027-01-04T10:30 --repeat FREQ=WEEKLY`, then `a list` | Weekly dates. Note the ID; use it for `ID` below | OK |
| D2 | Sync. `a except ID 2027-01-04 --start 2027-01-04T14:00`, `b except ID 2027-01-04 --title Guest`, sync, `a list`, `b list` | Both show `Guest` at 14:00, `(changed)` | Half, Guest and changed show but no 14:00 |
| D3 | `b except ID 2027-01-11 --cancel`, sync, `a list` | That date is `(cancelled)` | OK |
| D4 | `a except ID 2027-01-11 --restore`, `a except ID 2027-01-04 --reset`, `a list` | Back to normal | Date is back, but still Guest and changed on 2027-01-04 |
| D5 | `a edit ID --title Seminar --start 2027-01-04T11:00`, `a list` | All dates renamed, 11:00 to 12:30 | All except the Guest changed renamed, all times changed |
| D6 | `a peers`, `a revoke <ID shown for B>`, `a revoked`, `a peers` | B under revoked, with time; no paired devices | OK |
| D7 | Sync, then `b list` | B was told it is revoked (see terminal 2) | OK |

### Windows

Open PowerShell in the copied `windows` folder and run:

```powershell
.\homeroom-cli.exe --data-dir $env:TEMP\hr-cli init --name W
.\homeroom-cli.exe --data-dir $env:TEMP\hr-cli add-task Test
.\homeroom-cli.exe --data-dir $env:TEMP\hr-cli list
```

| # | Expect | Result |
|---|---|---|
| D8 | `list` shows `Test`; no errors | OK |

## Part E: fake backend (Linux browser)

```sh
npm --prefix ui install
npm --prefix ui run dev
```

Open <http://localhost:1420>, press F12, open **Console**, and paste:

```js
c = api.commands;
run = (p) => { p.then((v) => console.log("OK", JSON.stringify(v)), (e) => console.log("ERR", JSON.stringify(e))); };
```

| # | Do | Expect | Result |
|---|---|---|---|
| E1 | Look at the page | `mock backend: Study PC`, with counts | OK |
| E2 | `mock.remoteTask("x")` | Task count goes up | OK |
| E3 | `run(c.pair("SS1OFFLINE"))` | `peer_unreachable` | ERR 2 |
| E4 | `run(c.pair("SS1SLOWSLOW")); setTimeout(() => run(c.cancelPair()), 1000)` | `pairing_cancelled` | 46 OK null ERR 2 |
| E5 | `mock.failNext("addTask", "storage"); run(c.addTask("x", null, null, "UTC"))` | `storage` | undefined  ERR 2 |
| E6 | `mock.revoke("tablet"); run(c.revokedDevices())` | The tablet is listed | OK i think |
| E7 | Open <http://localhost:1420/?fail=keystore_unavailable>, press **Try again** | Error first, then the counts | OK |

I cant guarantee the tests were right or not because i typed and not copied so maybe there were some typing errors
