#!/usr/bin/env bash
# Run the app on this computer with live updates of the UI, also while
# scripts/android-dev.sh runs: it has a dev server of its own.
#
#   scripts/pc-dev.sh
#
# Changes to the UI show up within seconds; changes to Rust rebuild the app.
# The data is that of the installed app, which therefore must not be running.
set -uo pipefail
cd "$(dirname "$0")/.."

if pgrep -x homeroom >/dev/null; then
    echo "Homeroom is already running: quit it first (tray icon, Quit)."
    exit 1
fi

(cd app && { [ -d node_modules ] || npm ci; }) || exit
(cd ui && { [ -d node_modules ] || npm ci; }) || exit

# Its own port and cache, beside the phone's server on 1420.
export HOMEROOM_VITE_CACHE=node_modules/.vite-pc
config='{"build":{"beforeDevCommand":"npm --prefix ../ui run dev -- --port 1430 --bypass-lock","devUrl":"http://localhost:1430"}}'
cd app && exec npm run tauri dev -- --config "$config"
