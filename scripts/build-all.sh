#!/usr/bin/env bash
# Build every platform and collect the results in out/.
#
#   scripts/build-all.sh                     linux, windows and android
#   scripts/build-all.sh android             just one (or several)
#   scripts/build-all.sh test linux          run the tests first
#
# UI=legacy builds the archived frontend in legacy-ui/ instead of ui/. Its app
# files get "-legacy" in their names, so that both kinds can sit in out/.
# Honours ANDROID_HOME, NDK_HOME and JAVA_HOME if set.
set -uo pipefail
cd "$(dirname "$0")/.."
root=$PWD
target_dir=${CARGO_TARGET_DIR:-$root/target}
# No paths of this computer in the programs: Rust through the wrapper, C through CFLAGS.
export RUSTC_WRAPPER=$root/scripts/rustc-remap.sh
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
targets=("$@")
[ ${#targets[@]} -eq 0 ] && targets=(linux windows android)

have_std() { [ -d "$(rustc --print target-libdir --target "$1" 2>/dev/null)" ]; }
need() {
    echo "  missing: $1"
    return 1
}

ui_dir=ui
config=()
# Appended to the names of the app files in out/.
suffix=
if [ "${UI:-}" = legacy ]; then
    ui_dir=legacy-ui
    config=(--config "$root/legacy-ui/tauri.legacy.conf.json")
    suffix=-legacy
fi

frontend() {
    local dir
    for dir in app "$ui_dir"; do
        (cd "$dir" && { [ -d node_modules ] || npm ci; }) || return
    done
}

build_test() {
    cargo test --locked || return
    # Fails if ui/src/api/bindings.ts no longer matches the Rust types.
    cargo test --locked -p school-app --features typegen || return
    frontend && (cd ui && npm run lint && npm test)
}

build_linux() {
    frontend || return
    cargo build --release --locked -p school-cli || return
    (cd app && npm run tauri build -- --no-bundle "${config[@]}") || return
    mkdir -p out/linux
    cp "$target_dir/release/homeroom-cli" out/linux/ &&
        cp "$target_dir/release/homeroom" "out/linux/homeroom$suffix"
}

build_windows() {
    local t=x86_64-pc-windows-gnu
    command -v x86_64-w64-mingw32-gcc >/dev/null || need "mingw-w64-gcc (sudo pacman -S mingw-w64-gcc)" || return
    have_std $t || need "Rust for Windows (rustup target add $t)" || return
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
    frontend || return
    cargo build --release --locked --target $t -p school-cli || return
    (cd app && npm run tauri build -- --target $t --no-bundle "${config[@]}") || return
    mkdir -p out/windows
    cp "$target_dir/$t/release/"{homeroom-cli.exe,WebView2Loader.dll} out/windows/ &&
        cp "$target_dir/$t/release/homeroom.exe" "out/windows/homeroom$suffix.exe"
}

build_android() {
    export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
    [ -d "$ANDROID_HOME/ndk" ] || need "Android NDK in $ANDROID_HOME (set ANDROID_HOME)" || return
    export NDK_HOME=${NDK_HOME:-$ANDROID_HOME/ndk/$(ls "$ANDROID_HOME/ndk" | sort -V | tail -1)}
    if [ -z "${JAVA_HOME:-}" ]; then
        for java in /opt/android-studio/jbr /usr/lib/jvm/java-17-openjdk; do
            [ -x "$java/bin/java" ] && export JAVA_HOME=$java && break
        done
    fi
    have_std aarch64-linux-android || need "Rust for Android (rustup target add aarch64-linux-android)" || return
    if pgrep -f 'tauri android dev' >/dev/null; then
        need "nothing, but stop 'tauri android dev' first: it holds the build lock" || return
    fi
    frontend || return
    # A release app needs our own key to be installable (docs/android-release.md).
    local variant=release name="homeroom$suffix.apk" flags=()
    if [ ! -f "$HOME/.android/homeroom-keystore.properties" ]; then
        echo "  no release key: building a debug APK (docs/android-release.md)"
        variant=debug name="homeroom$suffix-debug.apk" flags=(--debug)
    fi
    (cd app && npm run tauri android build -- "${flags[@]}" --apk --target aarch64 "${config[@]}") || return
    local apk=app/src-tauri/gen/android/app/build/outputs/apk/universal/$variant/app-universal-$variant.apk
    # This APK is given to others. (A count, as grep -q would break the pipe.)
    local found
    found=$(unzip -p "$apk" 'lib/*' | grep -aoF "$HOME" | wc -l)
    if [ "$variant" = release ] && [ "$found" -ne 0 ]; then
        echo "  $found paths under $HOME are still in the APK: not copied to out/"
        return 1
    fi
    mkdir -p out/android
    cp "$apk" "out/android/$name"
}

results=()
failed=0
for target in "${targets[@]}"; do
    case $target in
    test | linux | windows | android) ;;
    *)
        echo "unknown target: $target (test, linux, windows, android)" >&2
        exit 2
        ;;
    esac
    echo "=== $target"
    # A subshell, so one platform's settings and failures stay its own.
    if ("build_$target"); then
        results+=("ok      $target")
    else
        results+=("FAILED  $target")
        failed=1
    fi
done

echo
printf '%s\n' "${results[@]}"
[ -d out ] && find out -type f | sort
exit $failed
