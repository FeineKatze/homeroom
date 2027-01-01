# Modules: design

2027-01-01. Decided: **the lighter way**, built the same day, with the place in Settings
called "Extras". The full way below is not built. Step 3 of [v2-next.md](v2-next.md).

## What there is to gain

Since that plan, internet sync became part of the app and calendar and reminders stay in
it, so **WebUntis is the only module.** It already does little without a login: no tab, no
requests. What changes:

- **For users:** a switch. Off, which is the default, there is also no WebUntis section in
  Settings, no button for subject presets, and offered logins are declined.
- **In the code:** WebUntis can no longer reach into the rest. The same few entry points
  would serve a later module or add-on.
- **Not:** a smaller download. It is about 0.5 MB, and the web client it uses stays, as
  calendar links need it.

So this is mostly tidying for the future. The lighter way at the end gives users the same.

## The shape

A crate `modules/untis` (`homeroom-untis`) that depends on `core/`. Core no longer names
WebUntis. No general plugin system: only what this module needs.

| Module needs | Core offers |
|---|---|
| Settings and an on/off state | `settings.modules["untis"]`: `on` and the module's own values |
| The password | A secret in the keystore, under the module's name |
| The encrypted week cache | Read, write and delete an encrypted file in the data folder |
| Handing the login to another device | `node.request(peer, protocol, message)` and a handler for incoming messages. No network types leave core |
| Telling the UI | `Event::Module { module, what }` |
| Subject presets | The preset functions that are public already |
| HTTPS | Moves from `untis/transport.rs` to a core `http` module, shared with calendar links |

One exception: the error codes (`UntisLoginFailed` and so on) stay in core's list, as the
UI's texts hang on them.

In the app, the nine commands move to a file of their own. In the UI, the pane, the
settings section, the offer prompt and the fake backend move to `ui/src/modules/untis/`,
registered in one place. Texts stay in `en-US.ts`.

## The switch

- In Settings, per device, not synced. Same place on PC and phone.
- Switching off keeps the login and the saved weeks. "Disconnect" still forgets them.
- A device that already has a login starts with it on.

## Nothing is lost

- The login, keystore entry and cache file keep their names.
- The network protocol stays byte for byte, so a 0.2.0 device and a newer one can still
  hand a login over.
- The synced data does not change: WebUntis keeps nothing in it. Presets made from
  subjects are ordinary presets.
- A device with the module off, and the hub, answer an offer with "declined" at once. The
  hub now leaves it unanswered until it times out.

## Steps

Each is committed with all tests passing. No new outside dependencies.

1. Move HTTPS to `core/http`.
2. Add the entry points to core; WebUntis, still inside, uses only those.
3. Move it to its crate, with its tests.
4. Move the app and UI parts into their places.
5. Add the switch.

Then you check on PC and phone: the timetable still shows without logging in again, and a
login can be sent from one to the other.

## The lighter way

Only step 5, plus gathering the WebUntis files into folders. No crate, no new entry points.
Much less work and risk, the same for users, and the crate can still come when there is a
second module or add-ons are wanted.

## To decide

1. The full way, or the lighter one?
2. Name of the place in Settings: "Extras" (suggested), "Modules" or "Add-ons".
