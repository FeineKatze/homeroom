# Testing, round 2

Only what changed since your last run. About 15 minutes. Build and install as
before (`scripts/build-all.sh`, then `adb install -r …`); no new backup needed.

## 1. QR scanning (PC shows, phone scans)

The phone is already paired, so first tap **Unpair** (not Revoke) under the PC on
the phone, and under the phone on the PC.

| # | Do | Expect | Result |
|---|---|---|---|
| 1.1 | PC: *Pair: show code*. Phone: *Pair: enter code* → **Scan QR code** | Live picture | Works |
| 1.2 | Point at the PC's QR code | Pairs by itself within a second or two, camera off | Works |
| 1.3 | Unpair again. Scan, then tap **Cancel** | Camera indicator goes off | Works |
| 1.4 | Scan some other QR code | "not a SchoolSync pairing code", keeps scanning | Dont have another QR code available |
| 1.5 | Pair by pasting the code | Still works | Works |
| 1.6 | Laptop shows a code, phone scans it | Pairs | Code gets scanned and inputted but it doesnt pair, its stuck on Pairing... and then goes back to Pair |

Extra: when closing the pair enter code via cancel, clear the code, currently when you open enter code again, the old code is still there

## 2. Dates and times

| # | Do | Expect | Result |
|---|---|---|---|
| 2.1 | PC and phone: add a task, leave the date alone | Added, no date | Works |
| 2.2 | Tap **+ date**, then Add | Added with today's date | Works |
| 2.3 | **+ date**, pick another day, Add | That day | Works |
| 2.4 | PC: event with a start time typed as `14:30` | Easy to see where you type | Works, but add the HH and MM seperately so you dont have to type the ':' |
| 2.5 | Event with a start date and no time | Shows as a date only | Works |
| 2.6 | Phone and laptop: look at the repeat box set to *Weekly* | The word reads normally, on one line | Theres no "weekly" at all anymore, just the name, date and the "repeats (FREQ=WEEKLY)" |

Extra: Is there a way to make it so the date and time formatting uses the device settings (so german = 24.12.2026)

## 3. Quieter log (only if you revoke again)

| # | Do | Expect | Result |
|---|---|---|---|
| 3.1 | Revoke a device and leave it running | One "rejected" error, not one every few seconds | Users wont probably see the log anyways so i trust you on this one |

## Left over from round 1

The restart checks (part 4), whenever you next reboot.
