# v2, what comes next

Plan of 2027-01-01, not started. Background: [v2.md](v2.md); steps 1 and 2 (done):
[v2-steps.md](v2-steps.md).

## Before this

Try `v2` on the PC and phone, then release 0.2.0 ([android-release.md](../android-release.md)).
Updates and the AUR package both need a published release to start from.

## Order

3. Modules (WebUntis first).
4. Internet sync with iroh, and the Tailscale switch.
5. Updates, before the app is given to others.
6. An AUR package.

Each step is committed on its own with passing tests, and new dependencies are named and
agreed before they are added.

## 3. Modules (built in, off until enabled)

Done 2027-01-01 the lighter way, a switch under "Extras": [modules.md](modules.md). The
list below is the full way, kept for when there is a second module.

Option A of the research: nothing is downloaded, the app stays one program.

- A small interface for a module: its commands, settings, stored data, pane and on/off
  switch.
- WebUntis is the module to move (`homeroom-untis`), as it is the most self-contained.
- A module that is off shows nothing and does nothing (no network requests).
- The data format stays; a device with a module off keeps that module's data in sync.

Decided: calendar import and reminders stay part of the app.

## 4. Internet sync (iroh)

`iroh-lab/` connected PC and phone directly, on home Wi-Fi and on mobile data.

- Decided: internet sync is part of the normal app, not a module, and is the usual way
  to sync away from home. Tailscale stays in the app too, behind a switch of its own that
  is off until switched on (its code is too small to be worth a module). The switch covers
  Tailscale addresses and `tailscale status`; typed addresses keep working without it.
- Suggested: at first start, ask whether to turn internet sync on, as it uses public
  servers to connect.
- Devices exchange their iroh IDs over an already authenticated connection and store them
  with the peer. Only stored IDs are accepted. The existing sync runs over iroh's streams.
- First design question: how iroh's own keys are tied to the device identity, so that
  revoking works the same. Settle it in writing before code.
- Then: pairing over the internet (the ID in the pairing code), and the hub (`homeroom-cli`).
- The public relays and address lookup see who connects, not what is sent. A setting for an
  own relay can come later.
- Measure what it adds to the APK and the programs, and test on school Wi-Fi and with the
  app in the background.

## 5. Updates: tell, then one click

The app looks for a newer release on GitHub, says so, and installs it when you agree. A
switch turns the check off.

| Installed as | How |
|---|---|
| AppImage, `.deb`, Windows installer | `tauri-plugin-updater` |
| Android APK | Own code (the plugin has no Android): download, then Android's installer asks to confirm. Android refuses a file signed with another key |
| AUR and other packages | Only says there is a new version; the package manager updates |
| `homeroom-cli` on a hub | Writes it in the log; an `update` command can come later |

- The desktop updater needs a second signing key of its own. The release must carry the
  signatures and a `latest.json`. The key gets the same care as the APK's: sign in a job
  that runs no project code, behind the `release` environment.
- Only published releases count, not drafts. 0.2.0 was published as a pre-release, so the
  check must say whether it counts those.
- The check tells GitHub your IP address. Decided: asked at first start.

## 6. AUR

- `homeroom-bin` first: a `PKGBUILD` that unpacks the release's `.deb`, kept in
  `packaging/aur/`. A package built from source (`homeroom`) can follow.
- The name was free on 2027-01-01.
- The owner publishes it: an AUR account with an SSH key, then a push for each release
  (`pkgver`, checksum, `.SRCINFO`).
- A systemd service for the hub can be part of a second package, `homeroom-cli-bin`.

## Later

- `.rpm` for Fedora and openSUSE (Tauri can bundle it; one line in the release workflow).
- Flatpak (more work: finding devices, the keystore and the tray inside its sandbox).
- A Nix flake.
- Add-ons by users (`wasmi`), if at all.

## Around the GitHub side

Done 2027-01-01, after releasing 0.2.0: `v2` is merged into `main`, and version 1 of the
code is on the branch `v1`.
