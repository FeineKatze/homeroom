Put both devices on the same Wi-Fi and open *Devices* on each. Show the code on one, then
scan it (Android) or paste it on the other. From then on they sync by themselves.

A code works once and expires after five minutes. Anyone who sees it can use it first, so
don't show it around.

## Away from home

Install [Tailscale](https://tailscale.com) on both devices and sign in to the same account.
Pair or connect them once while it is running, so each learns the other's address. Guest
and school Wi-Fi often stop devices from seeing each other; Tailscale gets around that too.

## If they don't find each other

- Allow UDP 47600 (sync) and UDP 5353 (finding each other) through the firewall, for
  example `sudo ufw allow 47600/udp && sudo ufw allow 5353/udp`.
- Add the other device's address under *Devices → Addresses → Add address*.

## A lost device

Use *Revoke* on one of your others. The lost device keeps the data it already had, but gets
nothing new. *Unpair* only removes the entry on the device you do it on.

## WebUntis

The timetable is off to begin with. Switch it on under *Settings → Extras*, then enter your
school and login. (In 0.2.0 the login fields are in Settings without a switch.)
