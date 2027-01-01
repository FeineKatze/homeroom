#!/usr/bin/env bash
# Runs steps of docs/testing-homeroom.md on the phone plugged in over USB. It
# builds the debug app, installs it over the installed one (the data stays) and
# drives it.
#
#   scripts/phone-test.sh            all steps
#   scripts/phone-test.sh 40         only these
#   SKIP_BUILD=1 scripts/phone-test.sh 40    with the app already on the phone
#
# Do not touch the phone while this runs, except to unlock it when asked: 44 and
# 45 put it to sleep, 27 restarts it. 28 pairs it with a copy on this computer,
# so both need the same Wi-Fi. All steps take about half an hour after the
# build. Results are in out/phone-test/.
set -u
cd "$(dirname "$0")/.." || exit

for tool in adb node npm; do
    command -v "$tool" >/dev/null || { echo "missing: $tool"; exit 1; }
done
if [ "$(adb devices | grep -cw device)" != 1 ]; then
    echo "Plug in exactly one phone, with USB debugging on and allowed."
    exit 1
fi

if [ -z "${SKIP_BUILD:-}" ]; then
    (cd app && npm run tauri android build -- --debug --apk --target aarch64) || exit
    apk=$(find app/src-tauri/gen/android/app/build/outputs/apk -name '*debug*.apk' -printf '%T@ %p\n' | sort -rn | head -1 | cut -d' ' -f2-)
    [ -n "$apk" ] || { echo "no debug APK was built"; exit 1; }
    adb install -r "$apk" || {
        echo "Not installed. Nothing was removed from the phone."
        echo "A different signing key needs the old app uninstalled, which erases its data: your call."
        exit 1
    }
fi

cargo build -q -p homeroom-cli || exit

out=out/phone-test
rm -rf "$out"
mkdir -p "$out"
tmp=$(mktemp -d) || exit
trap 'rm -rf "$tmp"' EXIT
node scripts/phone-test/run.mjs "$out" "$tmp" target/debug/homeroom-cli "$@"
