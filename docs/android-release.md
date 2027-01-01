# Android release APK

`scripts/build-all.sh android` makes `out/android/homeroom.apk`, signed with our own key,
when `~/.android/homeroom-keystore.properties` exists. Without it, a debug APK.

## The key (once)

```
keytool -genkeypair -v -keystore ~/.android/homeroom-release.jks -alias homeroom -keyalg RSA -keysize 4096 -validity 10000
```

`~/.android/homeroom-keystore.properties`, readable by you only, with the full path
(no `~`); a `\` in the password is written `\\`:

```
storeFile=/home/you/.android/homeroom-release.jks
password=...
```

Keep a copy of the key and password away from this PC. Without them no update can be
installed over the app; everyone would have to uninstall it and lose its data.
Never put either into git.

## Signing on GitHub

On a `v*` tag, `.github/workflows/release.yml` builds the APK without the key, then a
second job signs it and adds `homeroom.apk` to the draft release. The second job runs
nothing from the project or its dependencies, and waits for your approval.

### Set up once

1. On GitHub: the repository's *Settings → Environments → New environment*, name it
   `release`, *Configure environment*.
2. Tick *Required reviewers*, add yourself, leave *Prevent self-review* unticked, and
   *Save protection rules*.
3. Untick *Allow administrators to bypass configured protection rules*.
4. Under *Deployment branches and tags* choose *Selected branches and tags*, then *Add
   deployment branch or tag rule*: ref type **Tag**, pattern `v*`.
5. Add the key and its password, from the PC that has them:

   ```sh
   base64 -w0 ~/.android/homeroom-release.jks | gh secret set ANDROID_KEY_BASE64 --env release --repo FeineKatze/homeroom
   gh secret set ANDROID_KEY_PASSWORD --env release --repo FeineKatze/homeroom
   gh secret list --env release --repo FeineKatze/homeroom
   ```

   The second command asks for the password. Type it as it is (a `\` once, not doubled
   as in the properties file). The last one should list both names.
6. Turn on two-factor sign-in for your GitHub account, if it is not on.

### Each release

1. Raise the version (see below), commit, then tag and push:
   `git tag v0.2.0 && git push origin v2 v0.2.0`
2. Under *Actions*, open the *Release* run. When *Sign APK* is waiting, *Review
   deployments*, tick `release`, *Approve and deploy*.
3. Under *Releases*, check that the draft has all files, then publish it.

If a run fails, delete the draft release before running the tag again.

## Changing over

Android does not install over an app signed with another key. Once, on each phone with a
debug build from before: sync and check that the PC has everything, uninstall, install,
pair again, log in to WebUntis, redo the notification and battery settings, and remove
the old phone from the devices.

Debug builds (`android-dev.sh`) are signed with the same key, so they and the release
app replace each other and keep the data.

## Versions

The version in `app/src-tauri/tauri.conf.json` gives Android's version code. Raise it for
each APK that is given to others.

## To test on the phone

Release builds remove unused code, so check: the app opens, pairing and sync, WebUntis
login, a reminder with the app closed, background sync after the app was killed, QR
scanning.
