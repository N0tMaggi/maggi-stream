#!/usr/bin/env bash
# Starts an installed app on a virtual screen and takes a picture of its window.
#
#   tools/try-linux-package.sh <program> <picture.png>
#
# Needs Xvfb, openbox, xdotool and ImageMagick.
set -euo pipefail

program=$1
picture=$2
name=$(basename "$program")
mkdir -p "$(dirname "$picture")"

home=$(mktemp -d)
export HOME=$home XDG_CONFIG_HOME=$home/config XDG_DATA_HOME=$home/data XDG_CACHE_HOME=$home/cache
export DISPLAY=:96 LANG=C.UTF-8
unset WAYLAND_DISPLAY
started=()
# The next run uses the same screen, so this one has to be gone.
trap 'kill "${started[@]}" 2>/dev/null || true; wait; rm -rf "$home"' EXIT
start() { "$@" & started+=($!); }

# Without -noreset the screen starts over when the first xdotool is done.
start Xvfb :96 -screen 0 1600x1000x24 -nolisten tcp -noreset
until xdotool getdisplaygeometry >/dev/null 2>&1; do sleep 0.2; done
start openbox
start "$program"
app=$!

window=
for _ in $(seq 60); do
    kill -0 "$app" || { echo "$name ended by itself" >&2; exit 1; }
    window=$(xdotool search --onlyvisible --class "^$name\$" | tail -1) && [ -n "$window" ] && break
    sleep 0.5
done
[ -n "$window" ] || { echo "$name shows no window" >&2; exit 1; }

# An empty window has only a handful of colours.
for _ in $(seq 20); do
    sleep 1
    kill -0 "$app"
    import -window root "$picture"
    colors=$(identify -format %k "$picture")
    [ "$colors" -gt 100 ] && break
done
echo "$name: window $window, $colors colours"
[ "$colors" -gt 100 ]
