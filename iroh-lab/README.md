# iroh experiment

Can the PC and the phone reach each other over the internet with
[iroh](https://www.iroh.computer/), and do they connect directly or only through a relay?
Apart from the app: nothing here touches it or its data.

```sh
iroh-lab/phone.sh        # needs the phone on USB
```

It builds the program for both, starts it on the PC and lets the phone connect. Run it with
the phone on the home Wi-Fi, then with Wi-Fi off (mobile data), which is the real test.
Tailscale should be off on both, or a "direct" path may just be Tailscale.

Needs Rust for Android (`rustup target add aarch64-linux-android`) and the Android NDK, as
`scripts/build-all.sh` does.

The output (also in `result.log`) shows the time to connect, each ping with the path it took
(`relay` or `direct`), the time to send 4 MiB and a `RESULT` line. It contains your IP
addresses, so do not publish it.

It uses the public relays and address lookup run by iroh's makers. They cannot read the
data, but see which addresses connect. Each start makes a new ID.

`cargo test` checks the exchange between two endpoints on one machine, without any server.

## Not covered

- How the app itself would behave: here the program runs from a shell on the phone, not as
  an app, and Android may treat an app in the background differently.
- Mobile data of other providers, and school or guest Wi-Fi: run it there too.
