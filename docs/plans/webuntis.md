# WebUntis

Part of the [roadmap](../roadmap.md). Research: [../../untis-lab/RESULTS.md](../../untis-lab/RESULTS.md)
(use the JSON-RPC API alone). Plan written 2026-12-16; **built** (2026-12-20), this is the record.

## Decided

- JSON-RPC alone. WebUntis is optional: off until set up, each user logs in with
  their own account, nothing about it ships in the app.
- **HTTP client: `ureq` 3** (owner agreed on 2026-12-16, after the check below).
- **Offline cache: yes**, an encrypted local file (the same `Vault` seal as the
  document, never synced), so the pane shows the last timetable offline.
- The password goes in the OS keystore (`core/src/secrets.rs`), not in the
  synced document. Server, school and user name are a plain per-device setting.

## HTTP client check (2026-12-16)

The Rust side had no HTTPS client. Compared in scratch crates:

| | `ureq` 3 | `reqwest` 0.13 |
|---|---|---|
| New crates for the app | 5 (ureq, ureq-proto, utf8-zero, a newer `rustls` patch, …) | 14+, an async HTTP stack |
| TLS with the project's `ring` (no cmake) | **Yes**, with `default-features = false, features = ["rustls-no-provider", "rustls-webpki-roots"]` and the provider installed once (`rustls::crypto::ring::default_provider().install_default()`) | Possible (`rustls-no-provider`), but it brings `rustls-platform-verifier`, which needs Java glue on Android |
| Trap | ureq's default `rustls` feature pulls **aws-lc-rs and cmake**, which the project avoids (see the comment in `core/Cargo.toml`). Do not use the default features. | The default TLS is also aws-lc |
| Root certificates | bundled (`webpki-roots`), no system store, same on all platforms | system store through the platform verifier |
| Blocking | yes: call it through `tokio::task::spawn_blocking` | async |
| Proxy | read from the environment | |

Tried: a scratch program with the settings above, on Linux in the sandbox, did a real
HTTPS request to `my-school.webuntis.com` and got the JSON-RPC answer
(`-8520 not authenticated`). **Not tried:** the Windows and Android cross builds
(this sandbox has neither Rust target). `ureq` brings only pure-Rust crates and
`ring`/`rustls` are already built for both targets by the project, so the risk is
low; the real check is `scripts/build-all.sh` on the owner's machine after step 2.
`reqwest 0.13` is already in the lock file through Tauri (Android only, without TLS),
which does not help us.

## Steps

0. (done) Decisions above.
1. **(done 2026-12-16)** **Core, no UI.** `core/src/untis/` (`transport`, `rpc`, `week`, `model`, `credentials`, `cache`, `mod`), 18 tests with a fake transport, one ignored test against the real server. Not yet wired to the device: the settings, the keystore account and the cache file path come in step 2. `core/src/untis/`: a small transport trait over `ureq` (tests use
   canned answers), the JSON-RPC calls (`authenticate`, `getTimetable`,
   `getSubjects`, `getStatusData`, `getTimegridUnits`, `getSchoolyears`,
   `getLatestImportTime`, `logout`), login again on -8520, error codes (login
   refused, not allowed date, unavailable, not set up), the day-by-day lesson
   structure (subject name and color, teacher, room, text, status; double periods
   merged), the password in the keystore, the encrypted cache. Tests with small
   made-up fixtures in the shape of the real answers (the real samples stay out of git).
2. **(done 2026-12-16 except the build check)** **Commands and mock.** Device settings (`Settings.untis`), the password under `<device>.untis` in the keystore, `untis.cache` next to the data, commands `get_untis`, `connect_untis`, `disconnect_untis`, `untis_cached_week`, `untis_week` (blocking work off the async threads), the browser mock (passwords `wrong`, `down`, `expired`; `mock.untisOffline(true)`), docs in `ui-api.md`. **Still to do: the owner runs `scripts/build-all.sh` for Windows and Android.** Original plan: connect (test the login, then store), disconnect, status,
   timetable for a week; regenerate the TypeScript types; a mock WebUntis in
   `ui/src/api/mock`; `docs/ui-api.md`. Then check `scripts/build-all.sh` for
   Windows and Android.
3. **(done 2026-12-16)** **Settings, both layouts, same sections** (nothing is filled in by default: the school is suggested from the server; the tab's not-set-up state has an Open Settings button). Original plan: (see [../ui-design.md](../ui-design.md)):
   a WebUntis section with server, school, user name, password, Test connection and
   Disconnect. The password is never shown again. Without a connection the WebUntis
   tab says "Set up WebUntis in Settings" with a button.
4. **(done 2026-12-20)** **The pane** (see [../ui-design.md](../ui-design.md); left out: the
   `getLatestImportTime` check, weeks are simply asked for again after five minutes).
   Original plan: check `Layout.png` and the owner's WebUntis screenshot first. Week
   Mon–Fri, `<` `>`, Today, periods down the side from the school's time grid; subject
   colors; cancelled lessons grayed and struck through, irregular ones marked;
   details on tap or click; compact on the phone with swipe between weeks; loads the
   shown week first, then its neighbors; `getLatestImportTime` as the cheap "did it
   change" check; "last updated" when offline.
4b. **(done 2026-12-20)** **Send the login to another device** (added 2026-12-20), right after the pane.
   Works in every direction: any paired device that is set up can send to any other
   paired device (PC to phone, phone to PC, PC to PC, phone to phone).
   - In Settings, WebUntis, when connected: "Send to a device", then pick one that is
     online.
   - The receiver asks "Take over the WebUntis login for <user> from <device>?",
     also naming the server. Nothing is stored without that confirmation. If it
     already has a login, the question says that it will be replaced.
   - On accept the receiver logs in with it, and only then keeps the settings and puts
     the password in its own keystore. The sender is told whether it worked.
   - Sent only over the paired, encrypted connection, to the one chosen device, only
     when asked. Never in the synced document, never shown as text or QR code, never
     logged, never written to a file.
   - Removing a device later does not take the password back; only changing it at the
     school does. The settings text says so.
   - Needs one new message kind between devices (and its answer), and must behave
     sensibly with a device on an older version (say that it needs an update).
5. **(done 2026-12-20)** **Subjects as color presets:** "Add my subjects as presets" under Colors in
   Settings: the ~15 subjects in the student's own timetable, not the school's 1688,
   skipping ones that exist, named by long name.
6. **(done 2026-12-20; probe run by the owner: a refused login answers -8504, a call
   after logout -8520, both as the app expects)**
   **Closing:** wrong-password and session-expiry probes in `untis-lab` (the owner
   runs them), docs, and the roadmap.

What I can check here: the Rust tests and the UI tests with the mock. Only the owner
can check it against the real school, on the PC and the phone.
