# Testing

On real devices there are also the checklists in
[testing-homeroom.md](testing-homeroom.md).

## Automated tests

`scripts/build-all.sh test` runs the Rust tests and the UI's lint and tests (which use a
stand-in backend, `ui/src/api/mock/`). `cargo test` runs unit tests (pairing handshake, merge behaviour, address
parsing) and integration tests that start real nodes with separate data
directories and ports: LAN discovery, known address with mDNS disabled, auto
fallback, offline merge across restarts, and TLS rejection of unpaired or
unexpected certificates. The mDNS tests need multicast to work on the machine.

## Two instances on one machine

```sh
cargo build
alias a='target/debug/homeroom-cli --data-dir /tmp/hr-a --loopback'
alias b='target/debug/homeroom-cli --data-dir /tmp/hr-b --loopback'

a --port 47601 init --name alpha
b --port 47602 init --name beta

a pair-code                 # terminal 1: prints a code and waits
b pair HR1...               # terminal 2

a run                       # terminal 1
b run                       # terminal 2
a add-task "Read chapter 3" --due 2027-01-15    # terminal 3
b list
```

`--loopback` lets mDNS and pairing codes use 127.0.0.1, so this works even
without a network.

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
cargo test --release -p homeroom-core large -- --ignored --nocapture
```
