# Sync prototype: summary (2026-12-12)

The question was whether paired devices can sync directly, with no server, on a
LAN and over Tailscale. **They can**: Linux desktop and an Android phone synced
in all three scenarios, and Windows was later confirmed working too.

## Tests on real devices (Linux desktop + Android phone)

| Scenario | Result |
|---|---|
| 1. Same Wi-Fi, LAN discovery | Passed |
| 2. Offline edits on both, then reconnect | Passed (merged) |
| 3. Phone on mobile data, Tailscale fallback | Passed, but showed disconnected for a while first |

After scenario 3, reconnecting was made faster (commit `cb48624`), and the
result was reported as good. The new switch-over time was not measured.

### Network note from the Windows test

The laptop was on the router and the phone on a hotspot shared by the PC, which
is wired to that router. They did not connect until the laptop joined the
hotspot too. A hotspot is normally its own network behind NAT, so mDNS does not
cross it. This is not an app fault, but school and home networks can be split
the same way. Tailscale, or adding the laptop's address by hand on the phone,
should get across it (neither was tried in that setup).

### Later checks

- **Three devices** synced. An automated test now also covers changes passing
  through a middle device.
- **Tailscale on only some devices:** the phone first could not reach the PC,
  because it had never received the PC's tailnet address: addresses were only
  exchanged when connecting. Reconnecting on the LAN with Tailscale on fixed it.
  Addresses are now also sent when they change, and pairing again keeps known
  tailnet addresses. Confirmed working on the three real devices.

## Automated tests (`cargo test`, 27 passing)

**Unit (17)**
- Pairing: correct secret; wrong secret; forged proof; proof bound to the
  certificates; code round trip; damaged codes.
- Merge: tasks from two unrelated documents; concurrent offline edits;
  same-field conflict converges; delete beats edit; save and load.
- Addresses: pairing again keeps tailnet and typed addresses; tailnet ranges; manual address parsing; `tailscale status`
  parsing, including logged out.

**Integration (10)**, real nodes in one process with separate data directories:
- LAN discovery, pairing, live add, toggle and delete, events.
- Known address with mDNS off; LAN-only mode does not dial it.
- Auto mode falls back after the startup delay.
- Auto mode redials at once after a dropped connection.
- Offline edits merge after restart.
- A change to a device's details reaches a connected peer.
- A change from a second process on the same data directory is synced.
- TLS rejects unpaired and unexpected certificates, and removed peers.
- A pairing code works once; five wrong guesses kill it.

Also checked by hand with two CLI instances, and the frontend logic against a
mocked backend.

## Not tested

- **Windows:** confirmed working on a laptop; the three scenarios were not run
  one by one there.
- **GitHub Actions:** linted, never run.
- **Large documents** or long histories.
- **Android versions** other than the one phone; whether it ran Android 17,
  with the local network permission, is not recorded.
- **`tailscale status` discovery** against a real tailnet: scenario 3 does not
  show whether it or the stored addresses made the connection.

## Carry over to the real app

- `core/` as it is: identity, pairing, pinned mTLS over QUIC, `PeerLocator`,
  Automerge sync. No UI dependencies.
- Root-level keys per record (`task:<id>`, later `event:<id>`). A shared
  container created separately on two devices would hide one side's data.

## Decide before building on it

| Topic | Now | Why it matters |
|---|---|---|
| Schema versions | None in the document; only `/1` in the protocol name | Old and new app versions will sync with each other. Cheapest to add first. |
| Calendar data | Due date is a free-form string | Events need time zones and recurrence rules. |
| Conflicts | One value wins silently; delete beats edit | Users may want to see or undo this. |
| Background sync | Foreground only on Android | Reminders and freshness may need a background service. |
| Storage | Key and data unencrypted; whole document rewritten on each change | Matters for school data and as it grows. |
| History | Only grows | Needs a compaction plan eventually. |
| Unpairing | One-sided | A lost device must be removed on every other device. |
| Pairing on phone | Paste the code | A QR scanner would be much easier. |

## Dependencies to watch

- `socket2` is pinned to 0.6.5: 0.6.6 fails to build for Windows (GNU).
- TLS uses `ring` for easy cross-compiling. rustls marks it deprecated because
  it lacks post-quantum key exchange; the alternative is `aws-lc-rs`.
