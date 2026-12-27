# Roadmap

What we want to do and add. Only points for now; details come when one is started.

Related: [ui-design.md](ui-design.md) (how the UI should look and behave),
[ui-api.md](ui-api.md) (what the backend offers the UI),
[ui-port-notes.md](ui-port-notes.md) (what to keep from the old UI),
[../untis-lab/RESULTS.md](../untis-lab/RESULTS.md) (WebUntis research),
[testing-homeroom.md](testing-homeroom.md) (testing on real devices),
[plans/](plans/) (research and steps for single items).

## Feature complete (2026-12-27)

The owner uses it daily now. Left: repository, builds and first release
([plans/release.md](plans/release.md)).

## Where it stood (2026-12-24)

**Built:** tasks, events, notes, sync and pairing, WebUntis, reminders (also with the app
closed), the PC tray and start at login, Android background sync, calendar import with
groups, "Delete all" in Recently deleted, "Erase all data". Data format 14: all devices
need the same build.

**Also built (2026-12-24):** the signed release APK, the single-day timetable, arranging
the tabs (WebUntis has one only with a login), refreshing a calendar from its link.

**Confirmed by the owner (2026-12-24):** what was added on 2026-12-22 and before, the
release APK with QR scanning, the single-day view on PC and phone, the tab arranging,
and a backup of the signing key.

### Not confirmed

- Refreshing an imported calendar.
- The fixes of 2026-12-24 and 25, in the running app. `scripts/ui-test.sh` passed its 15
  one-copy steps on the real PC app, the note switch (41) among them.
- No line on today's timetable column without lessons.
- Reminders, background sync, restarts and overnight, and Windows: in the walkthrough,
  [testing-homeroom.md](testing-homeroom.md).

### Known issues

- Android: a native crash (`pthread_mutex_lock called on a destroyed mutex`) seen right
  after a dev install and in logs since 2026-12-15; no data loss seen. Left alone by the
  owner. Look into it if it happens in normal use.
- Erasing all data: what a device made but had not synced yet survives and comes back.

### Next

In this order:
1. From the automatic testing session of 2026-12-24
   ([testing/findings.md](testing/findings.md)): fixed are the notes, double adds, doubled
   imports, the WebUntis password retry, the crashing calendar file and rules ending before
   2027, and series edited on two devices (A7–A9). Also the reminders at
   clock changes and when travelling (D13–D15). The rest of the findings is open.
2. Go through [testing-homeroom.md](testing-homeroom.md); what is left is in
   [plans/remaining-tests.md](plans/remaining-tests.md).
3. Decide how friends get the app.

Later: cloud sync, mainly for friends (researched and prototyped, [plans/cloud-sync.md](plans/cloud-sync.md)). Undecided: macOS and iOS; a build without any WebUntis code, if the
app is published.

Optional, after those: resizable panes on PC, keeping only one of the two time
selectors, free-form layouts beyond arranging the tabs.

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

## Need to look at

Research is in `plans/`; nothing is decided.

- Cloud integration: a folder, one cloud's API, WebDAV or an own relay →
  [plans/cloud-sync.md](plans/cloud-sync.md)
- macOS and iOS (not researched yet; the background-service notes in
  [plans/background-and-notifications.md](plans/background-and-notifications.md)
  say iOS background work differs)

## Optional

After the above.

- Left and right pane resizable on the PC →
  [plans/resizable-panes.md](plans/resizable-panes.md)
- Keep only one of the two time selectors (clock or columns).
- Free-form layouts (tab position, docking), beyond arranging the tabs →
  [plans/custom-layout.md](plans/custom-layout.md)
