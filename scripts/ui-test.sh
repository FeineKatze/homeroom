#!/usr/bin/env bash
# Start test copies of the app on a hidden screen, drive them through the steps of
# docs/testing-homeroom.md, and keep the results in out/ui-test/. It touches
# neither your data nor your keyring: see docs/plans/pc-ui-tests.md.
#
#   scripts/ui-test.sh           all steps
#   scripts/ui-test.sh two       those with two copies (or "one")
#   scripts/ui-test.sh 9 p50     only these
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

# A D-Bus of its own that can start nothing: no keyring, no portals.
cat >"$tmp/bus.conf" <<BUS
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=$tmp/runtime</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
BUS

# Without WAYLAND_DISPLAY and DISPLAY nothing can show on your screen.
env -u WAYLAND_DISPLAY -u DISPLAY \
    XDG_RUNTIME_DIR="$tmp/runtime" XDG_DATA_HOME="$tmp/share" \
    XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" \
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 \
    NO_AT_BRIDGE=1 GTK_USE_PORTAL=0 GIO_USE_VFS=local \
    timeout 1200 dbus-run-session --config-file="$tmp/bus.conf" -- cage -- \
    node "$root/scripts/ui-test/run.mjs" "$root/target/debug/homeroom" "$tmp" "$out" "$@" \
    >"$out/output.log" 2>&1
echo "exit $?" >>"$out/output.log"

cat "$out/results.log" 2>/dev/null || tail -n 25 "$out/output.log"
echo "Results in $out"
