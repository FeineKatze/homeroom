# Disclaimer
The whole Project is made with Anthropics Claude Code. The original idea and design is my own. No decision was made by only the AI.

# Homeroom

A school app with no server and no account: paired devices sync directly, over the LAN
or Tailscale. Tasks, events, notes and a calendar with `.ics` import, reminders, and an
optional WebUntis timetable, on Linux, Windows and Android.

## Install

Download from the repository's **Releases** page, the same version for all your devices.

- **Android** (64-bit ARM): open `homeroom.apk` on the phone and allow installing from that
  source. Allow notifications and the local network when asked.
- **Linux:** the `.AppImage` (make it executable and start it) or the `.deb`.
- **Windows:** the installer. It is not signed, so choose *More info → Run anyway*; allow
  the app on private networks. Windows has not been tried on a real machine yet.

**Pair two devices:** put them on the same Wi-Fi (or Tailscale). Open *Devices* on both,
show the code on one and enter or scan it on the other.

**Updating:** install the new version over the old one; your data stays. There are no
automatic updates. Update all paired devices, as a newer data format cannot be edited by
an older app.

WebUntis is off until you enter your own school and login in Settings.

---

What it does and what is next: [docs/roadmap.md](docs/roadmap.md). Testing on real
devices: [docs/testing-homeroom.md](docs/testing-homeroom.md). Design:
[docs/ui-design.md](docs/ui-design.md). It began as a sync prototype
([docs/prototype/](docs/prototype/)).

| Directory | What it is |
|---|---|
| `core/` | All logic: identity, pairing, discovery, transport, sync, storage, reminders, imports, WebUntis. No UI dependencies. |
| `cli/` | `homeroom-cli`, a headless front end for testing. |
| `app/` | The Tauri 2 shell (desktop + Android), with the app's own Kotlin code. |
| `ui/` | The frontend (Svelte, TypeScript). |
| `legacy-ui/` | The first, plain HTML/TypeScript frontend. Frozen. |
| `cloud-lab/`, `untis-lab/` | Experiments apart from the app: folder sync, the WebUntis API. |

## Quick start: two instances on one machine

```sh
cargo build
alias a='target/debug/homeroom-cli --data-dir /tmp/ss-a --loopback'
alias b='target/debug/homeroom-cli --data-dir /tmp/ss-b --loopback'

a --port 47601 init --name alpha
b --port 47602 init --name beta

a pair-code                 # terminal 1: prints a code and waits
b pair SS1...               # terminal 2

a run                       # terminal 1
b run                       # terminal 2
a add-task "Read chapter 3" --due 2027-01-15    # terminal 3
b list
```

`--loopback` lets mDNS and pairing codes use 127.0.0.1, so this works even
without a network.

### CLI

| Command | |
|---|---|
| `init [--name N]` | Create the identity (also happens implicitly). |
| `pair-code` | Show a one-time code and wait. Also works while `run` is active. |
| `pair <code>` | Join using another device's code. |
| `import <file.ics>` | Add a calendar file's events and to-dos (`--dry-run` to look first). |
| `peers` | Paired devices, their addresses and last sync. |
| `add-task <title> [--due D] [--tz Z] [--repeat R]`, `done <id> [--date D] [--undo]` | Tasks. `--date` picks the occurrence of a repeating one. |
| `except <id> <date> --cancel\|--restore\|--start D\|--end D\|--title T` | Change one date of a series. |
| `add-event <title> --start D [--end D] [--tz Z] [--repeat R]` | Calendar events. |
| `list`, `delete <id>` | Both. All of these work while `run` is active; it picks the change up. |
| `add-address <peer> <host[:port]>`, `remove-peer <peer>` | An ID prefix is enough. |
| `probe-tailscale <peer>` | Try reaching a running peer using only `tailscale status`, ignoring stored addresses. |
| `revoke <peer>` | Shut a lost device out of every paired device, permanently. |
| `run` | Sync until Ctrl-C, logging events. `RUST_LOG=schoolsync_core=debug` for more. |

Flags: `--data-dir`, `--port` and `--discovery {lan,auto,known}` (both saved in
the data directory), `--no-mdns` (simulate blocked mDNS), `--loopback`.

## How it works

- **Identity.** On first run each device creates a keypair and self-signed
  certificate. The device ID is a short hash of the public key. The CLI and app
  keep the private key in the OS keystore (Secret Service on Linux, Credential
  Manager on Windows, Keystore on Android), moving an existing key file there.
  Without a keystore it stays in `key.der`; `init` and the debug log say which.
  Once it has moved, the keystore must be unlocked for the device to start.
  `SCHOOLSYNC_KEYSTORE=file` keeps a key file from being moved.
- **Pairing.** The code holds the device's addresses, its certificate
  fingerprint and a random secret. The joiner pins that fingerprint, and both
  sides prove they know the secret with an HMAC over both fingerprints and fresh
  nonces. Codes work once, expire after 5 minutes, and die after 5 wrong
  guesses.
- **Revocation.** *Revoke* writes a signed entry into the shared document.
  Each device that receives it forgets the revoked peer and refuses it during
  the TLS handshake. It spreads only as devices sync, and any paired device can
  revoke any other. A revoked device keeps the data it already had. It is told
  once, with the signed entry and nothing else, when a device that was paired
  with it can reach it.
- **Transport.** QUIC on UDP port **47600** by default, TLS 1.3 with mutual
  authentication against pinned fingerprints. Unpaired certificates are refused
  during the handshake. (While a pairing code is active, unknown certificates
  may connect, but only to the pairing protocol.)
- **Discovery.** Implementations of the `PeerLocator` trait:
  - mDNS, service `_schoolsync._udp`.
  - Known addresses: tailnet addresses (100.64.0.0/10, fd7a:115c:a1e0::/48)
    the peer reported on an earlier connection, plus ones you typed in. This is
    plain IP dialing and does not need Tailscale.
  - `tailscale status --json`, desktop only, if the CLI exists. A node is
    recognised by IP or name; if neither fits, every online node is tried.
- **Discovery mode.** *LAN only*: mDNS only. *Auto* (default): known addresses
  too, if a peer is still unconnected 5 s after startup, or at once after a
  connection drops (LAN addresses are tried slightly first). *Always try known
  addresses*: both immediately.
- **Data.** Records are root keys (`task:<id>`, `event:<id>`, notes, color presets,
  import groups). Times are a UTC instant plus an IANA zone, with an all-day flag for
  plain dates. The data format has a version; an older build does not edit newer data.
- **Recurrence.** A series is one record with an RRULE (daily at most). It is
  expanded when shown, in wall-clock time. A change to one date is its own
  record, `except:<id>:<date>`, and so is ticking off one date of a task,
  `done:<id>:<date>`. Monthly on the 31st skips shorter months, as RFC 5545 says.
- **At rest.** The document file is encrypted (ChaCha20-Poly1305) with a random
  per-device key kept in the OS keystore. With a locked keystore the app does not
  start, and leaves the data alone. Without any keystore the key is a file next
  to the data, and the app warns that this protects little.
- **Sync.** One Automerge document. Each connection runs Automerge's sync
  protocol, and later changes are pushed live.

## Building

`scripts/build-all.sh` builds Linux, Windows and the Android APK into `out/`
(or name one: `scripts/build-all.sh android`). With `UI=legacy` the app files are
named `homeroom-legacy*`; they share their data with the new app, and on Android
replace it when installed, once the tools below are
installed. See `docs/prototype/testing-walkthrough.md` for testing on real devices.

### Working on the UI

No Rust or device is needed for design work: in a plain browser the UI runs
against fake data.

```sh
cd ui && npm install
npm run dev            # http://localhost:1420, with hot reload
```

Type `mock.help()` in the browser console to fire live events and error cases.
`?backend=mock` or `?backend=real` overrides the choice, as does `VITE_BACKEND`;
`npm run dev:mock` sets it, for example to use fake data inside Tauri:
`cd app && npm run tauri dev -- --config '{"build":{"beforeDevCommand":"npm --prefix ../ui run dev:mock"}}'`.

`npm run lint`, `npm test` and `npm run build` check the UI. It reaches the
backend only through `ui/src/api` ([docs/ui-api.md](docs/ui-api.md)) and the
platform through `ui/src/platform`. See also
[docs/ui-port-notes.md](docs/ui-port-notes.md).

### Linux (Arch)

```sh
sudo pacman -S --needed rust nodejs npm base-devel webkit2gtk-4.1 \
    openssl libappindicator-gtk3 librsvg

cargo build --release          # CLI: target/release/homeroom-cli
cargo test                     # core and CLI

cd app
npm install && npm install --prefix ../ui
npm run tauri dev              # run with hot reload
npm run tauri build -- --no-bundle   # target/release/homeroom
```

`scripts/pc-dev.sh` does the same and can run beside `scripts/android-dev.sh`, so
that a change shows on the computer and the phone at once.

A second app instance on the same machine:
`SCHOOLAPP_DATA_DIR=/tmp/ss-app2 SCHOOLAPP_PORT=47700 target/release/homeroom`

If you run a firewall, allow UDP 47600 (sync) and UDP 5353 (mDNS), e.g.
`sudo ufw allow 47600/udp && sudo ufw allow 5353/udp`.

### Windows (cross-compiled from Linux)

Arch's `rust` package has no Windows standard library, so use rustup
(`sudo pacman -S rustup` replaces `rust`):

```sh
sudo pacman -S --needed rustup mingw-w64-gcc
rustup default stable
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc

cargo build --release --target x86_64-pc-windows-gnu -p school-cli

cd app && npm install && npm install --prefix ../ui
npm run tauri build -- --target x86_64-pc-windows-gnu --no-bundle
```

Output is in `target/x86_64-pc-windows-gnu/release/`. Copy
`homeroom.exe` **and `WebView2Loader.dll`** to the Windows machine
(Windows 10/11 already has the WebView2 runtime). Allow the app through the
Windows firewall when asked, on private networks.

For an installer, build natively on Windows (MSVC build tools, Rust, Node):
`npm run tauri build -- --bundles nsis`. The CI workflow does this.

### Android

1. Toolchain:
   ```sh
   sudo pacman -S --needed rustup jdk17-openjdk
   rustup default stable
   rustup target add aarch64-linux-android armv7-linux-androideabi \
       i686-linux-android x86_64-linux-android
   ```
2. In Android Studio → SDK Manager, install **Android SDK Platform 37**,
   **NDK (Side by side)**, **SDK Command-line Tools** and **Platform-Tools**.
3. Environment (adjust to your SDK location and NDK version):
   ```sh
   export JAVA_HOME=/usr/lib/jvm/java-17-openjdk
   export ANDROID_HOME="$HOME/Android/Sdk"
   export NDK_HOME="$ANDROID_HOME/ndk/$(ls "$ANDROID_HOME/ndk" | tail -1)"
   ```
4. Build and install:
   ```sh
   cd app && npm install && npm install --prefix ../ui
   npm run tauri android build -- --debug --apk --target aarch64
   adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
   ```
   Or, with a phone connected over USB: `npm run tauri android dev`.

**Signing and the release APK:** [docs/android-release.md](docs/android-release.md).

Android specifics, in `app/src-tauri/gen/android/`:
- `MainActivity.kt` holds a `WifiManager.MulticastLock` while in the foreground.
- On Android 17+ the app asks for the local network permission. If you deny it,
  LAN sync cannot work. After granting it for the first time, restart the app if
  the peer does not appear.
- Sync runs while the app is open; with "Sync in the background" also when it is
  closed (a foreground service).

### CI

`.github/workflows/build.yml` builds Linux, Windows and Android artifacts.
`release.yml` runs on `v*` tags and makes a **draft** release with the Linux and Windows
files. The APK is signed on the owner's computer (`scripts/build-all.sh android`) and added
to the draft by hand before publishing. The tag must be `v` plus the version in
`app/src-tauri/tauri.conf.json`.

## Network scenarios

Use two real devices. The app's debug log and Devices panel show what happens;
on the CLI, use `run`.

**Pairing (once).** On device A press *Pair: show code*; on B press *Pair:
enter code*. On Android, tap *Scan QR code* and point it at A's screen.
Everywhere else, or if the camera is not available, paste the code.

### 1. Same Wi-Fi, LAN discovery

1. Put both devices on the same Wi-Fi and set Discovery to **LAN only**, so
   nothing else can be what connects them.
2. Pair, and keep both apps open.
3. Expect within a few seconds: *online via LAN (192.168.x.x:47600)*.
4. Add, tick and delete tasks on each side. Each change should appear on the
   other almost immediately.
5. Close one app. The other should show *offline* within about 6 s. Reopen it;
   it should reconnect by itself.

If it never connects: check the firewall, and that the Wi-Fi does not isolate
clients (guest and school networks often do).

### 2. mDNS blocked or different networks, Tailscale fallback

1. Install Tailscale on both devices and sign in to the same tailnet.
2. Pair them, or let paired devices connect on a LAN, while Tailscale is running
   on both, so each stores the other's `tailnet:` address. Switching Tailscale on
   during a connection is enough; the address arrives within a few seconds. Check
   under *Addresses* in the Devices panel before going on.
3. Set Discovery to **Auto** on both.
4. Separate them: turn off Wi-Fi on the phone so it uses mobile data, with
   Tailscale still on.
5. Expect after about 7 s: *online via Tailnet (100.x.y.z:47600)*. Edit tasks
   on both sides and check they sync.
6. Repeat with **LAN only**: they should stay offline.
7. If no tailnet address was stored, type the other device's Tailscale IP or
   MagicDNS name under *Addresses → Add address*. It then shows as *Manual* (or
   *Tailnet* on the receiving side).

Without a second network, you can simulate blocked mDNS with the CLI:
`homeroom-cli --no-mdns --discovery auto run` on both, plus `add-address`.

### 3. Offline edits, then reconnect

1. Pair, let them sync, and add two tasks, "X" and "Y".
2. Close the app on both devices (or turn off networking on one).
3. On A: tick X and add "from A". On B: delete Y and add "from B".
4. Reconnect.
5. Both should show: X ticked, "from A", "from B", and no Y.

If both sides change the same field of the same task, one value wins and both
devices agree on which. Deleting a task wins over editing it.

## Automated tests

`scripts/build-all.sh test` runs the Rust tests and the UI's lint and tests (which use a
stand-in backend, `ui/src/api/mock/`). `cargo test` runs unit tests (pairing handshake, merge behaviour, address
parsing) and integration tests that start real nodes with separate data
directories and ports: LAN discovery, known address with mDNS disabled, auto
fallback, offline merge across restarts, and TLS rejection of unpaired or
unexpected certificates. The mDNS tests need multicast to work on the machine.

## Large documents

Synthetic school data: per year 600 tasks, 200 appointments, 30 weekly lessons
with exceptions and 3 daily habits ticked off. Measured on the Linux PC in a
release build; a phone will be slower and has not been measured.

| Years | Tasks | Events | File | Save | Load | List | One edit | First sync | Largest message |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 603 | 230 | 26 KiB | 2ms | 9ms | 28ms | 2ms | 32 KiB | 29 KiB |
| 3 | 1809 | 690 | 75 KiB | 6ms | 28ms | 86ms | 7ms | 95 KiB | 85 KiB |
| 5 | 3015 | 1150 | 126 KiB | 8ms | 33ms | 121ms | 10ms | 159 KiB | 143 KiB |

"List" is working out what to show, which happens on every refresh. The frame
limit for a message is 16 MiB. Real titles compress less well than these, and
edits from several devices add history. To repeat the measurement:

```sh
cargo test --release -p schoolsync-core large -- --ignored --nocapture
```

## Licence

[MIT](LICENSE).

## Changing the name

`scripts/rename.sh "New Name"` changes the display name and program names. The
app ID (`io.github.feinekatze.schoolapp`) does not contain the name, so data and
pairings survive a rename. Internal names in `core/` still say `schoolsync`.

## Known limits

- "Erase all data" does not reach what another device made and had not synced yet.
- Unpairing is one-sided: the other device keeps the entry and gets refused.
  Use *Revoke* for a lost or stolen device.
- There is no owner device. A stolen device that has not been revoked yet can
  revoke your others.
- Anyone who sees a pairing code can use it first, within its 5 minutes.
- mDNS announces the device ID and certificate fingerprint to the local network.
- Only the document is encrypted. Settings, paired devices and their addresses
  are plain files.
- The document keeps its full history, so it only grows.
- QR scanning is Android only, and only desktop shows a QR code, so two phones
  pair by pasting.
- `socket2` is held at 0.6.5 in `Cargo.lock`: 0.6.6 does not compile for
  `x86_64-pc-windows-gnu`.
