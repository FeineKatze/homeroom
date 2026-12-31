#!/bin/sh
# Cargo's RUSTC_WRAPPER for scripts/build-all.sh: keeps the builder's folders (and with
# them the user name) out of the programs. A wrapper, because setting RUSTFLAGS would
# replace the flags Tauri sets for Android.
rustc=$1
shift
exec "$rustc" "$@" "--remap-path-prefix=$HOME=/build"
