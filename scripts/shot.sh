#!/usr/bin/env bash
# Headless screenshot of tidal-app on fake data: Xvfb + Mesa lavapipe (no GPU needed).
#
# Usage: scripts/shot.sh <output.png> [home|search|album]
#   home   (default) screenshot of the Home page, nothing else.
#   search types "grav" into the search box (Ctrl+F to focus it first).
#   album  clicks the first album card on the Home page.
#
# Must run inside the devShell (direnv exec . scripts/shot.sh ...).

set -euo pipefail

out="${1:?usage: scripts/shot.sh <output.png> [home|search|album]}"
page="${2:-home}"
display_num="${TIDAL_SHOT_DISPLAY:-93}"
display=":${display_num}"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

cargo build

xvfb_pid=""
app_pid=""
cleanup() {
  [ -n "$app_pid" ] && kill "$app_pid" 2>/dev/null || true
  [ -n "$xvfb_pid" ] && kill "$xvfb_pid" 2>/dev/null || true
}
trap cleanup EXIT

Xvfb "$display" -screen 0 1280x800x24 &
xvfb_pid=$!
sleep 2

DISPLAY="$display" WAYLAND_DISPLAY= ./target/debug/tidal-app &
app_pid=$!
sleep 5

case "$page" in
  home) ;;
  search)
    DISPLAY="$display" xdotool key ctrl+f
    sleep 1
    DISPLAY="$display" xdotool type --delay 50 "grav"
    sleep 1
    ;;
  album)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    ;;
  *)
    echo "unknown page: $page (want home, search or album)" >&2
    exit 1
    ;;
esac

mkdir -p "$(dirname "$out")"
DISPLAY="$display" xwd -root -display "$display" | magick xwd:- "$out"
echo "wrote $out"
