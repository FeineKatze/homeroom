# Signed APK from GitHub: research (2027-01-01)

Goal: a release gets `homeroom.apk` without building and uploading it by hand. The first
way below was built the same day; how to set it up: [android-release.md](../android-release.md).
Not yet run on GitHub.

## Recommended: build and sign in two jobs, with approval

In `release.yml`:

1. **`android-build`** (no secrets): builds the release APK unsigned
   (`npm run tauri android build -- --apk --target aarch64`, which gives
   `app-universal-release-unsigned.apk`), checks it holds no home paths, and passes it on
   as an artifact.
2. **`android-sign`** (environment `release`): downloads that file, signs it with
   `apksigner` from the runner's Android SDK, checks the certificate's SHA-256 against the
   known one, and adds `homeroom.apk` to the draft release.

Why two jobs: the build runs thousands of third-party files (npm packages, crates, Gradle
plugins), and any of them could read a key that is on the same machine. The signing job
runs none of them. No build cache there, and any action it uses pinned to a commit.

Signing in the build job (writing the keystore and `homeroom-keystore.properties` from
secrets, then `scripts/build-all.sh android`) is less work but gives that protection up.

## Settings on GitHub, done once by the owner

- *Settings → Environments → New environment* `release`: add yourself as required reviewer,
  and limit deployments to tags matching `v*`. The job then waits for your click, and no
  other workflow run gets the key. Free for public repositories.
- The two secrets, in that environment (fish and bash):

  ```sh
  base64 -w0 ~/.android/homeroom-release.jks | gh secret set ANDROID_KEY_BASE64 --env release
  gh secret set ANDROID_KEY_PASSWORD --env release    # asks for it; type it as it is
  ```

- Two-factor sign-in on the GitHub account.

Workflows started by pull requests from forks get no secrets.

## The other way: the key stays on the PC

A script that runs `scripts/build-all.sh android` and then
`gh release upload v… out/android/homeroom.apk`. One command instead of a manual upload,
and the key never leaves the PC.

## What you trade

With the key on GitHub, whoever takes over the account, or slips a change into the signing
job that you approve, can sign updates that phones accept as yours. A leaked key cannot
practically be taken back: everyone would have to uninstall. With the local script that
risk stays on the PC.

## Sources

- [Deployments and environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)
- [Managing environments](https://docs.github.com/actions/deployment/targeting-different-environments/using-environments-for-deployment)
- [Tauri: Android code signing](https://v2.tauri.app/distribute/sign/android/)
