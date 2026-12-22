# Roadmap

What we want to do and add. Only points for now; details come when one is started.

Related: [ui-design.md](ui-design.md) (how the UI should look and behave),
[ui-api.md](ui-api.md) (what the backend offers the UI),
[ui-port-notes.md](ui-port-notes.md) (what to keep from the old UI),
[../untis-lab/RESULTS.md](../untis-lab/RESULTS.md) (WebUntis research),
[testing-homeroom.md](testing-homeroom.md) (testing on real devices),
[plans/](plans/) (research and steps for single items).

## Where it stands (2026-12-22)

**Built:** tasks, events, notes, sync and pairing, WebUntis, reminders (also with the app
closed), the PC tray and start at login, Android background sync, calendar import with
groups, "Delete all" in Recently deleted, "Erase all data". Data format 13: all devices
need a build from today.

### Built, not yet confirmed by the owner

Added 2026-12-22:
- "Erase all data" (Settings, Danger zone): for good and on all paired devices, so try
  only the first press unless the data may go.
- "Delete all" in both Recently deleted lists.
- "Notify when new items start" (Settings, Reminders), shared by all devices.
- Timetable: line at the current time with the past faded; hover on changed and cancelled
  lessons.

Older:
- The restart session and overnight/battery: list in
  [plans/background-and-notifications.md](plans/background-and-notifications.md).
- The exact-time reminder fix on PC, the newer Settings looks, QR scanning, phone polish.

### Known issues

- Android: a native crash (`pthread_mutex_lock called on a destroyed mutex`) seen right
  after a dev install and in logs since 2026-12-15; no data loss seen. Left alone by the
  owner. Look into it if it happens in normal use.
- schulferienplaner.de writes the download time into each entry's `UID`, so a fresh
  download imports as duplicates. Delete the old import first. Matching on title and date
  was offered, not decided.
- Erasing all data: what a device made but had not synced yet survives and comes back.

### Next

Suggested order (the owner has not chosen yet):
1. Release builds for Linux, Windows and Android (`scripts/build-all.sh`); Windows and
   Android release builds are far behind.
2. Check a release build on the phone (permissions, icon, menus).
3. WebUntis fully optional: hide its tab when unused (a publish was mentioned as "maybe").
4. Update [testing-homeroom.md](testing-homeroom.md) for what is new; decide how friends
   get the app.

Smaller: resizable panes on PC, keep one of the two time selectors, refresh an imported
calendar from its link. Bigger, undecided: cloud sync, custom layout, macOS and iOS.

## Accepted / Planned

The questions in the plan files were answered on 2026-12-16; each plan file has a
"Decided" section.

### WebUntis

**Built (2026-12-20):** all of the plan below, plus the class timetable, replaced
and dropped teachers, sending the login to another device. Refused logins and ended
sessions answer as expected (`node probe.mjs errors`). Untested: account
lockout, how long a session lasts when idle, rate limits, other schools.

Detailed plan, HTTP client check and decisions: [plans/webuntis.md](plans/webuntis.md).
Decided from [../untis-lab/RESULTS.md](../untis-lab/RESULTS.md): use the JSON-RPC
API alone. WebUntis stays optional: off by default, every user logs in with their
own account.

1. Backend (Rust): login, timetable, subjects and colors, status colors, school
   years; the password in the system keystore, not in the synced data.
   → commands go into [ui-api.md](ui-api.md).
2. Settings: a WebUntis section (school, username, password, test connection),
   the same on phone and PC. → [ui-design.md](ui-design.md), "Settings".
3. The WebUntis pane: week Mon–Fri, `<` `>`, lesson periods down the side, the
   school's colors, cancelled and irregular lessons marked. Replaces the
   placeholder (`ui/src/panes/WebUntis.svelte`). → "WebUntis" in
   [ui-design.md](ui-design.md), sketch in `Layout.png`.
4. The student's own subjects as color presets (the ids found in their timetable).
   → "Color presets" in [ui-design.md](ui-design.md).
5. Still unknown, to test in [untis-lab](../untis-lab/): wrong password, locked
   account, session lifetime, rate limits; other schools (JSON-RPC off, single
   sign-on).

### ICS imports for the calendar

**Built (2026-12-22):** import from a link or pasted text, groups, delete and undo.
Details and what is open: [plans/ics-import.md](plans/ics-import.md).

### Background runners + notifications

**Built (2026-12-21):** reminders with the app closed, the Android sync service (also
after the process is killed), the PC tray and start at login. Open: the tests above.

Research, decisions and steps: [plans/background-and-notifications.md](plans/background-and-notifications.md).
Reminders ringing with the app closed comes first; background sync (an Android
foreground service, the desktop tray) after. Adding a plugin needs asking first.

### Open from before

- A manual testing walkthrough in `docs/` (pairing, sync, trash, reminders,
  calendar, scanning) for testing a build on all three platforms.
- The full automated run (`scripts/build-all.sh test`).
- Builds for Linux, Windows and Android (`scripts/build-all.sh`); Windows and
  Android are older than the colors and presets work.
- A release check on the phone: camera permission prompt, app icon and name, the
  `base-select` menus. A release build behaves differently from the live dev
  build ([testing-homeroom.md](testing-homeroom.md)).
- Phone polish, checked by the owner on the phone (44px controls, keyboard room,
  back button) and the scanner, debug log and Settings layout, which are built
  but not yet confirmed.
- Maybe later: keep only one of the two time selectors (clock or columns).

## Need to look at

Research is in `plans/`; nothing is decided.

- Cloud integration: a folder, one cloud's API, WebDAV or an own relay →
  [plans/cloud-sync.md](plans/cloud-sync.md)
- Left and right pane resizable on the PC →
  [plans/resizable-panes.md](plans/resizable-panes.md)

## Uncertain

- Completely customizable tabs and layouts (tab position and so on, from a simple
  setting up to free docking) → [plans/custom-layout.md](plans/custom-layout.md)
- macOS and iOS (not researched yet; the background-service notes in
  [plans/background-and-notifications.md](plans/background-and-notifications.md)
  say iOS background work differs)
