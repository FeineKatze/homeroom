# Testing Homeroom

A walkthrough for a build on real devices. Fill in **Result**; note what went wrong and
on which device.

## Before

1. `scripts/build-all.sh test linux windows android` (runs the tests first).
2. The phone: `out/android/homeroom.apk`, signed with our key
   ([android-release.md](android-release.md)). `adb install -r` keeps its data.
3. All devices need a build from the same day: an older one cannot edit newer data.

Parts marked **(erases)** delete data for good: do them last, or on spare data.

## Start and pairing

| # | Do | Expect | Result |
|---|---|---|---|
| 1 | Install on all three and open | Named Homeroom, its icon, no errors | |
| 2 | Settings, Advanced, debug log | Both keys `OS keystore`, no red warning | |
| 3 | Pair all three, the phone once by QR code | All listed under Devices and online | |
| 4 | Restart each device | Data still there, peers reconnect | |
| 5 | Linux only: lock the keyring, start the app | It refuses to start; unlocked, it opens with all data | |

## Tasks, events, notes

| # | Do | Expect | Result |
|---|---|---|---|
| 6 | Add a task repeating *Daily*, tick today's | Tomorrow's appears; same on the others | |
| 7 | Add a weekly event, **skip** one date | That date is gone everywhere | |
| 8 | Two devices offline: tick different dates of a task, reconnect | Both ticks on both | |
| 9 | Trash a task, open "Recently deleted", restore it | It is back | |
| 10 | Trash two, **Delete all**, then **Sure?** | Gone for good on all devices | |
| 11 | Write a note with a checklist, edit it on two devices | Both changes are there | |
| 12 | Calendar: months, a tap on a day, add from it | Right day filled in; back to the calendar | |

## Calendar import

| # | Do | Expect | Result |
|---|---|---|---|
| 13 | Import a link | Preview with counts, then the entries, one color | |
| 14 | Change the color preset of that calendar | All its entries follow | |
| 15 | Import, **Refresh** the calendar | "Nothing new.", nothing doubled | |
| 16 | Paste a file's text and import | Works; no **Refresh** for it | |
| 17 | **Undo** after an import; **Delete** a calendar | The entries are gone | |

## WebUntis

| # | Do | Expect | Result |
|---|---|---|---|
| 18 | Without a login | No WebUntis tab | |
| 19 | Log in (Settings) | The tab appears; own week with names and rooms | |
| 20 | The class button, week arrows, swiping on the phone | The class's week, other weeks | |
| 21 | Tap a day's head, arrows, tap it again | That day alone, more side by side; the week | |
| 22 | On a school day | A line at the current time, none on a free day | |
| 23 | Send the login to another device, accept there | That device has the tab too | |
| 24 | No network | The saved week, with when it was fetched | |

## Reminders and background

| # | Do | Expect | Result |
|---|---|---|---|
| 25 | Settings: reminders on, send a test | It arrives | |
| 26 | A task due in a few minutes, app closed | It rings on time | |
| 27 | The same after restarting the phone, app not opened | It rings | |
| 28 | Phone: "Sync in the background", end the app, change something on the PC | The phone gets it and rings for it | |
| 29 | Restart the phone with that on | The sync notification comes back by itself | |
| 30 | Leave it overnight | Still there; note the battery use | |
| 31 | Swipe the sync notification away | It stays away | |
| 32 | PC: "Keep running", close the window | Stays in the tray, still rings and syncs | |
| 33 | PC: "Start at login", log out and in | It is running | |

## Settings and layout

| # | Do | Expect | Result |
|---|---|---|---|
| 34 | Language, date format, theme, start tab | Applied, and kept after a restart | |
| 35 | Tabs: drag one to each list, then **Reset tabs** | Tabs move; nothing gets lost | |
| 36 | Narrow and short windows; the phone's keyboard open | Nothing cut off or covered | |
| 37 | Phone: camera permission, menus, back button | Asked once; menus open; back closes what is open | |

## Devices (erases)

| # | Do | Expect | Result |
|---|---|---|---|
| 38 | Revoke a device | It no longer syncs, everywhere, and says it was revoked | |
| 39 | Settings, **Erase all data** | Tasks, events, notes and colors gone on all; devices stay | |

## From the automatic tests

What those could not try ([testing/findings.md](testing/findings.md)). 40 and 41 were
failures that are fixed now; they are not yet confirmed in the running app.

| # | Do | Expect | Result |
|---|---|---|---|
| 40 | Phone: type into a note, go back **at once** with the gesture, open another one | Both notes have their own text, the last words too | |
| 41 | PC: type into a long note, click another one while still typing | The same | |
| 42 | Phone: a reminder for later today, then change the time zone, app closed | A timed one rings at the same moment; a whole-day one at the new local time | |
| 43 | Phone: set the clock an hour ahead and back, app closed | Reminders still ring once, on time | |
| 44 | Phone: a reminder in 2 hours, screen off, phone lying still | Rings within a minute or so | |
| 45 | Phone: battery saver on, then the same | Rings | |
| 46 | Phone: "Force stop" the app, then open it | Later reminders ring again | |
| 47 | Import a real calendar from Outlook, Google and Apple each | Times, whole days and left-out dates match the original | |
| 48 | A week with a holiday in WebUntis | The days are empty; is it clear why? | |
| 49 | Windows: fill in 1 to 12, restart Windows in between | Nothing lost | |
| 50 | Both devices apart: on one change a weekly series from a date on, on the other tick or delete a later date; then sync | No date twice, and the tick or deletion is there | |

## Over USB

`scripts/phone-test.sh` builds the debug app, installs it over the installed one and runs
steps 25–29, 40 and 44–46 by itself (`scripts/phone-test/`). Results in `out/phone-test/`.
All passed on the owner's phone on 2026-12-26. 44 and 45 are to be run again: background sync
was left on, so they did not show that the alarm alone is enough.

## Live development on a phone

Phone on USB with USB debugging on, on the same Wi-Fi as the computer, then:

```
scripts/android-dev.sh
```

It checks the Android setup first and says what is missing. `check` as an
argument only checks. UI changes appear within seconds. If the app stays blank,
the firewall may block ports 1420 and 1421. `scripts/pc-dev.sh` runs the PC app
beside it.
