# Automatic tests of the real PC app

Plan, 2026-12-25. The trial (step 1) passed: `scripts/ui-test.sh` starts the app on a
hidden screen, adds a task and takes a screenshot. It has to be run outside Claude's
sandbox, which allows no local sockets. `tauri-driver` is not needed: the script talks to
`WebKitWebDriver` itself. A test copy gets no keystore, so it keeps its keys in files and
shows the warning about that.

A script clicks and types in the built app, with the real core, and takes screenshots. It
covers what the UI tests cannot, since those run against a stand-in backend.

## Tools

| What | For | State |
|---|---|---|
| `WebKitWebDriver` | controls the app's web view | installed |
| `cage` | a hidden screen, so that no window appears | `sudo pacman -S cage` |

These are for testing only; the app gets no new dependency. The script speaks the WebDriver
protocol with Node's own `fetch`, so there is no new package either.

## Keeping away from the real data

Each test copy gets, all in a temporary folder that is new on every run:

- `SCHOOLAPP_DATA_DIR` and `SCHOOLAPP_PORT` (the app has both already, and with its own data
  folder it may run beside the real one);
- its own `XDG_DATA_HOME`, `XDG_CONFIG_HOME` and `XDG_CACHE_HOME`, where the web view
  keeps the UI's settings;
- its own D-Bus session, so that it cannot reach your keyring or show notifications.

The script never switches on "Start at login".

Test copies are visible to other devices on the network while they run, as unpaired ones.

## Steps

1. **Trial.** Build a debug app, start one copy, add a task, take a screenshot. This shows
   whether it runs inside Claude's sandbox. If not, you run `scripts/ui-test.sh` yourself
   and Claude reads its output and screenshots. It also shows whether a copy starts
   without a keystore.
2. **One copy** (all 15 passed on the real app, 2026-12-25): walkthrough steps 4, 6, 7, 9, 10, 12, 14, 16–18, 34–36, 39 and
   41. The scenarios are in `scripts/ui-test/steps.mjs`; `ui/src/walkthrough.test.ts` runs
   them against the stand-in backend with the other UI tests. 15 needs a link (see below).
3. **Two copies** (8 of 9 passed on the real app, 2026-12-25; the revoke check was wrong and
   is corrected, not yet rerun; `scripts/ui-test/two.mjs`): pairing
   by code (3), then 6–8, 10, 11, 38, 39 and 50. "Offline" needs no
   tricks: run one copy alone, change something, quit it, do the same with the other, then
   start both.
4. **Screenshots** of every tab in both themes, to look through for cut off or misplaced
   things (36). At one size only, 1280×720: the hidden screen ignores resizing.

Each step gets a commit. A failure found is reported, not fixed, until you choose.

## Not covered

- The phone, Windows, and the tray.
- WebUntis (19–24): the built app talks only HTTPS to the server typed in. A fake school
  would need a switch in test builds; to be decided later.
- Importing and refreshing a link (13, 15), unless a server on this computer is accepted as one.
- Reminders arriving, and anything overnight.
