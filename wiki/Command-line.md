`homeroom-cli` is Homeroom without a window. Each release has it for Linux (PC and ARM) and
Windows. `homeroom-cli --help` lists everything.

In a terminal, `homeroom-cli run` syncs and takes the commands below at a prompt. `exit`,
Ctrl-C or Ctrl-D stops it.

| Command | |
|---|---|
| `init [--name N]` | Create the identity (also happens implicitly). |
| `pair-code` | Show a one-time code (also as a QR code) and wait. Also works while `run` is active. |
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
| `run` | Sync until Ctrl-C, logging events. In a terminal it also takes the other commands. `RUST_LOG=homeroom_core=debug` for more. |

Flags: `--data-dir`, `--port` and `--discovery {lan,auto,known}` (both saved in
the data directory), `--no-mdns` (simulate blocked mDNS), `--loopback`.
