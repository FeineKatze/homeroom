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

## Since the first device tests (not yet tried on real devices)

- Schema version (now 3) in the document and handshake.
- Device revocation: signed entries, refused at the TLS layer.
- Private key in the OS keystore, migrating existing key files.
- `tailscale status` discovery works without stored addresses.
- Tasks and events with UTC instant, IANA zone and optional RRULE.

## Automated tests (`cargo test`, 47 passing)

**Unit (32):** pairing handshake and codes; merging of tasks and events; schema
versions and read-only newer data; revocation signatures; key storage,
migration and locked keystores (against a fake store); times, zones and RRULE
syntax; address and Tailscale parsing.

**Integration (15):** real nodes with separate data directories: LAN discovery
and live sync; known addresses; auto fallback at startup and after a drop;
offline merge across restarts; changes through a middle device; newer peers not
synced; revocation, including through a third device; discovery from a stand-in
`tailscale status` alone; TLS rejection; single-use pairing codes.

## Not tested

- Everything in the section above, on real devices. In particular the **real
  keystores** on Linux, Windows and Android, and `probe-tailscale` against a real
  tailnet.
- **Windows:** confirmed working on a laptop; the three scenarios were not run
  one by one there.
- **GitHub Actions:** linted, never run.
- **Large documents** or long histories.

## Carry over to the real app

- `core/` as it is: identity, pairing, pinned mTLS over QUIC, `PeerLocator`,
  Automerge sync, revocation, time model. No UI dependencies.
- Root-level keys per record (`task:<id>`, `event:<id>`). A shared container
  created separately on two devices would hide one side's data.

## Decide before building on it

| Topic | Now | Why it matters |
|---|---|---|
| Who may revoke | Any paired device, permanently | A stolen device not yet revoked can revoke yours. An owner key or recovery phrase would fix it. |
| Recurrence | RRULE stored, not expanded; "done" applies to the whole series | Reminders and a calendar view need occurrences and exceptions. |
| Conflicts | One value wins silently; delete beats edit | Users may want to see or undo this. |
| Background sync | Foreground only on Android | Reminders and freshness may need a background service. |
| Storage | Data unencrypted; whole document rewritten on each change | Matters for school data and as it grows. |
| History | Only grows | Needs a compaction plan eventually. |
| Pairing on phone | Paste the code | A QR scanner would be much easier. |

## Dependencies to watch

- `socket2` is pinned to 0.6.5: 0.6.6 fails to build for Windows (GNU).
- TLS uses `ring` for easy cross-compiling. rustls marks it deprecated because
  it lacks post-quantum key exchange; the alternative is `aws-lc-rs`.
