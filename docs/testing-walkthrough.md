# Testing walkthrough

Devices: **PC** (Linux), **phone** (Android), **laptop** (Windows). Work from top
to bottom; the last part is destructive on purpose. About 30–45 minutes.

"Log" means the *Debug log* pane in the app. If a step fails, note its number and
copy the log from **both** devices involved.

## 0. Back up, so you can undo

With the app closed on the PC (bash or fish):

```sh
cp -r ~/.local/share/dev.schoolsync.prototype ~/schoolsync-backup
```

The backup contains your private key in plain form. Delete it once part 2
passes. To undo, close the app and put the folder back.

Also write down each device's ID (top of the app) and how many tasks you have.

## 1. Build and install all three

```sh
cd ~/Projects/apps/multi-school-app
scripts/build-all.sh test linux windows android
```

Stop `tauri android dev` first if it is running. Results:

| Device | Files | Install |
|---|---|---|
| PC | `out/linux/` | run `out/linux/schoolsync-app` |
| Phone | `out/android/schoolsync-debug.apk` | `adb install -r out/android/schoolsync-debug.apk` |
| Laptop | `out/windows/` (all three files) | copy the folder over, run `schoolsync-app.exe` |

`-r` keeps the phone's data. Do **not** uninstall the old app first.
Update all three before testing: old and new builds will not stay in sync.

## 2. The upgrade itself

On each device:

| # | Do | Expect |
|---|---|---|
| 2.1 | Open the app | Same device ID as before, same tasks, peers still listed |
| 2.2 | Read the top of the log | `private key: OS keystore`, or `file (…reason…)` |
| 2.3 | Look at a task that had a due date | It still shows that date |
| 2.4 | Open all three and wait | Peers show online, no "update this app" |

For 2.2, note what each device says. On the PC, `file` is expected if no keyring
service (GNOME Keyring, KWallet, KeePassXC) is running. On the phone or laptop,
`file` is a problem: copy the line. If the phone app crashes on start, run
`adb logcat -d | grep -iE 'schoolsync|keystore|panic' | tail -50`.

|#|Result|
|---|---|
|2.1|Works|
|2.2|OS keystore on all|
|2.3|I had no tasks saved|
|2.4|All online via LAN|

## 3. Camera check (phone only)

Under **Devices**, tap **Test camera**.

| # | Do | Expect |
|---|---|---|
| 3.1 | Tap it and allow the camera | A live picture, then a line starting `PASS` |
| 3.2 | Look at the picture | Back camera, moving smoothly |
| 3.3 | Tap **Stop camera** | Picture gone, camera indicator off |
| 3.4 | Android settings → Apps → SchoolSync → Permissions → deny Camera, reopen, test again | `FAIL: NotAllowedError…`, and the app keeps working |

|#|Result|
|3.1|Live and Pass line|
|3.2|Works|
|3.3|Works|
|3.4|Works|

3.1 report:

```text
page: http://tauri.localhost (secure context: yes)
asking for the camera...
opened: camera 2, facing back (facing environment)
frame: 720x1280, brightness 1-17
PASS: preview running and pixels readable (check that you can see it)
```

**Send me the whole report text from 3.1**, pass or fail, and whether you saw the
picture. Use the installed APK, not `tauri android dev`: the dev version is
served over plain HTTP, where browsers refuse the camera.

## 4. Restart

| # | Do | Expect |
|---|---|---|
| 4.1 | Reboot the phone, open the app | Same ID, same key location as 2.2, peers reconnect |
| 4.2 | Same for the PC | Same. If it fails to start with a locked keyring, note the message |
| 4.3 | Same for the laptop | Same |

Will do later, dont want to restart everything just now.

## 5. Tasks and events

PC and phone on the same network.

| # | Do | Expect on the other device |
|---|---|---|
| 5.1 | Add a task with a due date | Same date |
| 5.2 | Add an event with start and end, repeat *Weekly* | Same times, "repeats (FREQ=WEEKLY)" |
| 5.3 | Tick the task, then delete the event | Both follow |
| 5.4 | Add an event at 09:00. Change the phone's time zone (e.g. New York), close and reopen the app | The event time shifts; due **dates** do not |
| 5.5 | Set the time zone back | |

|#|Result|
|5.1|Works|
|5.2|Works, but two things: The time selection is weird, if you click on it, it still opens the calendar, you need to double click and then you can enter text but its not very visible when you can enter text (only PC, on Android the picker has date and time); 2: on the laptop and phone the "weekly" text is pressed against the side, so all letters are above/below eachother|
|5.3|Works|
|5.4|NY: 5:09AM-12:09PM; CET: 11:09AM-6:09PM|
|5.5|Did it|

Repeating events are not expanded into separate dates yet; that is expected.

## 6. Sync basics

| # | Do | Expect |
|---|---|---|
| 6.1 | Discovery **LAN only** on PC and phone; edit both sides | *online via LAN*, changes within a second or two |
| 6.2 | Phone Wi-Fi off; add a different task on each; Wi-Fi on | Both have both |
| 6.3 | Set Discovery back to **Auto** | |
| 6.4 | Close the phone app. Add a task on the laptop, wait for the PC, close the laptop app. Open the phone app | The phone gets the task from the PC |

|#|Result|
|6.1|Works|
|6.2|Works|
|6.3|Did it|
|6.4|Works|

## 7. Tailscale

Tailscale on PC and phone.

| # | Do | Expect |
|---|---|---|
| 7.1 | With both connected on Wi-Fi, open *Addresses* on each | A `tailnet:` line for the other |
| 7.2 | Phone to mobile data | Within about 10 s: *online via Tailnet*. Note how long it took |
| 7.3 | Edit both sides | Syncs |
| 7.4 | Phone app open. On the PC run the commands below | `Reached through tailscale status alone at 100.…` |

|#|Result|
|7.1|Yes, but phone>pc has 2xlocal and 1xtailnet; pc>phone has 1xlocal and 1xtailnet (for both ip and mac(or v6 i dont know) respectively)|
|7.2|~10s|
|7.3|Works|
|7.4|see below|

```sh
cd ~/Projects/apps/multi-school-app
out/linux/schoolsync --data-dir ~/.local/share/dev.schoolsync.prototype peers
out/linux/schoolsync --data-dir ~/.local/share/dev.schoolsync.prototype probe-tailscale <start of phone ID>
```

7.4:

```fish
$ out/linux/schoolsync --data-dir ~/.local/share/dev.schoolsync.prototype peers

<phone-id>  Android device
    last sync 26s ago via Tailnet (<ip>:47600)
    tailnet <ip>:47600
    tailnet <ip>:47600
    local   [<ipv6>]:47600
    local   [<ipv6>]:47600
    tailnet [<ipv6>]:47600
<laptop-id>  <laptop>
    last sync 4m ago via LAN (<ip>:47600)
    local   <ip>:47600
$ out/linux/schoolsync --data-dir ~/.local/share/dev.schoolsync.prototype probe-tailscale <phone-id>
Reached through tailscale status alone at <ip>:47600
$ 
```

Put the phone back on Wi-Fi.

## 8. Revocation (last: it removes the laptop)

First make sure **all three are paired with each other**. If the laptop and phone
are not, pair them now.

| # | Do | Expect |
|---|---|---|
| 8.1 | Close the PC app | |
| 8.2 | On the phone, under the laptop: *Addresses* → **Revoke**, click twice | The laptop disappears from the phone |
| 8.3 | Add a task on the phone | It never appears on the laptop |
| 8.4 | Open the PC app, wait | Log: `… was revoked and removed`; the laptop disappears from the PC |
| 8.5 | Leave the laptop app running | It stays offline and gets nothing |
| 8.6 | Show a code on the PC, enter it on the laptop | Pairing fails |

|#|Result|
|---|---|
|8.1|Done|
|8.2|Works|
|8.3|Works|
|8.4|Works|
|8.5|Works|
|8.6|Works|

Extra info:

```PC Log
1:21:22 PM  <laptop> was revoked and removed
1:21:22 PM  disconnected from <laptop>: closed
1:21:22 PM  sync with Android device finished
1:21:23 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:26 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:28 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:31 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:33 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:36 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:38 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:41 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:43 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:46 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:48 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:51 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:53 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:56 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:21:58 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:01 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:03 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:06 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:08 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:11 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:13 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:13 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:16 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:18 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:21 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:23 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
1:22:34 PM  error: incoming connection from <ip>:47600: rejected: the cryptographic handshake failed: error 49: invalid peer certificate: ApplicationVerificationFailure
```

The PC logging rejected connections from the laptop during this is correct.

**Bring the laptop back** as a new device (this also tests pasting a code):
close its app, then in PowerShell:

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\dev.schoolsync.prototype"
```

| # | Do | Expect |
|---|---|---|
| 8.7 | Start the laptop app | New device ID |
| 8.8 | *Pair: show code* on the PC, paste it into *enter code* on the laptop | Pairs and syncs |

|#|Result|
|---|---|
|8.7|I guess, didnt note the old one|
|8.8|Works|

## What to send back

1. The camera report from 3.1 (needed before I build the scan screen).
2. The `private key:` line from each device.
3. The time from 7.2.
4. Numbers of any failed steps, with both logs.

## Not covered here

Only automated tests (`cargo test`) check how a device treats a **newer** data
format, since that needs a build that does not exist yet. The GitHub Actions
workflows have never run; they need a GitHub repository.

## Extra stuff

On the phone side, i can add a task without date.
On the pc side, the date field has gray text of the current date, but if want to create a task, i need to click the date to open the calendar, then select the current date again and only then can i create the task.

## Suggestion

Make it so the current date is standard on all platforms and if the date wasnt changed, add the task with this date.
OR
Make it so for tasks a date is optional. For tasks this would probably make more sense, since sometimes you have tasks without a real date/deadline.
