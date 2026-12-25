# Telling a revoked device

Plan of 2026-12-25, built the same day with choice A (always tell).

## Before

A revoked device is told nothing. Each device that learns of the revocation drops it from the
peer list before sending anything more, and refuses its connections. The revoked one only sees
the others as unreachable.

The banner "This device has been revoked by another device" exists, but appears only if the
revocation reaches that device inside the synced data, which this order prevents. A friend
revoked by mistake gets no explanation. Seen with `scripts/ui-test.sh p38`.

## The idea

The device that revoked (or heard of it) connects to the revoked one **once**, hands over the
signed revocation and nothing else, and hangs up.

It goes this way round on purpose. The revoked device's connections stay refused exactly as
now: nothing is loosened for who may connect to us. It still trusts us, so it accepts our call.

## Steps

1. **Remember whom to tell** (`core/src/device.rs`, `store.rs`). Where `apply_revocations`
   removes a peer, keep its entry (fingerprint, addresses, port) in a new local file
   `to-tell.json`. Not synced.
2. **Deliver** (`core/src/node.rs`, `tls.rs`, `wire.rs`). A protocol of its own,
   `schoolsync-revoked/1`. The dial loop tries the listed devices with the same ways of
   finding them as for peers, less often. Once it answers "got it", the entry is removed. An
   entry is given up after 30 days.
3. **Receive** (`core/src/node.rs`). Accept it only from a paired device, with a valid
   signature, naming *this* device. Then record it like any revocation, which makes the banner
   appear. Anything else is dropped.
4. **Tests** (`core/tests/sync.rs`): told while connected; told later, after being offline;
   a notice for another device or from a stranger is ignored; nothing else reaches the revoked
   one (the existing check stays). Then `p38` checks for the banner.

No change to the screens, the data format or the dependencies.

## What it does not do

- A device that is off or out of reach stays untold until both run and can see each other.
- An app without this change refuses the unknown protocol; nothing else happens.
- Devices revoked before this change are not told, as their addresses are gone.

## The trade-off

- **What it gives away.** A stolen device learns at once that it is shut out, where now it
  could only guess. It keeps the data it had either way.
- **What it risks.** A thief who knows may hurry to revoke your devices through any that has
  not heard yet. It can already do that today; the notice only tips it off.
- **No new power.** Only a paired device can send the notice, and a paired device can already
  revoke any other through the synced data.

## Decision for you

- **A. Always tell** (suggested: the likely case among friends is a mistake or an old phone,
  and a clear message helps).
- **B. Ask at the time of revoking**, with a tick box "Tell that device". Safer for theft, one
  more thing to decide and to build.
- **C. Leave it**, and remove the banner text that cannot appear.

On Android, whether the background sync delivers the notice too needs a check on the phone.
