# A hub: Homeroom on a Raspberry Pi or server

`homeroom-cli run` syncs without a window. A device that is always on, paired with all your
others, passes changes between them, even if they are never on at the same time. Your other
devices don't need to be paired with each other.

You need a 64-bit Linux with systemd: Raspberry Pi OS (64-bit) *Bookworm* or newer, or a
server of a similar age. It has only been tried on a PC, not yet on a Pi.

## 1. Install

Take `homeroom-cli-linux-arm64` (Raspberry Pi) or `homeroom-cli-linux-x86_64` from the
repository's **Releases** page, **the same version as your apps**. Then, on the hub:

```sh
sudo apt install libdbus-1-3
install -D -m 755 homeroom-cli-linux-arm64 ~/.local/bin/homeroom-cli
```

To build it there instead (needs [Rust](https://rustup.rs)):

```sh
sudo apt install libdbus-1-dev pkg-config
cargo build --release --locked -p homeroom-cli
install -D -m 755 target/release/homeroom-cli ~/.local/bin/homeroom-cli
```

## 2. Start it

Copy [`scripts/homeroom-hub.service`](../scripts/homeroom-hub.service) to the hub, then:

```sh
export HOMEROOM_KEYSTORE=file
~/.local/bin/homeroom-cli init --name hub
install -D -m 644 homeroom-hub.service ~/.config/systemd/user/homeroom-hub.service
systemctl --user daemon-reload
systemctl --user enable --now homeroom-hub
sudo loginctl enable-linger "$USER"   # keep it running while you are logged out
```

## 3. Pair your devices

For each PC and phone, on the hub:

```sh
HOMEROOM_KEYSTORE=file ~/.local/bin/homeroom-cli pair-code
```

Scan the QR code with the phone, or enter the text code in the app under *Devices*, within
5 minutes. The running service accepts the pairing, and the command says when it is done.
Make the terminal window tall enough for the whole QR code. Check with:

```sh
HOMEROOM_KEYSTORE=file ~/.local/bin/homeroom-cli peers
```

Without the service, `homeroom-cli run` in a terminal takes commands while it syncs: type
`pair-code`, `peers` or `help`, and `exit` to stop.

## Network

- The hub listens on **UDP 47600**. Open it if the hub has a firewall.
- At home, devices find it by themselves.
- Away from home, install [Tailscale](https://tailscale.com) on the hub and on your devices.
  If a device doesn't find the hub, add the hub's Tailscale address to it under *Devices*.

Do not forward the port from your router unless you mean to have it reachable by anyone.

## Looking after it

```sh
systemctl --user status homeroom-hub
journalctl --user -u homeroom-hub -f     # what it is doing
```

To update, replace `~/.local/bin/homeroom-cli` and run
`systemctl --user restart homeroom-hub`.

- **The data is not protected on the hub.** The key lies next to it, so whoever gets the
  SD card or the disk can read it. If the hub is lost, revoke it on one of your devices.
- **A hub is not a backup.** What you delete elsewhere is deleted there too.
