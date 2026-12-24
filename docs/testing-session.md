# The automatic testing session

One last thorough round of automated tests, in a fresh session so that it starts without
this project's chat history.

**How to start it:** in the project folder run `claude`, pick Opus with `/model`, and
paste the prompt below. Change the two "Allowed" lines first if you like.

```
Do a thorough automated testing session on this project (Homeroom, a school app with
peer-to-peer sync for Linux, Windows and Android). It is mostly finished. Take as long as
it needs and write as many tests as are useful.

Read first: README.md, docs/testing-session.md (this prompt and the facts below it),
docs/roadmap.md (especially "Known issues"), docs/ui-api.md, docs/ui-design.md and
docs/testing-homeroom.md.

Work in three phases, and keep your progress in files so that you can resume:

1. Research how people break apps like this: task, calendar, note and timetable apps,
   local-first and CRDT sync, .ics import, reminders on Android, WebUntis clients. Read
   real issue reports in their public trackers. Write docs/testing/break-list.md: each
   way of breaking it, where you got it (link), whether it applies here, and how to test
   it. Also add what you find by reading our code. Sort by harm: lost or duplicated data,
   security, crashes, wrong dates or reminders, then the interface.
2. Write tests from that list, the most harmful first. Run them.
3. Report in docs/testing/findings.md: each real failure with how to reproduce it, how
   bad it is and a suggested fix; what you could not test and why; what a person still
   has to try by hand (add those to docs/testing-homeroom.md).

Rules:
- A failing test is a finding. Never weaken or delete a test to make it pass. Keep a
  known failure in the suite, marked ignored with the reason.
- Do not change how the app behaves. Collect the fixes and ask me at the end. Changes
  that only make code testable are fine; say which you made.
- Allowed new dependencies, for tests only: none until you have asked me. If property
  testing or fuzzing tools would help, ask once, early, and carry on meanwhile.
- Allowed subagents: none unless I say so.
- Only read on the web. Post nothing, and put nothing about me or this project into
  searches or requests.
- Commit locally in small steps. Never push.
```

## Facts the new session needs

- Commit as `git -c user.name=FeineKatze -c user.email='132935839+FeineKatze@users.noreply.github.com' commit`,
  staging files by name.
- Never read `untis-lab/.env.local`; `untis-lab/samples/` and `ics-samples/` are private
  data. Never try logins on the real WebUntis. `legacy-ui/` is frozen.
- Checks: `cargo fmt --all`; `cargo clippy --all-targets -p schoolsync-core -p school-cli
  -p school-app --features school-app/typegen`; `cargo test -p schoolsync-core`;
  `cargo test -p school-app --features typegen`; in `ui/`: `npm run lint`,
  `npm run build`, `npx vitest run`. Commit only after checking every exit code.
- In the sandbox set `CARGO_HOME` under `$TMPDIR` (allow `index.crates.io` and
  `static.crates.io`). No browser can start there, so there are no screenshots; there is
  no Android SDK, so Kotlin is neither compiled nor run.
- UI tests run against the stand-in backend in `ui/src/api/mock/`, not the Rust core. A
  rule is only tested if a Rust test covers it; places where the two differ are findings.
- Promises worth attacking: devices that sync end up the same; deleting wins over
  editing; importing never overwrites and refreshing only adds; a revoked device gets
  and gives nothing over direct sync; passwords are never in the synced data or the logs (one is sent
  to another device only when the user sends the login and it is accepted there); a locked
  keystore never leads to a new key or lost data; older builds do not edit newer data.
