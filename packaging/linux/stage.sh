#!/usr/bin/env bash
# Puts one app with everything a desktop needs into a folder such as /usr.
#
#   stage.sh <maggi-stream|maggi-stream-lite> <path of the program> <folder>
set -euo pipefail

app=$1
program=$2
folder=$3
root=$(cd "$(dirname "$0")/../.." && pwd)
icons=$root/apps/desktop/src-tauri/icons

install -Dm755 "$program" "$folder/bin/$app"
install -Dm644 "$root/packaging/linux/$app.desktop" "$folder/share/applications/$app.desktop"
for text in LICENSE NOTICE THIRD_PARTY.md; do
    install -Dm644 "$root/$text" "$folder/share/doc/$app/$text"
done
for icon in 32x32:32x32 128x128:128x128 256x256:128x128@2x; do
    install -Dm644 "$icons/${icon#*:}.png" "$folder/share/icons/hicolor/${icon%%:*}/apps/$app.png"
done
