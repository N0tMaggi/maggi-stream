#!/usr/bin/env bash
# Plays a film from the test server with an installed app.
#
#   tools/play-linux-package.sh <program> <folder for the pictures>
#
# What it needs is in tools/try-linux.ts and tools/try-lite-linux.sh.
set -euo pipefail

program=$(realpath -s "$1")
mkdir -p "$2"
shots=$(realpath "$2")
cd "$(dirname "$0")/.."

if [ "$(basename "$program")" = maggi-stream-lite ]; then
    LANG_TO_TRY=C.UTF-8 exec tools/try-lite-linux.sh "$program" "$shots"
fi

node tools/mock-jellyfin/src/main.ts &
trap 'kill %1' EXIT
until curl -sf http://127.0.0.1:8097/System/Info/Public > /dev/null; do sleep 1; done
export program shots
xvfb-run -a -s "-screen 0 1600x900x24 -dpi 96" dbus-run-session -- bash -c '
    openbox &
    sleep 1
    [ -z "${TEXT_DPI:-}" ] || echo "Xft.dpi: $TEXT_DPI" | xrdb -merge
    picom --backend xrender &
    compositor=$!
    sleep 2
    node tools/try-linux.ts "$program" "$shots" "$compositor"'
