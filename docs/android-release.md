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
