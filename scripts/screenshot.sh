#!/usr/bin/env bash
# Launch the app on a virtual X display and capture it. Usage: screenshot.sh <binary> <out-dir>
# Fails if the app exits early.
set -euo pipefail
bin=$(realpath "$1"); out=$(mkdir -p "$2" && realpath "$2")
export HOME=$(mktemp -d)
cat > /tmp/shot.sh <<'INNER'
set -euo pipefail
"$1" >"$2/app.log" 2>&1 &
app=$!
sleep 8
kill -0 "$app" || { cat "$2/app.log"; exit 1; }
win=$(xdotool search --sync --name '^SFSymbols$' | head -1)
shot() { sleep 2; import -window root "$2/$1.png"; }
xdotool mousemove 1100 24
shot library "$2"
# Pointer-free views are reached with keyboard shortcuts where the build has them.
xdotool windowactivate --sync "$win" 2>/dev/null || xdotool windowfocus "$win" || true
xdotool key ctrl+2; shot studio "$2"
xdotool key ctrl+comma; shot settings "$2"
xdotool key ctrl+1
xdotool key ctrl+f; xdotool type --delay 60 heart; xdotool key Return; sleep 1; xdotool key ctrl+d Right; shot search "$2"
xdotool key Escape
xdotool windowsize "$win" 900 580; shot narrow "$2"
kill "$app"
INNER
xvfb-run -a -s "-screen 0 1280x720x24" bash /tmp/shot.sh "$bin" "$out"
