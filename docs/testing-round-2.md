# Testing, round 2

Only what changed since your last run. About 15 minutes. Build and install as
before (`scripts/build-all.sh`, then `adb install -r …`); no new backup needed.

## 1. QR scanning (PC shows, phone scans)

The phone is already paired, so first tap **Unpair** (not Revoke) under the PC on
the phone, and under the phone on the PC.

| # | Do | Expect | Result |
|---|---|---|---|
| 1.1 | PC: *Pair: show code*. Phone: *Pair: enter code* → **Scan QR code** | Live picture | |
| 1.2 | Point at the PC's QR code | Pairs by itself within a second or two, camera off | |
| 1.3 | Unpair again. Scan, then tap **Cancel** | Camera indicator goes off | |
| 1.4 | Scan some other QR code | "not a SchoolSync pairing code", keeps scanning | |
| 1.5 | Pair by pasting the code | Still works | |
| 1.6 | Laptop shows a code, phone scans it | Pairs | |

## 2. Dates and times

| # | Do | Expect | Result |
|---|---|---|---|
| 2.1 | PC and phone: add a task, leave the date alone | Added, no date | |
| 2.2 | Tap **+ date**, then Add | Added with today's date | |
| 2.3 | **+ date**, pick another day, Add | That day | |
| 2.4 | PC: event with a start time typed as `14:30` | Easy to see where you type | |
| 2.5 | Event with a start date and no time | Shows as a date only | |
| 2.6 | Phone and laptop: look at the repeat box set to *Weekly* | The word reads normally, on one line | |

## 3. Quieter log (only if you revoke again)

| # | Do | Expect | Result |
|---|---|---|---|
| 3.1 | Revoke a device and leave it running | One "rejected" error, not one every few seconds | |

## Left over from round 1

The restart checks (part 4), whenever you next reboot.
