# Repository, builds and first release

Plan of 2026-12-27, not built. The app counts as feature complete from this day; further
bugs are expected to come from daily use.

## What is there

- `.github/workflows/build.yml`: tests and builds on Linux, Windows and Android (a debug
  APK) for each push to `main`. Never run.
- `.github/workflows/release.yml`: a placeholder. It publishes only the command-line tool,
  through the shared `release-workflows` repository, and still says `YOUR_GH_USER`.
- No `LICENSE`.
- History: all commits use the GitHub noreply address; no key, password or calendar export
  was ever committed.

## To decide first

| | Question | Suggested |
|---|---|---|
| 1 | Public or private repository? Friends can only download a release without an account from a public one | Public |
| 2 | The school's name (`my-school`) is in the tests, two documents, `untis-lab/` and the history. Publishing it says where you go to school | Replace it with a made-up one, history included, before the first push |
| 3 | Licence. Without one, others may look but not use or change | MIT |
| 4 | The Android signing key: give it to GitHub as a secret, or build the APK yourself and attach it to the release? | Attach it yourself; the key stays at home |

## Steps

1. **Clean up:** (2) if wanted, `LICENSE`, a README for people who download (what to install,
   pairing, that all devices need the same version).
2. **Release workflow:** replace `release.yml` with one that needs no other repository. On a
   `v*` tag it builds the Linux AppImage and `.deb`, the Windows installer and the command-line
   tools, and makes a **draft** release. With (4) as suggested, you add the APK from
   `scripts/build-all.sh android`, then publish.
3. **Repository:** you create it on GitHub; nothing is pushed until you say so. Push, then fix
   what the first build run shows: the workflows have never run, so expect some.
4. **First release `v0.1.0`:** tag, check the draft, install each download once, publish.

## To know

- **Windows has never been run** (walkthrough step 49). Say so in the release notes, or try
  the installer before publishing. It is not signed, so Windows warns when it is started.
- **No updates by themselves.** New versions are downloaded and installed by hand. When the
  data format changes, every paired device needs the new one.
- **Open findings** stay as listed in [../testing/findings.md](../testing/findings.md).
  Those that can lose data take unusual cases, such as a full disk or a wrong clock.
- **Back up the signing key** (done 2026-12-24). Without it no update installs over the app.
