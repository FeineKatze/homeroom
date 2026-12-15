# Roadmap

What we want to do and add. Only points for now; details come when one is started.

Related: [ui-design.md](ui-design.md) (how the UI should look and behave),
[ui-api.md](ui-api.md) (what the backend offers the UI),
[ui-port-notes.md](ui-port-notes.md) (what to keep from the old UI),
[../untis-lab/RESULTS.md](../untis-lab/RESULTS.md) (WebUntis research),
[testing-homeroom.md](testing-homeroom.md) (testing on real devices).

## Accepted / Planned

### WebUntis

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

### Background runners + notifications

See also the notification notes (no plugin yet; ask before adding one) in
[ui-design.md](ui-design.md) (the "notifications" point) and [ui-api.md](ui-api.md).

## Need to look at

- Cloud integration
- Left and right pane resizable on the PC

## Uncertain

- Completely customizable tabs and layouts
- macOS and iOS
