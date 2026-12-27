# Repository, builds and first release

Plan of 2026-12-27, not built. The app counts as feature complete from this day; further
bugs are expected to come from daily use.

## Decided (2026-12-27)

Public repository; MIT licence; the Android key stays on the owner's computer; the school's
name, teachers' names, class and courses replaced with made-up ones, in the history too.

## Done

- History rewritten and checked. The old history is in `out/history-before-rewrite.bundle`
  (not in git; never publish it).
- `LICENSE`, install instructions in the README.
- `release.yml`: draft release with Linux and Windows files on a `v*` tag. Not run yet.

## Left

1. **Repository:** the owner creates an empty public one on GitHub. Push `main`, then fix
   what the first build run shows: `build.yml` has never run either, so expect some.
2. **First release `v0.1.0`:** push the tag, add the APK from
   `scripts/build-all.sh android` to the draft, install each download once, publish.

## To know

- **Windows has never been run** (walkthrough step 49). Say so in the release notes, or try
  the installer before publishing. It is not signed, so Windows warns when it is started.
- **No updates by themselves.** New versions are downloaded and installed by hand. When the
  data format changes, every paired device needs the new one.
- **Open findings** stay as listed in [../testing/findings.md](../testing/findings.md).
  Those that can lose data take unusual cases, such as a full disk or a wrong clock.
- **Back up the signing key** (done 2026-12-24). Without it no update installs over the app.
