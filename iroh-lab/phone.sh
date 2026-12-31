#!/usr/bin/env bash
# The PC listens, the phone (on USB, with USB debugging) connects to it over iroh.
# Run once with the phone on the home Wi-Fi and once with Wi-Fi off (mobile data).
# The output is also kept in result.log. See README.md.
set -euo pipefail
cd "$(dirname "$0")"
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export NDK_HOME=${NDK_HOME:-$ANDROID_HOME/ndk/$(ls "$ANDROID_HOME/ndk" | sort -V | tail -1)}
bin=$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android24-clang
export CC_aarch64_linux_android=$bin/aarch64-linux-android24-clang
export AR_aarch64_linux_android=$bin/llvm-ar

adb get-state >/dev/null || {
    echo "no phone: connect it over USB and allow USB debugging" >&2
    exit 1
}
cargo build --release --locked
cargo build --release --locked --target aarch64-linux-android
target=${CARGO_TARGET_DIR:-target}
remote=/data/local/tmp/iroh-lab
adb push "$target/aarch64-linux-android/release/iroh-lab" $remote >/dev/null

log=$(mktemp)
"$target/release/iroh-lab" listen >"$log" &
listener=$!
# Only what this script started.
trap 'kill $listener 2>/dev/null; adb shell rm -f $remote; rm -f "$log"' EXIT
id=
for _ in $(seq 30); do
    id=$(sed -n 's/^ID //p' "$log")
    [ -n "$id" ] && break
    kill -0 $listener 2>/dev/null || break
    sleep 1
done
[ -n "$id" ] || {
    echo "the PC did not get online" >&2
    exit 1
}

{
    echo "=== $(date '+%F %T'), phone Wi-Fi: $(adb shell cmd wifi status 2>/dev/null | head -1 | tr -d '\r')"
    adb shell "RUST_LOG=${RUST_LOG:-warn} $remote connect $id" 2>&1
} | tee -a result.log
