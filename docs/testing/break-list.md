# How this app could break

Phase 1 of the testing session (docs/testing-session.md), 2026-12-24. Two sources: what
people report about similar apps (links, all read on public trackers), and what reading
our own code turned up ("our code": suspicions only, until a test shows them).

What the tests found is in [findings.md](findings.md). The **State** column:
`ok` = tested, holds, `FAILS` = a test shows it, `hand` = needs a person or a device.

## 1. Lost or duplicated data

| # | How it breaks | Source | Applies to us? | How to test | State |
|---|---|---|---|---|---|
| A1 | The same `.ics` imported twice gives everything twice | [nextcloud 589](https://github.com/nextcloud/calendar/issues/589), [nextcloud 53](https://github.com/nextcloud/calendar/issues/53), [kairos 223](https://github.com/tux1235/kairos/issues/223) | On one device no (known by UID); on two devices that have not synced yet, probably | Import on two forks, merge, count | FAILS |
| A2 | Refreshing a calendar on two devices at once doubles its new entries | our code | Probably, as A1 | Same with a refresh | FAILS |
| A3 | Two different calendars use the same UIDs (`1`, `2`, …): the second one's entries count as "known" | our code | Probably | Import two calendars with equal UIDs | FAILS |
| A4 | A file holds two versions of an entry (higher `SEQUENCE`): the old one wins | [ical.js 257](https://github.com/kewisch/ical.js/issues/257) (such a file) | Probably | Read a file with both | FAILS |
| A5 | A file with several calendars: only the first is read, silently | our code | Probably | Two `VCALENDAR` in one text | FAILS |
| A6 | "Import successful", but nothing was added and nobody says so | [Fossify 1089](https://github.com/FossifyOrg/Calendar/issues/1089) | We list what is skipped; check nothing is left out unlisted | Count in = added + skipped, random files | FAILS |
| A7 | One device changes a series "from this date on" while the other ticks, cancels or moves a later date: that is lost | [Mozilla 2016998](https://bugzilla.mozilla.org/show_bug.cgi?id=2016998) (related) | Probably | Fork, split / tick, merge | FAILS |
| A8 | Both devices split the same series, at the same or different dates: doubled or lost dates | our code | Probably | Fork, split both, merge, count dates | FAILS |
| A9 | Splitting again at the same date overwrites the earlier second half | our code | Perhaps | Split, make endless, split again | FAILS |
| A10 | A refused edit is half saved (the title changes, the error says it failed) | our code | Probably | Edit with a bad end, read back | FAILS |
| A11 | Two devices change different fields of one entry: one change is lost | [super-productivity 10382](https://github.com/super-productivity/super-productivity/issues/10382) class 3 | Should not (fields are kept apart) | Random edits on forks, compare | ok |
| A12 | Devices stay different for good after concurrent edits | same, classes 2, 5, 6; [automerge 595](https://github.com/automerge/automerge/issues/595) | Should not | Seeded random edits on 3 devices, random sync order, restarts | ok |
| A13 | Deleting on one device while editing on the other brings back a broken entry | same, class 5 | Should not | In the random test, and one by hand | ok |
| A14 | The data file is empty after a crash and is taken for "no data" | [Obsidian forum](https://forum.obsidian.md/t/0-byte-file-again-note-completely-destroyed/30000), [super-productivity 11049](https://github.com/super-productivity/super-productivity/issues/11049) | Perhaps | Truncate the file at every length, open | FAILS |
| A15 | Disk full or folder read-only: the change is shown as failed but is there; a second try doubles it | our code | Probably | Read-only folder, add, look | FAILS |
| A16 | A wrong clock empties the trash too early, on every device | our code | Probably | Trash with an old date, sync | FAILS |
| A17 | Restoring on one device while the other's trash expires: the entry is gone | our code | Probably | Fork, restore / purge, merge | FAILS |
| A18 | A big first sync is larger than one message may be, and never succeeds | our code; [automerge 705](https://github.com/automerge/automerge/issues/705) (memory) | Perhaps | Sync a document above 16 MiB | FAILS |
| A19 | The last words typed into a note are missing | [Joplin 5129](https://github.com/laurent22/joplin/issues/5129) | Perhaps, when leaving within 0.8 s or when saving fails | UI test: type, leave at once; save fails, then works | FAILS |
| A20 | Notes typed on two devices at once lose text | [Obsidian forum](https://forum.obsidian.md/t/obsidian-sync-on-iphone-overwrites-newer-data-causing-data-loss/85214) | Should not | Random typing on forks | ok |
| A21 | A task ticked on one device while the other makes it repeat: the tick is lost | our code | Probably, small | Fork, merge | FAILS |
| A22 | Two processes on one data folder overwrite each other | our code | Should not (lock) | Two `Device`s on one folder | ok |
| A23 | An imported entry that was deleted for good comes back with the next refresh | our code | Probably | Import, delete, refresh | FAILS |
| A24 | An error half way through adding, then a second try: it is there twice | our code | Probably | UI: the reminder fails | FAILS |
| A25 | A double click on Add adds two | our code | Probably | UI: two clicks | FAILS |
| A26 | Text of one note is written into another | found while testing A19 | Yes | UI: leave a note at once; core: version of another note | FAILS |

## 2. Security

| # | How it breaks | Source | Applies? | How to test | State |
|---|---|---|---|---|---|
| B1 | A revoked device still gets or sends changes | our code | Should not | Existing sync tests, plus: revoked, then dials again after restart | ok |
| B2 | The WebUntis password ends up in a file, the log or the synced data | our code | Should not | Set up with a known password, search every file and event | ok |
| B3 | An unknown device gets data by connecting | our code | Should not | Raw connection (existing tests) | ok |
| B4 | Damaged or hostile messages crash a device | our code | Should not | Random bytes into frame and sync readers | ok |
| B5 | A calendar file or link hangs the app | [icalendar 155](https://github.com/hoodie/icalendar/issues/155): time doubles per lower-case `begin:` line | The version we use; must be measured | Growing number of `begin:` lines, time it | FAILS |
| B6 | A paired device with a wrong clock or odd data breaks the others | our code | Perhaps | Write broken fields into the document, list everything | FAILS (debug builds) |
| B7 | Entry titles are written to the system log on Android | our code | Yes, in the debug log | Code review | seen in code |
| B8 | A password that no longer works is sent again and again, until the account is locked | our code | Probably | Fake server refuses the login, look at ten weeks | FAILS |

## 3. Crashes and hangs

| # | How it breaks | Source | Applies? | How to test | State |
|---|---|---|---|---|---|
| C1 | One damaged small file (`settings.json`, `peers.json`) keeps the app from starting | our code | Probably | Empty and cut files | FAILS |
| C2 | Odd repeat rules hang the lists (`INTERVAL=0`, `COUNT=0`, dates that never come) | our code | Perhaps | Odd rules with a time limit | ok |
| C3 | Far-away dates (year 1, 9999) crash | our code | Perhaps | Add and list them | ok |
| C4 | A WebUntis answer of another shape crashes (missing field, empty list) | [BetterUntis 201](https://github.com/SapuSeven/BetterUntis/issues/201), [HA 324](https://github.com/JonasJoKuJonas/homeassistant-WebUntis/issues/324) | Should not | Fake server with holes in every answer | ok |
| C5 | The school moves to a new address: an HTML page comes back | [HA 231](https://github.com/JonasJoKuJonas/homeassistant-WebUntis/issues/231) | Should say so and keep the saved week | Fake server answers HTML | ok |
| C6 | The second account shows the first one's timetable | [HA 169](https://github.com/JonasJoKuJonas/homeassistant-WebUntis/issues/169) | Should not (cache is cleared) | Connect with another account; also while a week is loading | FAILS |
| C7 | Old versions of the data cannot be read | our code | Should not | Existing schema tests | ok |

## 4. Wrong dates and reminders

| # | How it breaks | Source | Applies? | How to test | State |
|---|---|---|---|---|---|
| D1 | A rule that ends (`UNTIL`) before 2027-01-01 is refused | our code: it is checked against a start of 2027-01-01 | Probably | `check_rrule`, and an import | FAILS |
| D2 | A time in another zone comes out an hour off | [Fossify 535](https://github.com/FossifyOrg/Calendar/issues/535) (Outlook, "Israel Standard Time") | Unknown names are skipped and listed; common ones may be missing | All Windows names; a file with its own `VTIMEZONE` | FAILS |
| D3 | "Every weekday" shows on all days | [Fossify 232](https://github.com/FossifyOrg/Calendar/issues/232) | Should not | Rule with `BYDAY` | ok |
| D4 | A series given in UTC falls on the wrong weekday | our code | Probably | UTC start late in the evening, `BYDAY` | FAILS |
| D5 | Left-out and moved dates of a series are missed (date only, or in UTC) | [ical.js 257](https://github.com/kewisch/ical.js/issues/257), [kairos 223](https://github.com/tux1235/kairos/issues/223) | Perhaps | `EXDATE` as date, in UTC, in another zone | FAILS |
| D6 | All-day entries show a day early or late | [nextcloud 419](https://github.com/nextcloud/calendar/issues/419), [icalendar 175](https://github.com/hoodie/icalendar/issues/175) | Perhaps, with a zone west of UTC or a duration over a clock change | Zones from -11 to +14, `DURATION:P2D` in autumn | FAILS |
| D7 | The last date of a series is missing (`UNTIL` in UTC) | [ical.js 257](https://github.com/kewisch/ical.js/issues/257) | Should not | Several zones | ok |
| D8 | The clock change moves a series by an hour | [nextcloud 7565](https://github.com/nextcloud/calendar/issues/7565) | Should not | Series over both changes | ok |
| D9 | A first date that does not fit the rule vanishes | our code | Probably | Start on Tuesday, rule Monday | FAILS |
| D10 | A series that never takes place is in no list: it cannot be found or deleted | our code | Perhaps | Rule ending before its start | FAILS |
| D11 | A yearly entry on 29 February, or a rule every three years, is not listed | our code: looks 800 days ahead | Probably | List tasks | FAILS |
| D12 | An event near midnight is missing from the first or last day on a device in another zone | our code | Probably | Range query, event in another zone | FAILS |
| D13 | Reminders of all-day entries ring an hour off on the day the clock changes | our code: midnight + 8 hours | Probably, in Rust and UI | `remind_at` on 2027-03-28 and 2027-10-31 | FAILS |
| D14 | "One day before" is an hour off across a clock change | our code: 1440 minutes | Probably | Same | FAILS |
| D15 | A reminder never rings: late, after a restart, after travelling | [Fossify 217](https://github.com/FossifyOrg/Calendar/issues/217), [Fossify 26](https://github.com/FossifyOrg/Calendar/issues/26), [notifee 976](https://github.com/invertase/notifee/issues/976) | Android part: yes, possible | Planner with a fake alarm clock; the rest by hand | FAILS, hand |
| D16 | A done task still rings, or rings again | [tasks 2876](https://github.com/tasks/tasks/issues/2876) | Should not | Planner: tick, look at what stays set | ok |
| D17 | Imported alarms further ahead than 60 days ring late | our code | Probably | Alarm 90 days before | FAILS |
| D18 | "Today" stays yesterday when the app is open over midnight | [Fossify 253](https://github.com/FossifyOrg/Calendar/issues/253) | Should not (reload each minute) | UI test with a moved clock | ok |
| D19 | UI and core disagree about when a reminder rings | our code: written twice | Perhaps | The same table of cases in both | ok |

## 5. Interface

| # | How it breaks | Source | Applies? | How to test | State |
|---|---|---|---|---|---|
| E1 | A holiday is shown as an empty timetable day | [BetterUntis 433](https://github.com/SapuSeven/BetterUntis/issues/433) | By design we show no lessons | By hand | hand |
| E2 | More than 500 entries: the rest is not listed or not reminded of | our code: one page | Perhaps | Mock with 600 tasks | ok |
| E3 | Changing the repeat rule drops the end (`UNTIL`, `COUNT`) unseen | our code: the form shows a rule without its end | Perhaps | Edit a series that ends | FAILS |
| E4 | Dates typed in odd ways are read wrongly | our code | Should not | Random round trips of `readDate`, `parseTime`, reminders | ok |
| E5 | The stand-in backend accepts what the real one refuses, so UI tests lie | our code | Perhaps | Compare the rules of both | partly: one difference, see A26 |
| E6 | An imported reminder further ahead than the form allows blocks every edit | our code | Probably | UI: edit such an entry | FAILS |
| E7 | An imported alarm of a whole day is shown at another time than it rings | our code | Probably | UI: read and write back | FAILS |
