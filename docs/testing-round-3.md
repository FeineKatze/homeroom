# Testing, round 3

Rebuild all three (`scripts/build-all.sh`) and install as before.

| # | Do | Expect | Result |
|---|---|---|---|
| 1 | All devices: add a weekly event with a long name | Name on top, date and "Weekly" underneath | |
| 2 | Phone: *Pair: enter code*, type something, **Cancel**, open again | Field is empty | |
| 3 | PC and laptop: type an event time | Hour box jumps to the minute box after two digits | |
| 4 | All devices: look at dates and times | Written as that system writes them, e.g. 24.12.2026 | |
| 5 | Phone: pair while on a different network from the other device | Error next to **Pair**, mentioning the network | |
