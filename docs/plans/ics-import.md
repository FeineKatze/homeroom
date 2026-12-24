# ICS imports for the calendar

Part of the [roadmap](../roadmap.md). Research notes and steps, written 2026-12-15.
Reading a file (`core/src/ics.rs`) and saving it (`core/src/doc/import.rs`, data format
12, `school-cli import`) are built, and so are the commands `preview_calendar` and
`import_calendar` with downloading from a link, and the screen ("Import" in the
calendar) (2026-12-22). Import groups (data format 13): one color preset for a calendar,
deleting a whole import, undo. Next: trying real calendars.
What the backend's events and tasks can hold is in [../ui-api.md](../ui-api.md)
(`add_event`, `add_task`, `skip_occurrence`, `edit_occurrence`).

## What it is

Read an `.ics` file (iCalendar, RFC 5545), for example from Google or Outlook
calendar, a school's timetable export or a holiday calendar, and add its entries
as events (and to-dos as tasks).

## How the file maps to what the app has

| In the `.ics` | In the app | Notes |
|---|---|---|
| `VEVENT` `SUMMARY`, `DTSTART`, `DTEND`, `DESCRIPTION` | event: title, start, end, description | A date without a time is all day; its `DTEND` is the day *after* in ICS, the app's `end` is the *last* day (**⚠ 2** in the API doc). |
| `TZID` / UTC (`…Z`) / floating | the event's `tz` | Floating times (no zone) take the device's zone. |
| `RRULE` | `rrule` | The app takes `FREQ=DAILY|WEEKLY|MONTHLY|YEARLY` with `BYDAY`, `COUNT`, `UNTIL`, `INTERVAL`; it **refuses `BYHOUR`, `BYMINUTE`, `BYSECOND`**. Those, `RDATE` and `EXRULE` need a decision (skip the entry and say so, or expand into single events). |
| `EXDATE` | `skip_occurrence` for each date | |
| `RECURRENCE-ID` (one changed date of a series) | `edit_occurrence` | |
| `VTODO` `SUMMARY`, `DUE` | task: title, due | |
| `VALARM` | the reminder (`remind`) | Only when it is a simple "N before start". |
| `COLOR`, `CATEGORIES` | color / preset | Optional. |
| `UID` | nothing yet | See "Importing twice" below. |
| `LOCATION`, `ATTENDEE`, `ATTACH`, … | dropped (or appended to the description) | Decide. |

## Research

- **Parser**: the [icalendar](https://docs.rs/crate/icalendar/latest) crate parses
  `.ics` into events and to-dos and uses the `rrule` crate for recurrence; the app
  already depends on `rrule` 0.14 and `jiff` (IANA zones, bundled database), so
  the recurrence side is partly there. Its tests mention that `TZID` on
  `EXDATE`/`RDATE` was once dropped and was fixed in 0.17.10; **check the version
  and test with real files**. I found no other Rust parser worth comparing and
  nothing about `VTIMEZONE` blocks (files from Outlook often carry their own zone
  definitions with Windows names; the importer should map known names to IANA and
  report the rest).
- Search results were thin: this is a starting point, not a verified comparison.
  A prototype importer with a few real exports (Google, Outlook, Apple, a school
  timetable) is the test.

## Decided (2026-12-16)

- **One-time import first**; a subscription may be added later on top.
- **Remember the source `UID`** on imported items (a new field, so **the data format
  goes up from 11 and all devices update together**). This makes importing the same
  file twice safe and keeps subscriptions possible.
- **Imported entries live in the normal calendar**, like any event.
- **Pick by pasting text or a link first**, no new dependency; the dialog plugin
  (file picker) can come later, with asking first.


## Decided (2026-12-22)

- Parser: `icalendar` 0.17.18, used only to split the file into its parts; dates, zones
  and repeats go through `jiff` and `rrule` as everywhere else.
- Importing again **skips** what is already there, so own edits are never overwritten.
- **Finished one-time events** are left out by default, with a checkbox to include them.
- **One color** for the whole import, picked in the preview.

## What reading does (built)

`ics::read` gives entries and skipped ones with a reason. Location is added to the
description; the first alarm before the start becomes the reminder; UTC times are shown
in the calendar's zone (`X-WR-TIMEZONE`) or the device's; common Windows zone names are
known. Skipped: no title, event without start, unreadable date, unknown zone, `RDATE`,
`EXRULE` or repeats within a day, cancelled, a second entry with the same `UID`, and
changes to "this and all following" dates.

Imported items without an alarm in the file **do not remind**, unless "standard
reminders" is chosen for the import. Deleted items (also in "Recently deleted") count as
already imported until they are removed for good.

## Open

All steps are built, and refreshing from a link (2026-12-24): by hand, adding only what
is new. Confirmed by the owner before that: the screen on PC and phone, grouping, delete
and undo, with a holiday calendar from a file.

- Refreshing does not take over entries that were moved or removed at the source, and
  brings back a deleted one once it is gone from "Recently deleted" too.
- A calendar imported before 2026-12-24 has no link: delete it and import the link again.
- Try more real calendars (Google, Outlook, a school export).
- Not built: refreshing by itself, a file picker (needs the dialog plugin: ask first).
