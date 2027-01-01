# How Homeroom works

- **Identity.** On first run each device creates a keypair and self-signed
  certificate. The device ID is a short hash of the public key. The CLI and app
  keep the private key in the OS keystore (Secret Service on Linux, Credential
  Manager on Windows, Keystore on Android), moving an existing key file there.
  Without a keystore it stays in `key.der`; `init` and the debug log say which.
  Once it has moved, the keystore must be unlocked for the device to start.
  `HOMEROOM_KEYSTORE=file` keeps a key file from being moved.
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
  - mDNS, service `_homeroom._udp`.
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
- QR scanning is Android only. The desktop app and `homeroom-cli` show the code, a
  phone does not, so two phones pair by pasting.
