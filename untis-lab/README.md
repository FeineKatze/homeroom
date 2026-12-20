# untis-lab

Finds out which ways to WebUntis's timetable work for one school, before any of
it goes into the app. **Independent of the app**: no shared code, no
dependencies (Node 22 or newer, built-in `fetch`).

What comes next in the app: [../docs/roadmap.md](../docs/roadmap.md).

## Use

```sh
cp .env.example .env.local      # git ignores this file; fill in user and password
node probe.mjs                  # every probe, this week
node probe.mjs reach            # only what needs no login
node probe.mjs jsonrpc --week 2026-09-21
```

Behind a proxy (like the sandbox Claude Code works in) Node's `fetch` needs
`NODE_USE_ENV_PROXY=1` in front.

## Probes

| Probe | Way | Login |
|---|---|---|
| `reach` | Is the server up, does the old API answer, which doors are closed | none |
| `errors` | What a refused login (made-up user name) and an ended session answer | user and password |
| `teachers` | Which teacher entries come replaced or without a full name | user and password |
| `jsonrpc` | The documented JSON-RPC API (`/WebUntis/jsonrpc.do`): `authenticate`, `getTimegridUnits`, `getTimetable` for the person and for the class | user and password |
| `extras` | More of the JSON-RPC API: subjects (with colors?), holidays, school years, and how many weeks one request can return | user and password |
| `rest` | What the web page does: form login, `api/token/new`, then `api/rest/view/v1/…` (undocumented, may change) | user and password |

Not tried: the Untis Mobile QR code login (the school uses user and password) and
the official OAuth platform API (the school or Untis registers the app).

## What stays on your computer

`.env.local` (the login) and `samples/` (the answers, saved for later tests) are
git ignored. Secrets in the answers (anything named session, token, password,
secret) are blanked, but they still hold names, teachers and your timetable:
**look before sharing a sample.** Passwords are never printed.

## Results for my-school.webuntis.com

See [RESULTS.md](RESULTS.md).
