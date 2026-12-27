# The tests still to do

Plan of 2026-12-26. Numbers as in [../testing-homeroom.md](../testing-homeroom.md).

Done by scripts: `scripts/ui-test.sh` (PC: 3, 4, 6–12, 14, 16–18, 34–36, 38, 39, 41, 50) and
`scripts/phone-test.sh` (phone: 25–29, 40, 44–46).

## Before starting

Put the current build on **both** devices: the data format must match, and the fixes C1 and
A14 are newer than the app on the phone. `scripts/phone-test.sh 25` builds and installs it on
the phone and checks that notifications work.

## 1. Phone, by hand, one sitting

| # | Do | Passes if |Result|
|---|---|---|---|
| 1, 2 | Start the installed app; pair it with the PC by scanning the QR code | It opens; both show each other online | Pass |
| 5 | Open a date field, then a time field | The pickers open as sheets; back closes them |  Pass |
| 37 | Scan a code (camera permission), open menus, use the back button | Asked once; menus open; back closes what is open | Pass |
| 36 | Type in the add form and in a note with the keyboard open | Nothing cut off or covered | Pass |
| 31 | With "Sync in the background" on, swipe its notification away, wait ten minutes | It stays away | Pass |
| 13, 15 | Import a calendar from an `https` link, then **Refresh** it | Preview with counts, one color; "Nothing new.", nothing doubled | |
| 24 | With the WebUntis tab loaded once: flight mode, open it again | The saved week, with when it was fetched | Pass |

## 2. Overnight (30)

Charge to full, switch "Sync in the background" on, add a task with a reminder for the next
morning, unplug, leave it. In the morning: did it ring on time, is the sync notification still
there, and how much battery did Homeroom use (Android's battery settings)? This is the only
test of whether Samsung leaves the app alone; the scripts only simulate sleep.

Extra info: Begin charged to 84%, battery saver on, added task 9:30h ahead, wifi enabled the whole night, bluetooth and mobile disabled
Result: Charge remaining 79%, reported usage by android 0.3% for 4m on screen, notification arrived

## 3. WebUntis, on a school day (19–23, 48)

Log in on the PC (19), look at your week, the class week and single days (20, 21), check the
line at the current time (22), send the login to the phone (23). For 48, open a holiday week.
Use your own login by hand only; no script logs in.

## 4. PC (32, 33)

"Keep running", close the window: stays in the tray, still rings and syncs. "Start at login",
log out and in: it is running.

## 5. Needs something else

- **47:** import a real calendar each from Outlook, Google and Apple; compare times, whole
  days and left-out dates with the original.
- **49:** a Windows computer: do 1 to 12 there, with a restart in between.
- **38 on the phone:** revoke the phone from the PC. Do this **last**: the phone then needs
  its app data cleared before it can pair again.

## 6. Could still be automated

| # | How | Catch |
|---|---|---|
| 13, 15 | The script takes a calendar link you give it | It must be a real `https` link |
| 42, 43 | Set the time zone and clock over USB | Unsure whether the phone allows it; try first |
| 31 | Open the notification shade and swipe | Breaks easily; faster by hand |

**Suggested:** try 42 and 43 by script, as they check the reminder fixes (D13–D15) and are
fiddly by hand. Do the rest by hand.
