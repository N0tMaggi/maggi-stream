#!/usr/bin/env bash
# Uses the Lite edition on Linux like a person would and takes screenshots.
#
#   tools/try-lite-linux.sh <path of the app> <folder for the screenshots>
#
# Runs on a virtual screen with its own home folder. Needs: Xvfb, openbox, picom,
# xdotool, xclip, xrdb, setxkbmap, ImageMagick, mpv, ffmpeg, node, python3 with Pillow.
set -euo pipefail

app=$(realpath "$1")
mkdir -p "$2"
shots=$(realpath "$2")
cd "$(dirname "$0")/.."

home=$(mktemp -d)
export HOME=$home XDG_CONFIG_HOME=$home/config XDG_DATA_HOME=$home/data XDG_CACHE_HOME=$home/cache
export LANG=${LANG_TO_TRY:-de_DE.UTF-8} LC_ALL=${LANG_TO_TRY:-de_DE.UTF-8} DISPLAY=:97
unset WAYLAND_DISPLAY
# There may be no sound card.
echo 'pcm.!default null' >"$home/.asoundrc"
jobs_started=()
trap 'kill "${jobs_started[@]}" 2>/dev/null || true; rm -rf "$home"' EXIT
start() { "$@" & jobs_started+=($!); }

start Xvfb :97 -screen 0 1600x1000x24 -nolisten tcp
sleep 1
start openbox
[ -n "${NO_COMPOSITOR:-}" ] || start picom --backend xrender --config /dev/null
MOCK_JELLYFIN_PORT=8197 start node tools/mock-jellyfin/src/main.ts
start python3 tools/large-library.py 8197 8198 1500
# The first start of the mock makes its films, which takes minutes.
until curl -sf http://127.0.0.1:8197/System/Info/Public >/dev/null; do sleep 1; done

open() {
    "$app" 2>>"$shots/errors.txt" &
    pid=$!
    jobs_started+=("$pid")
    sleep 3
    window=$(xdotool search --onlyvisible --class maggi-stream-lite | head -1)
}
place() { echo "place $1: $(xdotool getwindowgeometry --shell "$window" | head -5 | tail -4 | xargs)"; }
open

shot() { sleep "${2:-0.7}"; import -window root "$shots/$1.png"; echo "shot $1"; }
at() { xdotool mousemove --window "$window" "$1" "$2"; sleep 0.15; }
click() { at "$1" "$2"; xdotool click "${3:-1}"; sleep 0.3; }
type() { xdotool type --delay 15 "$1"; }
key() { xdotool key "$@"; sleep 0.2; }
memory() {
    # Kilobytes: shared parts by their share, then what only this process has.
    # Then the work of the processor since the start, in hundredths of a second.
    awk -v name="$1" '/^Pss:/ {pss=$2} /^Private/ {own+=$2} /^Rss:/ {rss=$2}
        END {printf "memory %-10s rss %d pss %d private %d KB", name, rss, pss, own}' "/proc/$pid/smaps_rollup"
    awk '{print ", processor", $14 + $15}' "/proc/$pid/stat"
}

shot welcome
memory welcome
click 590 457
type "http://127.0.0.1:8198"
shot address
key Return
sleep 2
click 590 398
type demo
key Tab
type demo
shot sign-in
key Return
shot home 4
sleep 2
memory start

click 120 122
shot library 3
at 700 500
for _ in $(seq 60); do xdotool click 5; sleep 0.04; done
shot library-scrolled 2
for _ in $(seq 400); do xdotool click 5; sleep 0.02; done
memory scrolling
sleep 2.5
memory scrolled
shot library-deep 1

click 500 28
type "Größe"
shot search-umlauts
key ctrl+a
printf 'Straße 日本 😀' | xclip -selection clipboard
key ctrl+v
shot search-pasted
key ctrl+a BackSpace
type copper
shot search 2
key Escape

click 120 198
shot settings 1

click 120 84
sleep 1
click 480 290
shot detail 2
click 120 84
sleep 1
click 374 292
shot player 6
memory playing
at 600 400
at 620 420
shot player-controls 0.5
click 620 420 3
shot player-menu
key Escape
key Right
at 600 300
shot player-seek 1
key f
shot fullscreen 2
at 700 400
shot fullscreen-controls 0.5
key f
key i
shot player-stats 2
key j j

# The controls follow the window and never cover other programs.
at 700 28
xdotool mousedown 1; sleep 0.2
xdotool mousemove_relative -- 30 20; sleep 0.2; xdotool mousemove_relative -- 70 60; sleep 0.3
xdotool mouseup 1
sleep 0.5
at 600 400
shot player-moved 0.5
"$app" 2>>"$shots/errors.txt" &
other=$!
shot player-behind 3
kill "$other"
sleep 1
xdotool windowactivate --sync "$window"
at 610 420
shot player-again 0.5
key Escape
sleep 1
key Escape
shot after-player 2
sleep 2
memory after

place start
at 900 28
xdotool mousedown 1; sleep 0.2
xdotool mousemove_relative -- -30 20; sleep 0.2; xdotool mousemove_relative -- -70 30; sleep 0.3
xdotool mouseup 1; sleep 0.5
place moved
at 800 28; xdotool click --repeat 2 --delay 80 1; sleep 0.7
place maximized
shot maximized
at 800 28; xdotool click --repeat 2 --delay 80 1; sleep 0.7
place restored
at 1178 758
xdotool mousedown 1; sleep 0.2
xdotool mousemove_relative -- -200 -100; sleep 0.2; xdotool mousemove_relative -- -200 -100; sleep 0.3
xdotool mouseup 1; sleep 0.5
place resized
shot small 1

# The sign-in is still there after the end.
key alt+F4
timeout 10 tail --pid="$pid" -f /dev/null
wait "$pid"
echo "ended without an error"
stat -c 'sign-in %a %s bytes' "$XDG_DATA_HOME"/*/*.json 2>/dev/null || find "$home" -name '*.json' | sed "s|$home|home|"
# From now on the server has to convert.
mkdir -p "$XDG_CONFIG_HOME/maggi-stream-lite"
echo '{"max_bitrate": 2000000}' >"$XDG_CONFIG_HOME/maggi-stream-lite/settings.json"
open
shot second-start 3

# Goes on in the middle of a converted film. The mock converts all of it first.
click 299 544
sleep 20
at 600 400
at 620 420
shot converted 0.5
key Right Right
sleep 4
at 600 300
at 620 320
shot converted-seek 0.5
key Escape
sleep 2

# A German keyboard with dead keys, AltGr and the number pad.
setxkbmap de
sleep 0.5
click 500 28
key dead_acute e dead_circumflex o adiaeresis at EuroSign Num_Lock KP_7
shot keyboard
key Escape

# The user makes everything larger while the app runs.
echo 'Xft.dpi: 144' | xrdb -merge
shot larger 2
key alt+F4
wait "$pid"
[ ! -s "$shots/errors.txt" ]
