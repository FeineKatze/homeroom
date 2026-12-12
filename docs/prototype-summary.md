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

## Built since the first device tests

| Area | What |
|---|---|
| Versions | Schema version (now 3) in the document and handshake |
| Revocation | Signed entries, refused at the TLS layer, spread through other devices |
| Keys | Private key in the OS keystore; existing key files are migrated |
| Discovery | `tailscale status` works without stored addresses; `probe-tailscale` |
| Data | Tasks and events with UTC instant, IANA zone, optional RRULE |
| QR | Scanning on Android with `jsQR`; pasting still works; desktop shows the code |
| UI | Events section, optional task date, HH/MM boxes on desktop, system date format, two-line lists, pairing errors beside the button |
| Log | A repeatedly rejected connection is reported once per ten minutes |
| Tools | `scripts/build-all.sh` for Linux, Windows and Android |

## Checked on real devices (PC, Android phone, Windows laptop)

| Check | Result |
|---|---|
| Upgrade keeps identity and pairings | Passed |
| Key in the OS keystore | Passed on all three |
| Camera in the Android web view, including permission denied | Passed |
| Tasks and events sync; time zone change | Passed |
| LAN, offline merge, hand-over through a middle device | Passed |
| Tailscale fallback (about 10 s) and `probe-tailscale` | Passed |
| Revocation, including through the PC, and re-adding the laptop | Passed |
| QR scan, cancel, pasting | Passed |
| Laptop shows a code, phone scans it | Scanned; pairing timed out because the devices were on different networks |
| Optional dates, time entry, two-line lists, clearing on cancel, pairing error | Passed |
| Date format | Windows passed (day/month/year) |

## Still to check

- **Restarting** each device with the key in the keystore (walkthrough part 4).
- **Linux date format** after setting `LC_TIME` to `de_DE.UTF-8`.
- **Android date format:** it follows the phone's language, which showed
  month/day/year. Not tried with a German setting.
- **Latest change:** HH/MM limits and scrolling to the camera (commit `a055688`).
- **Scanning an unrelated QR code** (tested only with a generated one).
- **One log line per rejected device** after a revocation.
- **Windows:** the first three network scenarios were never run one by one.
- **GitHub Actions:** linted, never run.
- **Large documents** or long histories.

## Automated tests (`cargo test --workspace`, 49 passing)

**Core unit (33):** pairing handshake and codes; merging of tasks and events;
schema versions and read-only newer data; revocation signatures; key storage,
migration and locked keystores (against a fake store); times, zones and RRULE
syntax; address and Tailscale parsing; holding back repeated log lines.

**Integration (15):** real nodes with separate data directories: LAN discovery
and live sync; known addresses; auto fallback at startup and after a drop;
offline merge across restarts; changes through a middle device; newer peers not
synced; revocation, including through a third device; discovery from a stand-in
`tailscale status` alone; TLS rejection; single-use pairing codes.

**App (1):** reading the system's locale name. The UI was checked with throwaway
scripts that are not in the repository.

## Important to know

- **Update all devices together.** Builds with different schema versions do not
  sync.
- **The keystore must be unlocked** for the app to start once the key is in it.
- **Both devices must reach each other to pair:** same network, or Tailscale.
  Guest, hotspot and router networks are often separate.
- **The testing files hold real IP addresses.** Remove them before publishing
  the repository.
- **Delete `~/schoolsync-backup`** if it still exists: it holds the private key
  unencrypted.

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

## Dependencies to watch

- `socket2` is pinned to 0.6.5: 0.6.6 fails to build for Windows (GNU).
- TLS uses `ring` for easy cross-compiling. rustls marks it deprecated because
  it lacks post-quantum key exchange; the alternative is `aws-lc-rs`.
