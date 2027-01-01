# v2, steps 1 and 2: smaller builds and the real name

Plan of 2027-01-01. Background and measurements: [v2.md](v2.md).

## 0. After the folder rename (once)

The build folders still hold paths under the old folder name, which can make the next build
fail. Delete `target/` and the build folders under `app/src-tauri/gen/android/`; they are
rebuilt. If "start at login" was on, switch it off and on again in the app.

## 1. Smaller builds (built 2027-01-01, on `main`)

`Cargo.toml` has a release profile: `lto`, `codegen-units = 1`, `strip`, `opt-level = "s"`,
with the core and the libraries behind its lists (`automerge`, `rrule`, `jiff`, `chrono`)
kept at `opt-level = 3`. `panic` stays `unwind`.

Linux, measured:

| | Before | `"s"` for everything | As built |
|---|---|---|---|
| App program | 42.7 MB | 18.4 MB | 19.6 MB |
| `homeroom-cli` | 20.0 MB | | 11.2 MB |
| List of 5 years of data | 228 to 271 ms | about 330 ms | 165 ms |

All Rust tests pass in a release build.

Built by the owner with `scripts/build-all.sh`, all three platforms:

| | 0.1.0 | Now |
|---|---|---|
| Android APK | 32.3 MB | 18.8 MB |
| Linux program | 42.9 MB | 19.6 MB |
| Windows program | 46.3 MB | 15.2 MB |

The Android library still exports every function Java calls by name.

**Left for the owner**, by hand, as `ui-test.sh` and `phone-test.sh` build debug versions,
which these settings do not change: `scripts/build-all.sh` (note the APK's size); start
`out/linux/homeroom`; install `out/android/homeroom.apk` and check that a reminder rings with
the app closed and that background sync works (Rust is called by name there).

Cost: release builds take longer, and crash logs lose function names (this includes the
known Android crash; debug builds keep them).

## 2. The real name (on a branch `v2`)

First commit: add `v2` to the branches in `.github/workflows/build.yml`.

| Where | Old | New |
|---|---|---|
| Crates | `schoolsync-core`, `school-cli`, `school-app`, `school_app_lib` | `homeroom-core`, `homeroom-cli`, `homeroom-app`, `homeroom_app_lib` |
| App ID, Kotlin package and folder, JNI function names, ProGuard rule | `io.github.feinekatze.schoolapp` | `io.github.feinekatze.homeroom` |
| Android theme | `Theme.school_app` | `Theme.homeroom` |
| Network: ALPNs, signing labels | `schoolsync...` | `homeroom...` |
| mDNS, certificate name | `_schoolsync._udp`, `schoolsync.local` | `_homeroom._udp`, `homeroom.local` |
| Keystore entry | `dev.schoolsync.identity` | `io.github.feinekatze.homeroom` |
| CLI data folder | `schoolapp` | `homeroom` |
| Environment variables | `SCHOOLSYNC_*`, `SCHOOLAPP_*` | `HOMEROOM_*` |
| Scripts, CI, `cloud-lab`, living docs, README | old names | new names |
| Version | 0.1.0 | 0.2.0 |

`scripts/rename.sh` changes only the visible name; say so in it, or delete it.

Nothing stays compatible: uninstall the old app on the phone, pair again, enter WebUntis
again. The old data folder on the PC can be deleted.

**Checks:** Rust tests and clippy, generated bindings, UI lint, tests and build, a search
that finds no old name, `scripts/build-all.sh`, `scripts/ui-test.sh`,
`scripts/phone-test.sh`.

## To decide

1. App ID `io.github.feinekatze.homeroom`, and is "Homeroom" the final name?
2. Remove `legacy-ui/` and `docs/prototype/` from `v2`? They stay on `main`. Otherwise they
   keep the old names (`legacy-ui/` is frozen).
3. Records of past work (`docs/testing/`, old plans): leave them as written (suggested).
