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

## Recommendation (to be confirmed by the `extras` probe)

Use **JSON-RPC as the main way**, since it is documented and works with the plain login the school offers. Take lesson colors and subject names from `getSubjects` if it has them (run `node probe.mjs extras`); use REST only as an addition, if something the app needs is missing and cannot be had from JSON-RPC.

## Open

- Colors in `getSubjects`? Holidays and school year dates? How many weeks per request (the `extras` probe tells)?
- What a wrong password, a locked account and an expired session look like (not tried: repeated wrong logins might lock the account).
- Whether other schools allow the same ways; some switch JSON-RPC off or use single sign-on. The app must handle "not available" and keep working without WebUntis.
