Install the same version on all your devices. How to install and pair is in the README.

- **Linux:** `.AppImage` (make it executable and start it) or `.deb`.
- **Windows:** the `.exe` installer. It has not been tried on a real Windows machine yet and is
  not signed, so Windows warns when it is started.
- **Android:** `homeroom.apk` (64-bit ARM phones).
- `homeroom-cli` is a command-line tool; the app does not need it. On a Raspberry Pi or server
  it can run as a sync hub (`-arm64` for a Pi): see `docs/hub.md`.
