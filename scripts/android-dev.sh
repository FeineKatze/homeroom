#!/usr/bin/env bash
# Run the app on a phone connected by USB, with live updates of the UI.
#
#   scripts/android-dev.sh            check everything, then start
#   scripts/android-dev.sh check      only check
#
# Changes to the UI show up within seconds; changes to Rust rebuild the app.
# Keep the phone on the same Wi-Fi as this computer. Honours ANDROID_HOME,
# NDK_HOME and JAVA_HOME, like build-all.sh.
set -uo pipefail
cd "$(dirname "$0")/.."

export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export NDK_HOME=${NDK_HOME:-$ANDROID_HOME/ndk/$(ls "$ANDROID_HOME/ndk" 2>/dev/null | sort -V | tail -1)}
if [ -z "${JAVA_HOME:-}" ]; then
    for java in /opt/android-studio/jbr /usr/lib/jvm/java-17-openjdk; do
        [ -x "$java/bin/java" ] && export JAVA_HOME=$java && break
    done
fi

problems=0
check() { # description, command...
    local what=$1
    shift
    if "$@" >/dev/null 2>&1; then
        echo "  ok       $what"
    else
        echo "  MISSING  $what"
        problems=$((problems + 1))
    fi
}

echo "Checking:"
check "Android SDK in $ANDROID_HOME (set ANDROID_HOME)" test -d "$ANDROID_HOME/platforms"
check "Android NDK in $ANDROID_HOME/ndk" test -d "$NDK_HOME"
check "Java (JAVA_HOME=${JAVA_HOME:-unset})" test -x "${JAVA_HOME:-/nonexistent}/bin/java"
check "Rust for the phone: rustup target add aarch64-linux-android" \
    test -d "$(rustc --print target-libdir --target aarch64-linux-android 2>/dev/null)"
check "the Android project in app/src-tauri/gen/android" test -d app/src-tauri/gen/android
check "adb" command -v adb
check "a phone: USB debugging on, and allowed on the phone" \
    bash -c 'adb devices | grep -qw device'
check "no other 'tauri android dev' running (it holds the build lock)" \
    bash -c '! pgrep -f "[t]auri android dev" >/dev/null'

if [ $problems -ne 0 ]; then
    echo "$problems thing(s) to fix first."
    exit 1
fi
[ "${1:-}" = check ] && exit 0

(cd app && { [ -d node_modules ] || npm ci; }) || exit
(cd ui && { [ -d node_modules ] || npm ci; }) || exit
# --bypass-lock: scripts/pc-dev.sh may have a dev server of its own running.
config='{"build":{"beforeDevCommand":"npm --prefix ../ui run dev -- --bypass-lock"}}'
cd app && exec npm run tauri android dev -- --host --config "$config"
