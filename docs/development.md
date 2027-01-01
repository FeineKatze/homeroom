# Development

Building the app is described in the wiki:
[Building](https://github.com/FeineKatze/homeroom/wiki/Building). What is done and what is
next: [roadmap.md](roadmap.md). Design: [ui-design.md](ui-design.md). See also
[how-it-works.md](how-it-works.md) and [testing.md](testing.md).

## Folders

| Folder | What it is |
|---|---|
| `core/` | All logic: identity, pairing, discovery, transport, sync, storage, reminders, imports, WebUntis. No UI dependencies. |
| `cli/` | `homeroom-cli`, a headless front end, for testing and as a [hub](https://github.com/FeineKatze/homeroom/wiki/Hub). |
| `app/` | The Tauri 2 shell (desktop + Android), with the app's own Kotlin code. |
| `ui/` | The frontend (Svelte, TypeScript). |
| `wiki/` | The pages of the GitHub wiki. |
| `cloud-lab/`, `untis-lab/`, `iroh-lab/` | Experiments apart from the app: folder sync, the WebUntis API, internet sync. |

## The wiki

Its pages are the files in `wiki/`. A push to `main` that changes them publishes them
(`.github/workflows/wiki.yml`). Edit them here: changes made on the website are
overwritten. A page about something not released yet should say which version has it.

## Working on the interface

No Rust or device is needed for design work: in a plain browser the UI runs against fake
data.

```sh
cd ui && npm install
npm run dev            # http://localhost:1420, with hot reload
```

Type `mock.help()` in the browser console to fire live events and error cases.
`?backend=mock` or `?backend=real` overrides the choice, as does `VITE_BACKEND`;
`npm run dev:mock` sets it, for example to use fake data inside Tauri:
`cd app && npm run tauri dev -- --config '{"build":{"beforeDevCommand":"npm --prefix ../ui run dev:mock"}}'`.

`npm run lint`, `npm test` and `npm run build` check the UI. It reaches the backend only
through `ui/src/api` ([ui-api.md](ui-api.md)) and the platform through `ui/src/platform`.

## Running the app while working

```sh
cd app
npm install && npm install --prefix ../ui
npm run tauri dev              # run with hot reload
```

`scripts/pc-dev.sh` does the same and can run beside `scripts/android-dev.sh`, so that a
change shows on the computer and the phone at once.

A second app instance on the same machine:
`HOMEROOM_DATA_DIR=/tmp/hr-app2 HOMEROOM_PORT=47700 target/release/homeroom`

## Android specifics

In `app/src-tauri/gen/android/`:

- `MainActivity.kt` holds a `WifiManager.MulticastLock` while in the foreground.
- On Android 17+ the app asks for the local network permission. If you deny it, LAN sync
  cannot work. After granting it for the first time, restart the app if the peer does not
  appear.
- Sync runs while the app is open; with "Sync in the background" also when it is closed
  (a foreground service).

Signing and the release APK: [android-release.md](android-release.md).

## CI

`.github/workflows/build.yml` tests and builds for Linux, Windows and Android. It does
not run on a push: it runs each night at 00:07 (Berlin) if `main` has something new, on
pull requests, and on demand:

```sh
git push && gh workflow run build.yml
```

GitHub switches the schedule off after 60 days without activity; re-enable it under
*Actions*. `release.yml`
runs on `v*` tags and makes a **draft** release with all files; the APK is signed after the
owner's approval. The tag must be `v` plus the version in `app/src-tauri/tauri.conf.json`.

## Dependencies held back

`socket2` is held at 0.6.5 in `Cargo.lock`: 0.6.6 does not compile for
`x86_64-pc-windows-gnu`.
