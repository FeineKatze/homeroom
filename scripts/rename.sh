#!/usr/bin/env bash
# Change the app's name: scripts/rename.sh "New Name"
#
# Changes what people see and the program names. The app ID stays, so data and
# pairings are kept. The current name is read from tauri.conf.json.
set -euo pipefail
cd "$(dirname "$0")/.."

new=${1:-}
if ! [[ $new =~ ^[A-Za-z][A-Za-z0-9\ ]*$ ]]; then
    echo "usage: scripts/rename.sh \"New Name\"   (letters, digits and spaces)" >&2
    exit 2
fi
old=$(sed -n 's/.*"productName": "\(.*\)",/\1/p' app/src-tauri/tauri.conf.json)
slug() { tr 'A-Z ' 'a-z-' <<<"$1"; }

files=(
    app/src-tauri/tauri.conf.json
    ui/index.html
    legacy-ui/index.html
    app/src-tauri/gen/android/app/src/main/res/values/strings.xml
    cli/Cargo.toml
    cli/src/main.rs
    scripts/build-all.sh
    .github/workflows/build.yml
    .github/workflows/release.yml
    README.md
)
# Whole words only, so that a name inside another word is left alone.
sed -i "s/\b$old\b/$new/g; s/\b$(slug "$old")\b/$(slug "$new")/g" "${files[@]}"
echo "$old -> $new. Check 'git diff', then rebuild."
