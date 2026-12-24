# Cloud integration

Part of the [roadmap](../roadmap.md), under "Need to look at". Research only;
nothing is decided or built. Written 2026-12-15.

## What it would be for

Today devices sync directly (QUIC, LAN or Tailscale; see "How it works" in the
[README](../../README.md)), so two devices must be online at the same time and
reach each other. A cloud copy would let a phone get the PC's changes later, from
anywhere, without a Tailscale network, and could be the way for **friends** (the
roadmap's "maybe published" case) who will not set up Tailscale. It must stay
**optional**; the app keeps working with no account and no server.

## What the data looks like (why this is easier than it sounds)

- One Automerge document, about 26 KiB after a year and 126 KiB after five years of
  heavy use (README, "Large documents"). It only grows (full history).
- Automerge merges any two copies of the document in any order, so **no server needs
  to understand the data or resolve conflicts**. A dumb store for encrypted blobs is
  enough. This is the usual local-first pattern (file sync as a transport; see
  [Local, first, forever](https://tonsky.me/blog/crdt-filesync/) and
  [crdt-over-fs](https://github.com/3timeslazy/crdt-over-fs), which does this with
  Automerge and Dropbox-like remote files).
- The file at rest is already encrypted, but with a **per-device** key. A cloud copy
  needs a key **all** devices share (see "Keys").

## Ways to do it

| | A. A folder the user syncs themselves | B. One cloud's API (Google Drive, Dropbox, OneDrive) | C. WebDAV (Nextcloud and others) | D. A small own relay server |
|---|---|---|---|---|
| How | The user picks a folder; any sync tool (Syncthing, Nextcloud client, Dropbox, Google Drive for desktop) carries it. | The app logs in with OAuth and keeps files in the app's private folder. | The user gives a URL and an app password. | A tiny HTTP service stores encrypted blobs, self-hosted or ours. |
| New code | Least: read and write files. | OAuth in Rust on desktop and Android, one API client per cloud. | A WebDAV client, simple and standard. | Server plus client, and someone must run it. |
| Android | A shared folder needs Android's storage access framework (harder); Syncthing-style apps exist. | Fine (system browser for login). | Fine. | Fine. |
| Accounts / cost | None. | Each user needs that cloud account; **we** need a registered OAuth app. | The user needs a server. | Hosting and abuse handling. |
| Fits "no server, no account"? | Yes | Partly (their account, our app registration) | Yes, if they own the server | No, unless self-hosted and optional |

Notes on B, from searches (secondhand, **verify in the providers' own docs**):

- **Google Drive:** the hidden `appDataFolder` space holds app files the user does
  not see; its scope (`drive.appdata`) should be one of the low-risk ones, which
  would avoid the heavy security review. But an OAuth app that stays in "Testing"
  mode has refresh tokens that expire after **7 days** and a small test-user list;
  an app for friends has to go through Google's publishing and verification
  process. The search did not settle which verification applies to this scope.
- **Dropbox** (app folder access) and **OneDrive** (the app's own folder via
  Microsoft Graph) work the same way in principle; I found nothing specific about
  their limits. Both need an app registration.
- Every extra provider is separate code, testing, and a registration someone must
  keep alive. Starting with one is already a lot.

## How sync over files would work

Each device writes **only its own file** and reads everyone else's, so two devices
never write the same file and the cloud never has to resolve a conflict:

1. Device writes `<device-id>.snap`: its whole document, saved and encrypted with the
   shared key (later maybe incremental files, to save bandwidth).
2. On start, on change (after a short delay) and every few minutes, it lists the
   folder, downloads files that changed (by timestamp or ETag), decrypts and merges
   them into its document, and uploads its own file if it changed.
3. A revoked device's file is deleted by whoever sees the revocation.

Needs: a poll interval, a change check that does not download everything, rate-limit
handling, and the same "merge, then show" path the direct sync uses. When the app is
closed nothing happens, unless the background work in
[background-and-notifications.md](background-and-notifications.md) exists.

## Keys and safety

- **Shared sync key:** random, made on the first device, given to others **during
  pairing** (a new field sent over the already authenticated connection), or by a
  separate "join the cloud" code (location + key) for devices that never meet.
- Everything in the cloud is encrypted (ChaCha20-Poly1305, like the file at rest);
  the provider sees only device IDs (file names), sizes and times. Use a random file
  name instead of the device ID if that matters.
- **Revocation is weaker in the cloud:** a revoked device still holds the key and can
  read what it can still download. Rotating the key (re-encrypting for the others)
  fixes it but needs every device to get the new key. Same known limit as the README
  lists for lost devices.
- Pairing, the keystore and the format version are touched, so **all devices would
  have to update together** (the data format version goes up from 11).
- The cloud login token (OAuth) goes in the OS keystore, like the WebUntis password.

## Decided (2026-12-16)

- **Way first: a synced folder** (the user picks a folder; Syncthing, Nextcloud,
  Dropbox and so on carry it). Prototype with a local folder first. Other ways stay
  possible later.
- **Alongside direct sync**, both feed the same document.
- **Priority:** after WebUntis, ICS import and reminders.
- **Still open:** the shared key and how revocation works with it ("not sure yet";
  decide after the prototype shows how it feels).

The list below is what was open before.

**Decided (2026-12-24):** cloud sync is mainly for **friends**, and waits for later. Going
by the research below, that points to the app talking to a cloud itself rather than to a
synced folder, which would replace "folder first"; which cloud is open.

## Prototype (built 2026-12-24, [../../cloud-lab](../../cloud-lab/))

A local folder as the "cloud", one encrypted file per device. Its tests show:

- Devices that are never on together converge; deletions stay deleted although an old
  file still has the entry.
- Half-written files, old versions, conflict copies and lost files do no harm.
- Nothing is written when nothing changed.
- **Revocation needs a new key.** With the old key a revoked device can still read, and
  what it writes is merged. After a new key it can do neither. A device that has not got
  the new key yet waits and loses nothing.
- Sizes are small: 1000 similar tasks are 18 KB (real text compresses less).

Not tried: a real sync tool between real devices, Android, handing over the key.

Proposed answer to the open question: revoking a device makes a new key, handed to the
others over the direct connection (not in the cloud). Not decided.

## Research (2026-12-24, from web searches: check before building on it)

A synced folder is easy on a PC and awkward on Android:

- Google Drive does not show up in Android's folder picker (forum answers, not Google),
  and there is no official Drive client for Linux.
- Nextcloud's own documentation says its Android app has no full two-way sync.
- The official Syncthing app for Android is discontinued. The community fork
  (Syncthing-Fork) is maintained, but changed hands in November 2025.
- FolderSync (third party) does keep a phone folder in sync with many clouds.

So on a phone the folder way needs one more app: fine for the owner, too much for
friends. For them the app would have to talk to a cloud itself:

- **Dropbox, app folder:** sees only its own folder. After 50 users, production approval
  must be applied for within two weeks, or no more can join.
- **Google Drive, `drive.appdata`:** a non-sensitive scope (basic verification). While
  the OAuth app is in "Testing", logins expire after 7 days (forum posts).
- **WebDAV:** simple, but the user needs a server or a Nextcloud.

The prototype's files would be the same over any of these.

Sources: [Syncthing-Fork releases](https://github.com/researchxxl/syncthing-android/releases),
[Syncthing forum](https://forum.syncthing.net/t/does-anyone-know-why-syncthing-fork-is-no-longer-available-on-github/25661),
[official app, archived](https://github.com/syncthing/syncthing-android),
[Nextcloud manual](https://docs.nextcloud.com/server/stable/user_manual/en/files/desktop_mobile_sync.html),
[Nextcloud folder picking](https://github.com/nextcloud/android/issues/303),
[Drive scopes](https://developers.google.com/workspace/drive/api/guides/api-specific-auth),
[7-day expiry](https://forum.rclone.org/t/7-day-reconnect-of-google-drive-oauth/50148),
[Dropbox developer guide](https://www.dropbox.com/developers/reference/developer-guide).

## Decisions needed

1. Which first: A (folder, cheapest, power users), C (WebDAV), or one of B?
   For friends who are not technical, B is the only one that needs nothing from them
   but a click; it also needs the app registered and verified.
2. Is a **custom relay** (D) worth it at all, or does it contradict the project's idea?
3. Is "all devices share one key" acceptable, and how should revocation work with it?
4. Does the cloud replace direct sync or sit next to it (both feed the same
   document; the direct path stays faster on a LAN)?

## Steps (once decided)

1. A prototype in a separate folder like `untis-lab/`: encrypt the existing document,
   write per-device files, merge on read, with two devices and a local folder as the
   "cloud". No network code. Proves the merge and the key handling.
2. Core: a `Store` trait (list, get, put, delete) with a folder implementation, a
   sync loop on top, tests with simulated races and with revocation.
3. Key sharing in pairing (format version up, tests), the "join code".
4. One real backend (the one chosen above), with the login in the system browser.
5. Settings (same on phone and PC): turn on, which cloud, status, "sync now", log in
   debug log; Devices shows cloud-only devices.
6. Test on real devices; document the limits.
