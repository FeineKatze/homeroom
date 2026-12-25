#!/usr/bin/env bash
# Start a test copy of the app on a hidden screen, drive it, and keep what it
# showed in out/ui-test/. It touches neither your data nor your keyring: see
# docs/plans/pc-ui-tests.md.
#
#   scripts/ui-test.sh
set -uo pipefail
cd "$(dirname "$0")/.."
root=$PWD

for tool in cage WebKitWebDriver dbus-run-session node; do
    command -v "$tool" >/dev/null || { echo "$tool is not installed"; exit 1; }
done

(cd app && { [ -d node_modules ] || npm ci; }) || exit
(cd ui && { [ -d node_modules ] || npm ci; }) || exit
(cd app && npm run tauri build -- --debug --no-bundle) || exit

out=$root/out/ui-test
rm -rf "$out" && mkdir -p "$out" || exit

# Everything the copy writes goes here, and goes away afterwards.
tmp=$(mktemp -d) || exit
trap 'rm -rf "$tmp"' EXIT
mkdir -m 700 "$tmp/runtime"
mkdir "$tmp/data" "$tmp/share" "$tmp/config" "$tmp/cache"

# Without WAYLAND_DISPLAY and DISPLAY nothing can show on your screen.
env -u WAYLAND_DISPLAY -u DISPLAY \
    XDG_RUNTIME_DIR="$tmp/runtime" XDG_DATA_HOME="$tmp/share" \
    XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" \
    SCHOOLAPP_DATA_DIR="$tmp/data" SCHOOLAPP_PORT=45999 \
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 \
    timeout 120 dbus-run-session -- cage -- \
    node "$root/scripts/ui-test/trial.mjs" "$root/target/debug/homeroom" "$out" \
    >"$out/output.log" 2>&1
echo "exit $?" >>"$out/output.log"

# Which files the copy made, to see whether it needed a keystore.
ls "$tmp/data" >"$out/data-files.log"

tail -n 25 "$out/output.log"
echo "Results in $out"
