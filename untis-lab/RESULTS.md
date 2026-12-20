# Results for my-school.webuntis.com

First run with a student login (2026-12-15), week of 2026-12-14.

| Way | Works | What it gives |
|---|---|---|
| No login | Server up. `jsonrpc.do` exists (error -8520 "not authenticated"). No anonymous timetable (public weekly page: 403). | |
| **JSON-RPC** (`jsonrpc.do`) | **Yes.** `authenticate` gives a session, person type 5 (student), person id and class id. `getTimegridUnits` (5 days), `getTimetable` for the person (45 lessons that week) **and for the whole class (146)**. | One entry per single period. Date and times as numbers (`20261216`, `1045`). Teachers, rooms, classes, subjects as `{id, name, longname}`. `code` (`irregular`, cancelled…), `lstext`, `substText`, `activityType` (for example an exam: "Veranstaltung"). Subject lists can be empty for events. |
| **REST** (form login, token, `api/rest/view/v1`) | **Yes.** `app/data` (person, school year, time grid), `timetable/entries` (34 entries, 5 days). | Double periods merged into one entry (ISO times), `status` REGULAR / CHANGED / CANCELLED, a **color per lesson** (`color`), teacher, subject (short and long name) and room in numbered positions, `lessonText`, `substitutionText`. Undocumented: it can change without notice. |

## Comparing

- JSON-RPC is documented, one session cookie, easy to test and to mock. Its data is flatter and needs the school's own lesson codes for "cancelled".
- REST has what a timetable view wants (status per lesson, colors, merged double periods) but it is what the web page uses internally, not a promise to outside programs.

## The extras probe (same day)

| Call | Result |
|---|---|
| `getSubjects` | **1688 subjects** for the whole school, each with `id`, `name` (short, like `1ph1`), `longName` ("Physik Q11"), `active`, **`foreColor` and `backColor`**. Only 15 are the student's own, found by the ids in their timetable. |
| `getStatusData` | The colors of the lesson types and codes: cancelled `b1b3b4`, irregular `a781b5`, exam `ffed00`, and so on. |
| `getSchoolyears` | 4 school years with start and end (`20260915`–`20270730` is the current one). |
| `getHolidays` | Empty (0 items) for this school. |
| `getCurrentSchoolYear` | Not available (-32601); use `getSchoolyears`. |
| `getLatestImportTime` | Unix milliseconds of the last timetable import: cheap to ask whether anything changed. |
| One `getTimetable` request | 4 weeks: 69 lessons; **12 weeks: 342 lessons**, so a whole term in one go works. |
| A week a year ago | Error -7004 "no allowed date": dates outside the school's school years (or what the school allows) are refused. |

## Recommendation

**Use JSON-RPC alone.** Everything the timetable needs is there: lessons with
teacher, room and subject; **colors per subject** (so WebUntis subjects can become
the color presets, as planned); the colors for cancelled and irregular lessons; a
cheap "did anything change" call (`getLatestImportTime`); and months of lessons
in one request. It is documented and needs only the school's own login. REST is
not needed; skip it unless something turns up that only it has.

For the app:
- Fetch `getSubjects`, `getStatusData`, `getTimegridUnits` once per session (or when the import time changes); fetch the timetable week or weeks that are shown.
- The student's own subjects = the ids in their own timetable (1688 is the whole school). Offering the 15 as presets, not all of them.
- Handle -7004 (a date the school does not allow) and "not authenticated" (log in again) quietly.
- Merge double periods in the UI if wanted (JSON-RPC lists single entries with the same subject back to back).

## Open

- What a wrong password, a locked account and an expired session look like (not tried: repeated wrong logins might lock the account).
- Whether other schools allow the same; some switch JSON-RPC off or use single sign-on. The app must handle "not available" and keep working without WebUntis.
- How long a session lives, and whether `authenticate` is rate limited.

## Errors (2026-12-20, `node probe.mjs errors`)

- A login with an unknown user: `-8504 bad credentials`.
- A call after logout, with the old session: `-8520 not authenticated`. The app
  logs in again once on this.
