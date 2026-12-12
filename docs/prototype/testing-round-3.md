# Testing, round 3

Rebuild all three (`scripts/build-all.sh`) and install as before.

| # | Do | Expect | Result |
|---|---|---|---|
| 1 | All devices: add a weekly event with a long name | Name on top, date and "Weekly" underneath | Works |
| 2 | Phone: *Pair: enter code*, type something, **Cancel**, open again | Field is empty | Works |
| 3 | PC and laptop: type an event time | Hour box jumps to the minute box after two digits | Works |
| 4 | All devices: look at dates and times | Written as that system writes them, e.g. 24.12.2026 | Windows works (dd/mm/YYYY); Linux doesnt work, but i think i dont have the right settings/variables set; android also uses mm/dd/YYYY but maybe its my settings, since the date shows as Sat, Dec 12 everywhere and not in a xx/xx/xxxx format |
| 5 | Phone: pair while on a different network from the other device | Error next to **Pair**, mentioning the network | Works |

Extras: Limit the HH and MM inputs to logical numbers (eg not 40 in HH); when opening the camera on the phone auto scroll to it if possible so its centered on the screen

Can you also give me the ways to set my Formats on Linux and Windows
