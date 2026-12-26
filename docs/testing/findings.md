# Findings of the testing session

2026-12-24. The ways to break come from [break-list.md](break-list.md); the numbers are
the same. Nothing in the app's behaviour was changed. All of it was tested on Linux: the
core directly, the UI against its stand-in backend.

**Fixed since (2026-12-24):** A26, A19, A25, A24, A1, A2, B8, B5 and D1; their tests now
run as normal ones. Their sections below describe the app as it was. Still open: the rest.

- A1/A2: ids are made from the calendar's name and the entry's kind, title and start, not
  from the `UID` (some sites change it on every download). Copies that are doubled already
  stay. If both devices import before syncing and one edits an entry before the sync,
  that edit can be lost. Two entries of one file with the same title and start still
  double.
- B8: once per start of the app, a refused password can be sent again.

**Fixed too (2026-12-25):** A7, A8 and A9, as in
[../plans/series-two-devices.md](../plans/series-two-devices.md). Still open there: a rename
of the whole series reaches only the earlier part.

**And (2026-12-25):** D13, D14, D15: reminders count days on this device's calendar, and a
whole day ends on this device. Android still recalculates its alarms only when the app runs.

When tested, **42 lines of the list failed**, shown by 61 tests (48 core, 13 UI) that stay in the
suite. 56 more new tests pass.

```sh
cargo test -p schoolsync-core breakage                # what holds
cargo test -p schoolsync-core breakage -- --ignored   # the known failures (3 minutes)
cd ui && npx vitest run src/breakage.test.ts          # both; "expected fail" are the known ones
```

After a fix, take the `#[ignore]` off (core) or turn `test.fails` into `test` (UI).
`helper_reads_a_deeply_nested_file` is no finding, only a part of another test.

## Fix first

### A26 A note is overwritten with the text of another one
- **Do:** type into note A and choose note B before A is saved: without the text field
  losing the focus first, or while an earlier save is still running.
- **Happens:** A's text is saved **into B**. B's own text is gone, on all devices, and the
  last words are missing in A. The usual mouse click with nothing being saved is fine.
- **Why:** `NoteEditor.svelte` reads `id` when it saves, and by then that is the note
  chosen next. The core accepts it, because a note's `version` names a state of all data.
- **Fix:** keep the id the editor was opened with; use only that. Small.
- An existing test hides it: "switching notes keeps what was typed" in `App.test.ts` finds
  the typed text in the *other* note, and later restores "Pack for Friday" in its place.
- **Shown in two halves:** the UI sends the wrong id, and the core takes it. Not seen
  yet in the running app.

### A19 The last words of a note are lost
- Going back on the phone right after typing loses them (same cause as A26).
- A save that failed is not tried again until something is typed or the field is left.
- If it fails while leaving the note, nothing says so.
- **Fix:** as A26; try again after a few seconds; show the error outside the editor.

### A25, A24 A task or event is added twice
- **A25:** press **Add** twice quickly: two tasks. **Fix:** no second submit while one runs.
- **A24:** the task is added but its reminder cannot be saved: the form shows an error, and
  the next try adds the task again. **Fix:** give the reminder along with the new task.

### A1, A2 The same calendar imported or refreshed on two devices is doubled
- **Do:** import one `.ics` on PC and phone before they sync. Or refresh it on both.
- **Happens:** everything twice, two groups, two presets.
- **Fix:** ids made from calendar and `UID` instead of random ones. The two records then
  still compete as whole objects, as in A8, which is mostly harmless as both start out the same.

### A7, A8, A9 Changing a series "from this date on" loses or doubles dates
- **A7:** one device changes the rule from a date on; meanwhile another ticks, cancels,
  moves or renames a later date. After the sync that change is gone.
- **A8:** both change the rule from different dates: later dates are there twice. From the
  same date, with more edits after it: one device's edits are gone.
- **A9:** changing it twice from the same date writes over the part made first.
- **Fix:** look up per-date records under the old id too (A7); end a part where a later
  part of the same series begins (A8); do not reuse an id that exists (A9). Needs a plan first.

### B5 A calendar file can end the app
- **Do:** import a file with very many nested `BEGIN:VEVENT` lines: 1,000 in a debug
  build, 10,000 in a release build (1,000 were fine there).
- **Happens:** the process ends at once (out of stack). Only by a file made for it, also
  through a link. No data is lost.
- **Fix:** count the nesting before parsing and refuse more than, say, 10.

### B8 A wrong WebUntis password is sent again and again
- **Do:** change the password at school, then look through ten weeks: ten failed logins.
- **Harm:** servers often lock accounts after some of these. Whether yours does is unknown.
- **Fix:** after a refused login, do not try again until the login is entered anew.

## Lost or doubled data, less likely

| # | What happens | Suggested fix |
|---|---|---|
| A3 | Two calendars that both number their entries (`UID:1`): the second one's are "known" and not added; the preview does show them as known | Compare `UID`s within one calendar |
| A15 | Disk full: the error shows, but the entry is there until the app closes; trying again doubles it | Take the change back if saving fails |
| A10 | Editing an event: the end is refused, but the new title stays. The form checks this first, so mostly the CLI | Check before writing |
| A16 | A device with a clock years behind trashes something: the others delete it for good at once. The same if a clock runs ahead | Count from when this device first saw it in the trash |
| A17 | Restored on one device while the other's 30 days run out: gone | Hard to avoid; rare. Accept? |
| A23 | An imported entry deleted for good comes back with the next **Refresh** (after 30 days by itself) | Remember the `UID`s that were deleted |
| A14 | **Fixed 2026-12-26.** An empty data file opens as "no data", without a word. Files are written so that this should not happen | Treat an empty file as damaged |
| A18 | A first sync above 16 MiB in one message fails. It takes very long pasted texts; ordinary use is far below | Raise the limit, or say it in the UI |
| A4 | A file with two versions of an entry: the first counts, not the newest | Look at `SEQUENCE` |
| A21 | Ticked on one device while made repeating on the other: the tick is gone | Accept? |

## Crashes

| # | What happens | Suggested fix |
|---|---|---|
| C1 | **Fixed 2026-12-26.** A damaged `settings.json` keeps the app from starting (named as damaged) | Start with standard settings and say so |
| B6 | An absurd reminder number from a faulty device crashes a debug build; release builds are fine | Saturating arithmetic |

## Wrong dates and reminders

| # | What happens | Suggested fix |
|---|---|---|
| C6 | Another WebUntis account is entered while a week still loads: that week of the old account is kept and shown | Drop answers of an old login |
| D13 | Whole-day entries ring at 9:00 or 7:00 on the days the clock changes; when travelling at, for example, 2:00 at night | Use 8:00 of the day on this device, in core and UI |
| D14 | "1 day before" is an hour off when the clock changes in between | Count days as days |
| D15 | A late reminder of a whole-day entry never rings on a device far to the west of where it was made | End the day in the device's zone |
| D17 | A reminder more than 60 days ahead (from an imported calendar) rings late | Look as far ahead as the longest reminder |
| D12 | An event made in another time zone can be missing from today's list if it is still yesterday there | Compare dates in this device's zone |
| D4 | Import: a weekly series in UTC near midnight lands on the wrong weekday | Shift the weekdays along, or keep it in UTC |
| D5 | Import: a left-out date given without a time is a day off for a series in a zone to the west | Take such dates as they are written |
| D6 | Import: whole-day entries with `DURATION` lose a day over the autumn change | Count days as days |
| D9 | Import: a first date that does not fit its rule is silently missing | Add it as an entry, or name it as skipped |
| D2 | Import: 15 of 17 tried Outlook zone names were unknown, nearly all outside Europe; zones the file defines itself too. Such entries are skipped and listed | A fuller list; read `VTIMEZONE` |
| D1 | Rules that end before 2027-01-01 are refused as "invalid", also in imports. The app checks every rule against a start in 2027 | Check against the entry's own start |
| D11 | A repeating task that comes less than about every 2 years is in no list until it is near. An undone date of a series that ended goes after 7 days | List the next date however far; keep undone ones of ended series |
| D10 | A series without a single date (such as 30 February) is accepted and then in no list | Refuse it |

## Interface and import

| # | What happens | Suggested fix |
|---|---|---|
| E6 | An entry with a reminder over 60 days ahead cannot be saved in the form, whatever is changed | Leave an untouched reminder alone |
| E7 | An imported whole-day alarm ("9:00 the day before") is shown as 18:00. It rings at the right time until it is edited | Show minutes of whole-day entries as day and time |
| E3 | Changing how often a series repeats drops its end; the form shows neither | Keep the end, or show it |
| A5 | A file with two calendars in it is refused as "not a calendar" | Read all of them |
| A6 | A line without a colon, names in lower case, or old Mac line ends make the whole file unreadable | Leave out bad lines; ignore case |

## What holds

- 1,500 random histories of three devices (add, edit, split, tick, cancel, trash, import,
  restart, sync in any order) always ended the same on all three.
- Edits of different fields of one entry, and notes typed into on two devices: nothing lost.
- Damaged or cut data files are named as damaged and left alone. Two processes on one
  folder lose nothing.
- The WebUntis password was in no file, event or setting. Odd, empty and HTML answers of
  WebUntis crash nothing, and the saved week stays.
- 400 random daily and weekly rules match a plain count over the calendar; the clock change
  does not move a series.
- The alarms handed to the phone always match the entries, and nothing done rings.
- Random bytes in messages and calendar files crash nothing.
- Revoked and unknown devices get nothing (tests from before this session).

## Not tested, and why

- **Android itself** (alarms, restart, Doze, background sync): no phone and no Kotlin
  build here. From reading: nothing listens for a change of time zone or clock, so alarms
  move only when the app next runs; and titles are written to the system's debug log (B7).
- **Windows**, real keystores, the real window and tray, and the UI with the real core.
- **The real WebUntis**: not allowed. How many failed logins it takes is unknown.
- **`peers.json` damaged while running**, and password text in the log: only read, not tested.
- **Fully random calendar files and rules** (fuzzing): a simple generator was used.
  `proptest` and `fast-check` would find smaller cases, but need your yes.

What a person should still try is in [testing-homeroom.md](../testing-homeroom.md), 40 to 49.

## Changes made so that code can be tested

`core/src/doc.rs` has three small functions that exist in tests only
(`set_field_for_test`, `set_root_for_test`, `set_text_for_test`).
