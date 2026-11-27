#!/usr/bin/env bash
# Headless screenshot of dunlin on fake data: Xvfb + Mesa lavapipe (no GPU needed).
#
# Usage: scripts/shot.sh <output.png> [home|search|album|artist|playlist|collection|login|login-device] \
#          [--fake-login-state <name>] [--fake-delay-ms <ms>] [--fake-fail] [--theme <name>]
#   home          (default) screenshot of the Home page, nothing else.
#   search        types "grav" into the search box (Ctrl+F to focus it first).
#   album         clicks the first album card on the Home page.
#   artist        clicks the first album's artist link on the Home page.
#   playlist      clicks the first playlist in the sidebar.
#   collection    clicks "My Collection" in the sidebar.
#   login         the logged-out login screen (primary/secondary sign-in buttons).
#   login-device  the device-code screen (link + code + copy button).
#   --fake-login-state <name> overrides the fake session's starting state (one of
#     logged-out, awaiting-browser, awaiting-device-code, failed, logged-in); without it,
#     home/search/album/collection use logged-in, login uses logged-out, login-device uses
#     awaiting-device-code.
#   --fake-delay-ms <ms>  delays every fake catalog/library call, to screenshot the
#     Loadable::Loading state (hidden app flag; pair with a short sleep below the delay).
#   --fake-fail  fails every fake catalog/library call, to screenshot the
#     Loadable::Failed + Retry state (hidden app flag).
#   --theme <name>  dark, light or system (default: dark, so screenshots are
#     deterministic regardless of the headless display's reported appearance).
#
# Must run inside the devShell (direnv exec . scripts/shot.sh ...).

set -euo pipefail

out="${1:?usage: scripts/shot.sh <output.png> [home|search|album|collection|login|login-device] [options]}"
page="${2:-home}"
display_num="${TIDAL_SHOT_DISPLAY:-93}"
display=":${display_num}"

case "$page" in
  home | search | album | artist | playlist | collection) fake_login_state="logged-in" ;;
  login) fake_login_state="logged-out" ;;
  login-device) fake_login_state="awaiting-device-code" ;;
  *)
    echo "unknown page: $page (want home, search, album, artist, playlist, collection, login or login-device)" >&2
    exit 1
    ;;
esac

fake_delay_ms=""
fake_fail=""
theme="dark"
shift $(( $# < 2 ? $# : 2 ))
while [ $# -gt 0 ]; do
  case "$1" in
    --fake-login-state)
      fake_login_state="${2:?--fake-login-state needs a value}"
      shift 2
      ;;
    --fake-delay-ms)
      fake_delay_ms="${2:?--fake-delay-ms needs a value}"
      shift 2
      ;;
    --fake-fail)
      fake_fail="1"
      shift
      ;;
    --theme)
      theme="${2:?--theme needs a value}"
      shift 2
      ;;
    *)
      echo "unknown option: $1" >&2
      exit 1
      ;;
  esac
done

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

app_args=(--fake --fake-login-state "$fake_login_state" --theme "$theme")
[ -n "$fake_delay_ms" ] && app_args+=(--fake-delay-ms "$fake_delay_ms")
[ -n "$fake_fail" ] && app_args+=(--fake-fail)

DISPLAY="$display" WAYLAND_DISPLAY= ./target/debug/dunlin "${app_args[@]}" &
app_pid=$!
sleep 5

case "$page" in
  home | login | login-device) ;;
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
  artist)
    DISPLAY="$display" xdotool mousemove --sync 293 259 click 1
    sleep 1
    ;;
  playlist)
    DISPLAY="$display" xdotool mousemove --sync 113 255 click 1
    sleep 1
    ;;
  collection)
    DISPLAY="$display" xdotool mousemove --sync 100 167 click 1
    sleep 1
    ;;
esac

mkdir -p "$(dirname "$out")"
DISPLAY="$display" xwd -root -display "$display" | magick xwd:- "$out"
echo "wrote $out"
