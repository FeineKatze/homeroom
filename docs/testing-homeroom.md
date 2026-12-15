# Testing Homeroom

Stop `tauri android dev`, then `scripts/build-all.sh test linux windows android`
and install. Homeroom is a new app: it starts empty, and you pair again. Do not
run the old prototype at the same time; both use the same network port.

| # | Do | Expect | Result |
|---|---|---|---|
| 1 | Install on all three and open | Named Homeroom, starts without errors | |
| 2 | Debug log, first lines | Private key and data key both `OS keystore`, no red warning | |
| 3 | Pair all three | Pairs, including by QR on the phone | |
| 4 | Restart each device | Data still there, peers reconnect | |
| 5 | Add a task with a date, repeating *Daily* | Today's date listed; tick it and tomorrow's appears | |
| 6 | Sync it to another device | Same dates ticked | |
| 7 | Add a weekly event; tap **skip** on one date | That date disappears everywhere | |
| 8 | Delete a series (two clicks on ✕) | All its dates disappear | |
| 9 | Two devices offline: tick different dates of one task, reconnect | Both ticks on both | |
| 10 | Linux only: lock the keyring, then start the app | It refuses to start; unlock and it opens with all data | |

## Live development on a phone

Phone on USB with USB debugging on, on the same Wi-Fi as the computer, then:

```
scripts/android-dev.sh
```

It checks the Android setup first and says what is missing. `check` as an
argument only checks. UI changes appear within seconds. If the app stays blank,
the firewall may block ports 1420 and 1421.
