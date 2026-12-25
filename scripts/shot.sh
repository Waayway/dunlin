#!/usr/bin/env bash
# Headless screenshot of dunlin on fake data: Xvfb + Mesa lavapipe (no GPU needed).
#
# Usage: scripts/shot.sh <output.png> \
#          [home|search|album|artist|playlist|playing|seeking|collection|queue|track-menu| \
#           playlist-submenu|new-playlist|lyrics|lyrics-plain|history|history-top| \
#           settings|settings-bottom|text-input|login|login-device] \
#          [--fake-login-state <name>] [--fake-delay-ms <ms>] [--fake-fail] [--theme <name>] \
#          [--fake-player-playing] [--fake-player-error] [--fake-player-buffering] \
#          [--fake-player-long-title] [--width <px>]
#   home          (default) screenshot of the Home page, nothing else.
#   search        types "grav" into the search box (Ctrl+F to focus it first).
#   album         clicks the first album card on the Home page.
#   artist        clicks the first album's artist link on the Home page.
#   playlist      clicks the first playlist in the sidebar (single-image cover).
#   playlist-sort-menu  opens the first sidebar playlist, then its sort pill: the sort
#                 menu with every field that list has data for.
#   playlist-sorted  as playlist-sort-menu, then picks "Title": the rows A to Z and the
#                 pill reading "Title up-arrow".
#   playlist-mosaic  clicks "Commute Static" (no playlist-level cover): a 2x2 mosaic
#                 of its first four distinct track covers.
#   playlist-numbers  clicks "Current obsessions" (103 fixture tracks): row numbers up
#                 to 3 digits, to check the number column's alignment.
#   playlist-ai   --fake-open-playlist-ai's "Deep Focus" playlist (phase 6h): mixes
#                 AI-flagged and ordinary tracks, including one AI track with a
#                 deliberately long title — proves the AI badge, the explicit badge and
#                 a long truncated title all coexist with the row's trailing columns
#                 still aligned. No click sequence (so it is reliable at every --width).
#   album-ai      --fake-open-album-ai's "Analog Ghosts" album page (phase 6h), the one
#                 fixture album flagged AI: header badge and every track row's badge.
#                 No click sequence either.
#   mixed-script  --fake-open-mixed-script's "World Mix" album page (phase 20a): six
#                 track titles, one per script (Latin, Cyrillic, Greek, Vietnamese,
#                 Japanese, Arabic), proving the type scale and a row's fixed-width
#                 trailing columns hold up outside Latin text. No click sequence.
#   playing       as album, then clicks the first track row so the player bar is live.
#   seeking       as playing, then clicks ~70% along the seek bar (proves seek works).
#   player-paused   as playing, then clicks the play/pause button again (the paused icon).
#   player-shuffle  as playing, then clicks the shuffle button once (plain shuffle, the
#                 crossing arrows accent-coloured).
#   player-shuffle-album  two clicks: "keep album runs" (the disc icon).
#   player-shuffle-artist  three clicks: "keep artist runs" (the two-people icon), with
#                 the pointer left on the button so its tooltip names the mode.
#   player-repeat-one  as playing, then clicks the repeat button twice (Off -> All -> One,
#                 the repeat-1 icon).
#   player-muted  as playing, then clicks the left edge of the volume slider (0%, the
#                 volume-x icon).
#   collection    clicks "My Collection" in the sidebar.
#   queue         plays a track, then opens the queue page (Ctrl+Q).
#   queue-shuffled  as queue, then turns shuffle on: the context heading names the mode
#                 and the "Reshuffle" button appears next to it.
#   queue-radio   as queue, then clicks "Start radio" in the page header: the station
#                 ranked from the whole queue lands in "Next in queue" (phase 7d).
#   queue-long-title  opens the queue page with --fake-player-long-title's pre-seeded
#                 long title/artist "Now playing" row and no clicks — proves a long
#                 title/artist never pushes a row's fixed-width columns off the window.
#   track-menu    right-clicks the first track row on an album page.
#   favorite-error  opens the first album and clicks the first track row's heart; pair
#                 with --fake-favorite-error "<message>" to show the refusal toast and
#                 the heart rolled back.
#   toast         right-clicks a track, then "Add to queue": the kit's transient
#                 Notification toast.
#   playlist-submenu  as track-menu, then opens "Add to playlist…".
#   context-menu-bottom  right-clicks a row near the bottom edge of the window (proves
#                 the menu flips upward instead of running off the bottom).
#   context-menu-right  right-clicks near the right edge of a row (proves the menu
#                 shifts left instead of running off the right edge).
#   playlist-submenu-bottom  as context-menu-bottom, then opens "Add to playlist…" —
#                 pair with --fake-many-playlists to prove the submenu scrolls inside
#                 the viewport instead of overflowing it.
#   player-menu   right-clicks the player bar's now-playing block in the window's
#                 bottom-left corner (proves the playing track's menu opens there and
#                 flips up off the bottom edge). Turns on --fake-player-playing itself.
#   now-playing-menu  the same right-click on the fullscreen Now Playing view's cover.
#                 Turns on --fake-player-playing and --fake-open-now-playing itself.
#   player-menu-idle  the same right-click with nothing playing (no player flag at
#                 all): proves no menu opens, not even an empty one.
#   new-playlist  opens the new-playlist dialog from the sidebar and types a name.
#   lyrics        plays a track with a synced fixture lyric, seeks into it, opens the
#                 lyrics panel with L (so a middle line is highlighted and centred).
#   lyrics-plain  the same for the fixture track whose lyric has no timestamps.
#   palette       Ctrl+K: the command palette over the Home page, every registry action
#                 grouped, with each one's current shortcut. Turns on
#                 --fake-player-playing itself, so the transport rows are available.
#   palette-search  the palette with "grav" typed: the matching actions, then the
#                 catalog's tracks, albums and artists and the matching playlists.
#   palette-theme  the palette with "theme" typed: an action with an argument as one row
#                 per choice, ticked on the one in force.
#   sleep-menu    the player bar's sleep (moon) button clicked open: the preset menu,
#                 flipped up off the bottom edge. Turns on --fake-player-playing itself.
#   now-playing-sleep  the fullscreen Now Playing view's own sleep button, then "30
#                 minutes" picked from its menu: the armed state (accent moon plus the
#                 countdown readout, in the header and in the player bar).
#                 Turns on --fake-player-playing and --fake-open-now-playing itself.
#   speed-menu    the player bar's playback-speed (gauge) button clicked open: the preset
#                 menu plus the slower/faster pair, flipped up off the bottom edge.
#                 Turns on --fake-player-playing itself.
#   now-playing-speed  the fullscreen Now Playing view's own speed button, then "1.5x"
#                 picked from its menu: the changed state (accent gauge plus the "1.5x"
#                 readout, in the header and in the player bar).
#                 Turns on --fake-player-playing and --fake-open-now-playing itself.
#   now-playing   --fake-open-now-playing with a track that has synced lyrics (the
#                 default Lyrics tab, highlighted/auto-scrolled).
#   now-playing-no-lyrics  the Now Playing view for a track with no lyrics (the "No
#                 lyrics for this track" muted line, Queue tab still selectable).
#   now-playing-queue  as now-playing, then clicks the "Queue" tab.
#   now-playing-long-title  as now-playing, with --fake-player-long-title's deliberately
#                 long title/artist.
#   now-playing-idle  --fake-open-now-playing with nothing loaded at all (no
#                 --fake-player-playing): the D26 empty state — "Nothing playing", the
#                 hint line, no cover/badges/heart.
#   history       clicks "History" in the sidebar ("Recently played").
#   history-top   as history, then switches to the "Most played" tab.
#   activity      clicks "My activity" in the sidebar: the current month's top tracks and
#                 artists, with the month stepper.
#   blocked       the settings page scrolled to the "Hidden music" section (prefer-clean
#                 toggle plus the block list).
#   settings      opens the settings page with Ctrl+, (which also proves the shortcut).
#   settings-crossfade  the settings page scrolled to the Playback section's Crossfade row
#                 (the minus/value/plus triple), with the pointer parked off the rows so
#                 no hover state leaks into the shot.
#   settings-crossfade-on  the same row after six clicks of "+": a 6 s crossfade, with
#                 the description the overlap wording rather than the gapless one.
#   settings-loudness  the settings page scrolled to the Playback section's loudness rows
#                 with leveling off: the toggle, and a target row reading "Available once
#                 leveling is on.".
#   settings-loudness-on  the same two rows after turning leveling on and clicking the
#                 target's "+" twice: -12 LUFS, with the description naming the target.
#   settings-equalizer  the settings page scrolled to the Equalizer section's graph
#                 (phase 11): ten numbered points on the 0 dB line, Flat preset, point
#                 1's panel underneath. The bypassed state a fresh install plays.
#   settings-equalizer-rock  the same graph after clicking the "Rock" preset: the ten
#                 points redraw on that curve, with the preset description changing
#                 from the bypass wording to the headroom one.
#   settings-equalizer-shelf  point 1 switched to a +6 dB low shelf and point 6 (1 kHz)
#                 dipped -6 dB: a boosted bass shelf with a dipped mid bell.
#   settings-equalizer-lowpass  an 11th point added near 6 kHz and switched to
#                 Low-pass: the curve rolls off above the corner.
#   settings-equalizer-highpass  an 11th point added near 600 Hz and switched to
#                 High-pass: the curve rolls off below the corner.
#   settings-equalizer-12-points  two points added (near 600 Hz and 6 kHz) on top of
#                 the ten ISO ones: twelve numbered handles, the panel's own max.
#   settings-equalizer-own-output-eq  (phase 16) pair with --fake-output-car: "Use a
#                 separate EQ for Car Speakers" clicked — the Editing selector moves to
#                 "This output" and the button becomes "Use the default EQ for ...".
#   settings-equalizer-outputs-list  as settings-equalizer-own-output-eq, scrolled
#                 further down to the "Outputs with their own EQ" list (one row, Car
#                 Speakers, with its Remove button).
#   settings-bottom  the same page scrolled to Storage/Library/Integrations/About.
#   integrations  the same page scrolled to the Integrations section, with the fake
#                 integration reports chosen by --fake-integration-state.
#   text-input    the search box focused and typed into, with a three-character selection
#                 (Home, then Shift+Right three times): the TextInput caret and selection.
#   login         the logged-out login screen (primary/secondary sign-in buttons).
#   login-device  the device-code screen (link + code + copy button).
#   --fake-login-state <name> overrides the fake session's starting state (one of
#     logged-out, awaiting-browser, awaiting-device-code, failed, logged-in); without it,
#     home/search/album/artist/playlist/playing/seeking/collection use logged-in, login uses
#     logged-out, login-device uses awaiting-device-code.
#   --fake-delay-ms <ms>  delays every fake catalog/library call, to screenshot the
#     Loadable::Loading state (hidden app flag; pair with a short sleep below the delay).
#   --fake-fail  fails every fake catalog/library call, to screenshot the
#     Loadable::Failed + Retry state (hidden app flag).
#   --fake-output-car  seeds the fake player's current output to a car speaker system
#     named "Car Speakers", for the Equalizer section's Output row and Editing selector
#     (phase 16) — hidden app flag, nothing in --fake mode has a real device otherwise.
#   --fake-player-playing  starts the fake player already playing an ordinary track, to
#     screenshot the player bar without a click sequence to reach it — use this (plus
#     --width) for responsive-width shots, since a window-width-sensitive click (a Home
#     album card's grid position, even a sidebar playlist row in practice) is not
#     reliable at every width (hidden app flag).
#   --fake-player-error  starts the fake player already showing an error, to screenshot
#     the player bar's dismissible error line (hidden app flag).
#   --fake-player-buffering  starts the fake player already buffering, to screenshot the
#     player bar's buffering indicator (hidden app flag).
#   --fake-player-long-title  starts the fake player on a track with a deliberately long
#     title, to screenshot the player bar's one-line truncation (hidden app flag).
#   --fake-player-ai  starts the fake player on an AI-flagged track, to screenshot the
#     player bar/Now Playing AI badge with no click sequence to redo per width (hidden
#     app flag).
#   --fake-open-now-playing  opens the fullscreen Now Playing view immediately at
#     startup, no click/shortcut needed to reach it (hidden app flag).
#   --fake-open-album-ai  opens the "Analog Ghosts" fixture album (AI-flagged)
#     immediately at startup, for the album-ai page (hidden app flag).
#   --fake-open-playlist-ai  opens the "Deep Focus" fixture playlist (mixed AI/ordinary
#     tracks) immediately at startup, for the playlist-ai page (hidden app flag).
#   --fake-open-mixed-script  opens the "World Mix" fixture album (one track title per
#     script) immediately at startup, for the mixed-script page (hidden app flag).
#   --fake-integration-state <name>  all-off, connected or unconfigured: which situation
#     the Integrations section shows (reports only; nothing real is started).
#   --theme <name>  dark, light or system (default: dark, so screenshots are
#     deterministic regardless of the headless display's reported appearance).
#   --width <px>  window width (default: 1280), for checking a page at a narrower or
#     wider window than the usual shot.
#   --height <px>  window height (default: 800, or 700 for context-menu-bottom/
#     playlist-submenu-bottom), for checking a page at a shorter or taller window.
#   --fake-many-playlists  30 generated playlists instead of the usual 5 fixtures
#     (DUNLIN_FAKE_MANY_PLAYLISTS), for the playlist-submenu-bottom scroll check.
#   --fake-volume <p>  starts at this volume slider position (0 = Mute, 0.25 = -45 dB,
#     0.7 = -18 dB the default, 1 = 0 dB), for the dB readout's states (hidden app flag).
#   --fake-tracks <n>  resizes the "Current obsessions" fixture playlist (playlist-numbers)
#     to n tracks, for screenshotting the virtualized track list at a chosen row count.
#
# Must run inside the devShell (direnv exec . scripts/shot.sh ...).

set -euo pipefail

out="${1:?usage: scripts/shot.sh <output.png> [home|search|album|artist|playlist|playing|seeking|collection|login|login-device] [options]}"
page="${2:-home}"
display_num="${TIDAL_SHOT_DISPLAY:-93}"
display=":${display_num}"

case "$page" in
  home | search | album | artist | playlist | playlist-mosaic | playlist-numbers | \
    playlist-ai | album-ai | mixed-script | playlist-sort-menu | playlist-sorted | \
    playing | seeking | player-paused | player-shuffle | player-shuffle-album | \
    player-shuffle-artist | player-repeat-one | \
    player-muted | collection | queue | queue-shuffled | queue-radio | queue-long-title | \
    track-menu | toast | favorite-error | playlist-submenu | context-menu-bottom | \
    context-menu-right | \
    playlist-submenu-bottom | player-menu | player-menu-idle | now-playing-menu | \
    sleep-menu | now-playing-sleep | speed-menu | now-playing-speed | \
    palette | palette-search | palette-theme | \
    new-playlist | lyrics | lyrics-plain | \
    now-playing | now-playing-no-lyrics | now-playing-queue | now-playing-long-title | \
    now-playing-idle | \
    history | activity | blocked | \
    history-top | settings | settings-bottom | settings-crossfade | settings-crossfade-on | \
    settings-loudness | settings-loudness-on | \
    settings-equalizer | settings-equalizer-rock | \
    settings-equalizer-shelf | settings-equalizer-lowpass | \
    settings-equalizer-highpass | settings-equalizer-12-points | \
    settings-equalizer-own-output-eq | settings-equalizer-outputs-list | \
    settings-keyboard | settings-keyboard-recording | settings-keyboard-conflict | \
    integrations | text-input)
    fake_login_state="logged-in"
    ;;
  login) fake_login_state="logged-out" ;;
  login-device) fake_login_state="awaiting-device-code" ;;
  *)
    echo "unknown page: $page (want home, search, album, artist, playlist, playlist-mosaic, playlist-numbers, playlist-ai, album-ai, mixed-script, playlist-sort-menu, playlist-sorted, playing, seeking, player-paused, player-shuffle, player-shuffle-album, player-shuffle-artist, player-repeat-one, player-muted, collection, queue, queue-shuffled, queue-radio, queue-long-title, track-menu, toast, favorite-error, playlist-submenu, context-menu-bottom, context-menu-right, playlist-submenu-bottom, player-menu, player-menu-idle, now-playing-menu, sleep-menu, now-playing-sleep, speed-menu, now-playing-speed, new-playlist, lyrics, lyrics-plain, now-playing, now-playing-no-lyrics, now-playing-queue, now-playing-long-title, now-playing-idle, history, activity, blocked, history-top, settings, settings-bottom, settings-crossfade, settings-crossfade-on, settings-loudness, settings-loudness-on, settings-equalizer, settings-equalizer-rock, settings-equalizer-shelf, settings-equalizer-lowpass, settings-equalizer-highpass, settings-equalizer-12-points, settings-equalizer-own-output-eq, settings-equalizer-outputs-list, integrations, text-input, login or login-device)" >&2
    exit 1
    ;;
esac

fake_delay_ms=""
fake_fail=""
fake_output_car=""
fake_player_playing=""
fake_favorite_error=""
fake_player_error=""
fake_player_buffering=""
fake_player_long_title=""
fake_player_ai=""
fake_open_now_playing=""
fake_open_album_ai=""
fake_open_playlist_ai=""
fake_open_mixed_script=""
fake_integration_state=""
fake_many_playlists=""
fake_tracks=""
fake_volume=""
theme="dark"
width=""
height=""
shift $(( $# < 2 ? $# : 2 ))
while [ $# -gt 0 ]; do
  case "$1" in
    --width)
      width="${2:?--width needs a value}"
      shift 2
      ;;
    --height)
      height="${2:?--height needs a value}"
      shift 2
      ;;
    --fake-many-playlists)
      fake_many_playlists="1"
      shift
      ;;
    --fake-tracks)
      fake_tracks="${2:?--fake-tracks needs a value}"
      shift 2
      ;;
    --fake-volume)
      fake_volume="${2:?--fake-volume needs a value}"
      shift 2
      ;;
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
    --fake-player-playing)
      fake_player_playing="1"
      shift
      ;;
    --fake-output-car)
      fake_output_car="1"
      shift
      ;;
    --fake-favorite-error)
      fake_favorite_error="${2:?--fake-favorite-error needs a value}"
      shift 2
      ;;
    --fake-player-error)
      fake_player_error="1"
      shift
      ;;
    --fake-player-buffering)
      fake_player_buffering="1"
      shift
      ;;
    --fake-player-long-title)
      fake_player_long_title="1"
      shift
      ;;
    --fake-player-ai)
      fake_player_ai="1"
      shift
      ;;
    --fake-open-now-playing)
      fake_open_now_playing="1"
      shift
      ;;
    --fake-open-album-ai)
      fake_open_album_ai="1"
      shift
      ;;
    --fake-open-playlist-ai)
      fake_open_playlist_ai="1"
      shift
      ;;
    --fake-open-mixed-script)
      fake_open_mixed_script="1"
      shift
      ;;
    --fake-integration-state)
      fake_integration_state="${2:?--fake-integration-state needs a value}"
      shift 2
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

# The two right-click-the-playing-track pages need a track in the player before there
# is any menu to open at all, and reach that through the hidden fake flags rather than a
# click on a track row: a click coordinate is not reliable at every --width, and these
# two pages are run at several widths. Set here rather than left to the caller so the
# page name alone is enough (passing the flags again as well is harmless).
case "$page" in
  player-menu | sleep-menu | speed-menu | palette | palette-search | palette-theme)
    fake_player_playing="1"
    ;;
  now-playing-menu | now-playing-sleep | now-playing-speed)
    fake_player_playing="1"
    fake_open_now_playing="1"
    ;;
esac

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

# Shorter than the usual 800 for context-menu-bottom and playlist-submenu-bottom: short
# enough that the menu would run past the bottom edge if it did not flip upward, while
# every track row stays within the (still taller) content area above the player bar.
window_height=800
case "$page" in
  context-menu-bottom | playlist-submenu-bottom) window_height=700 ;;
esac
window_height="${height:-$window_height}"
window_width="${width:-1280}"

Xvfb "$display" -screen 0 "${window_width}x${window_height}x24" &
xvfb_pid=$!
sleep 2

app_args=(--fake --fake-login-state "$fake_login_state" --theme "$theme")
[ -n "$fake_delay_ms" ] && app_args+=(--fake-delay-ms "$fake_delay_ms")
[ -n "$fake_fail" ] && app_args+=(--fake-fail)
[ -n "$fake_player_playing" ] && app_args+=(--fake-player-playing)
[ -n "$fake_output_car" ] && app_args+=(--fake-output-car)
[ -n "$fake_favorite_error" ] && app_args+=(--fake-favorite-error "$fake_favorite_error")
[ -n "$fake_player_error" ] && app_args+=(--fake-player-error)
[ -n "$fake_player_buffering" ] && app_args+=(--fake-player-buffering)
[ -n "$fake_player_long_title" ] && app_args+=(--fake-player-long-title)
[ -n "$fake_player_ai" ] && app_args+=(--fake-player-ai)
[ -n "$fake_open_now_playing" ] && app_args+=(--fake-open-now-playing)
[ -n "$fake_open_album_ai" ] && app_args+=(--fake-open-album-ai)
[ -n "$fake_open_playlist_ai" ] && app_args+=(--fake-open-playlist-ai)
[ -n "$fake_open_mixed_script" ] && app_args+=(--fake-open-mixed-script)
[ -n "$fake_integration_state" ] && app_args+=(--fake-integration-state "$fake_integration_state")
[ -n "$fake_tracks" ] && app_args+=(--fake-tracks "$fake_tracks")
[ -n "$fake_volume" ] && app_args+=(--fake-volume "$fake_volume")

if [ -n "$fake_many_playlists" ]; then
  DISPLAY="$display" WAYLAND_DISPLAY= DUNLIN_FAKE_MANY_PLAYLISTS=1 \
    ./target/debug/dunlin "${app_args[@]}" &
else
  DISPLAY="$display" WAYLAND_DISPLAY= ./target/debug/dunlin "${app_args[@]}" &
fi
app_pid=$!
sleep 5

case "$page" in
  home | login | login-device | now-playing | now-playing-long-title | \
    now-playing-idle | \
    playlist-ai | album-ai | mixed-script) ;;
  now-playing-no-lyrics)
    # "Halflight" (Amber Static's second track) has no lyrics fixture, unlike the
    # first track every other --fake-player-playing/--fake-open-now-playing shot
    # plays — reached by hand so this one state differs from `now-playing`'s.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 298 click 1
    sleep 1
    DISPLAY="$display" xdotool key f
    sleep 1
    ;;
  now-playing-queue)
    # The Queue tab, in the right panel's "Lyrics | Queue" tab strip.
    DISPLAY="$display" xdotool mousemove --sync 592 87 click 1
    sleep 1
    ;;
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
    # The first playlist in the sidebar. Every sidebar y here is a row position, so a
    # nav row added above the "Playlists" heading (as "My activity" was) moves all of
    # them down one row height (44 px) — this one, playlist-sort-menu, playlist-sorted,
    # playlist-mosaic, playlist-numbers, queue and new-playlist.
    DISPLAY="$display" xdotool mousemove --sync 113 344 click 1
    sleep 1
    ;;
  playlist-sort-menu)
    # The first sidebar playlist, then its sort pill ("Playlist order", to the right of
    # the name/favorite/menu row): the sort menu open, with every field this list has
    # data for and a tick on the order it is in now.
    DISPLAY="$display" xdotool mousemove --sync 113 344 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 646 73 click 1
    sleep 1
    ;;
  playlist-sorted)
    # As playlist-sort-menu, then picks "Title" (the menu's second row): the rows come
    # back A to Z and the pill reads "Title ↑".
    DISPLAY="$display" xdotool mousemove --sync 113 344 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 646 73 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 700 160 click 1
    sleep 1
    ;;
  playlist-mosaic)
    # "Commute Static": third sidebar playlist, no playlist-level cover.
    DISPLAY="$display" xdotool mousemove --sync 113 436 click 1
    sleep 1
    ;;
  playlist-numbers)
    # "Current obsessions": last sidebar playlist, 103 fixture tracks (more with
    # --fake-tracks). Below the fold at the default window height and the sidebar's
    # own list has no scrollbar until phase 6g's content, so scroll the sidebar
    # first. Then scroll the playlist itself well past row 10 so 1/2/3-digit
    # positions are all on screen at once, to check the number column's
    # right-aligned width against each other.
    DISPLAY="$display" xdotool mousemove --sync 110 450
    for _ in $(seq 1 6); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 113 590 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 700 400
    for _ in $(seq 1 95); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  playing)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    # First track row, below the back bar and the album header block.
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    ;;
  seeking)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    # Row 1 (the seek bar) is the full bar width now, at the very top edge of the
    # (84px-tall) player bar: y=726 at the default 800px window height. It spans
    # roughly x=76..1204 at 1280 wide (padding + the fixed-width elapsed/total
    # labels either side) — this clicks ~70% along it.
    DISPLAY="$display" xdotool mousemove --sync 866 726 click 1
    sleep 2
    ;;
  player-paused)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    # The play/pause button, dead-centre of the controls row (y=768 at the default
    # 800px window height) — a second click pauses what the first click started.
    DISPLAY="$display" xdotool mousemove --sync 640 768 click 1
    sleep 1
    # Off the button, so the screenshot shows the icon's resting state rather than
    # a tooltip left over from before the click (gpui does not refresh an
    # already-open tooltip's text when the label under it changes mid-hover).
    DISPLAY="$display" xdotool mousemove --sync 200 500
    sleep 1
    ;;
  player-shuffle)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    DISPLAY="$display" xdotool mousemove --sync 548 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 200 500
    sleep 1
    ;;
  player-shuffle-album)
    # The shuffle button cycles Off -> Shuffle -> album runs -> artist runs: two
    # clicks lands on album runs (the disc icon, accent-coloured).
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    DISPLAY="$display" xdotool mousemove --sync 548 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 548 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 200 500
    sleep 1
    ;;
  player-shuffle-artist)
    # Three clicks: artist runs (the two-people icon). The pointer stays on the button
    # so its tooltip ("Shuffle: artist runs") is in the shot, which is what names the
    # mode a bare icon cannot.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    for _ in 1 2 3; do
      DISPLAY="$display" xdotool mousemove --sync 548 768 click 1
      sleep 1
    done
    # Off the button and back on: a tooltip already on screen keeps the label it was
    # built with, so hovering afresh is what shows the mode just clicked to.
    DISPLAY="$display" xdotool mousemove --sync 200 500
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 548 768
    sleep 2
    ;;
  player-repeat-one)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    # The repeat button cycles Off -> All -> One: two clicks lands on One.
    DISPLAY="$display" xdotool mousemove --sync 732 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 732 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 200 500
    sleep 1
    ;;
  player-muted)
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    # The volume slider's left edge, in the bar's right zone.
    DISPLAY="$display" xdotool mousemove --sync 1186 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 200 500
    sleep 1
    ;;
  collection)
    DISPLAY="$display" xdotool mousemove --sync 100 167 click 1
    sleep 1
    ;;
  queue)
    # Start a playlist playing (the context) from the sidebar — fixed-position
    # regardless of window width, unlike a Home album card's grid position — add a
    # later track to the user queue via its context menu's "Add to queue" row, then
    # open the queue page with Ctrl+Q — so it shows both "Next in queue" (the user
    # queue) and "Next from <playlist>" (the rest of the context), not just an empty
    # user queue.
    DISPLAY="$display" xdotool mousemove --sync 113 344 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    DISPLAY="$display" xdotool mousemove --sync 500 346 click 3
    sleep 1
    # "Add to queue" is the menu's second row: the menu is drawn from the right-click
    # point down, heading first, so the row sits 79 px below the click above.
    DISPLAY="$display" xdotool mousemove --sync 578 425 click 1
    sleep 1
    DISPLAY="$display" xdotool key ctrl+q
    sleep 1
    ;;
  queue-shuffled)
    # As `queue`, then one click on the player bar's shuffle button: the context
    # section's heading says which shuffle is on and grows its "Reshuffle" button.
    DISPLAY="$display" xdotool mousemove --sync 113 344 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    DISPLAY="$display" xdotool key ctrl+q
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 548 768 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 200 400
    sleep 1
    ;;
  queue-radio)
    # As `queue`, then "Start radio" in the page header's right-hand corner (next to the
    # track count): the station ranked from the whole queue is appended to the user
    # queue, so "Next in queue" fills up with it. The fake radio source answers
    # immediately (ImmediateRuntime), so one second is enough.
    DISPLAY="$display" xdotool mousemove --sync 113 344 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    DISPLAY="$display" xdotool key ctrl+q
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 61 )) 32 click 1
    sleep 2
    # Off the button, so no hover state is left in the shot.
    DISPLAY="$display" xdotool mousemove --sync 600 400
    sleep 1
    ;;
  queue-long-title)
    # No clicks at all: relies entirely on --fake-player-long-title's pre-seeded
    # one-track queue (a deliberately long title AND artist name), so the "Now
    # playing" row is the only row and nothing a window-width-sensitive click could
    # miss. Proves a long title/artist never pushes the row's fixed-width columns
    # (heart/quality/duration/menu) past the window edge, at any width.
    DISPLAY="$display" xdotool key ctrl+q
    sleep 1
    ;;
  track-menu)
    # Right-click the first track row on an album page.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 500 250 click 3
    sleep 1
    ;;
  favorite-error)
    # Open the first album, then click the first track row's heart. With
    # --fake-favorite-error the add is refused, so the heart flips back and the kit's
    # toast names the track and the reason.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1064 244 click 1
    sleep 1
    ;;
  toast)
    # Right-click the first track row, then click "Add to queue" (the second row):
    # the kit's transient Notification toast, not the dialog layer.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 500 250 click 3
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 327 click 1
    sleep 1
    ;;
  playlist-submenu)
    # As track-menu, then hover "Add to playlist…" (the third row of the menu): the
    # kit's PopupMenu opens a submenu on hover, like a native menu, not on click.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 500 250 click 3
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 355
    sleep 1
    ;;
  context-menu-bottom)
    # Right-click the fifth (last) track row of a 5-track album. With the shorter
    # 700px-tall window set above, the menu would run past the bottom edge here if it
    # did not flip upward.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 442 click 3
    sleep 1
    ;;
  context-menu-right)
    # Right-click near the right edge of the window, on an ordinary (full-height)
    # track row: proves the menu shifts left instead of running off the right edge.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 250 click 3
    sleep 1
    ;;
  playlist-submenu-bottom)
    # As context-menu-bottom, then hover "Add to playlist…" (the third row): with
    # --fake-many-playlists this is 30 rows deep, well past the shortened window's
    # height, so it has to scroll inside the viewport rather than overflow it. The
    # kit's PopupMenu opens a submenu on hover, not on click.
    #
    # The third row sits *above* the click here, not below it: a menu with this little
    # room under the cursor opens upwards (`components/menu_placement.rs`), so its
    # bottom edge is the click's own y and the rows run up from there.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 442 click 3
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 650 311
    sleep 1
    ;;
  player-menu | player-menu-idle)
    # Right-click the player bar's now-playing block at the window's bottom-left
    # corner: x=40 is over the 48px cover (the block starts at the bar's 16px padding),
    # y is 20px up from the bottom edge, inside the 64px-tall controls row. No click
    # sequence to get there — --fake-player-playing (set above) already has a track
    # playing. Proves the menu opens for the playing track and flips up off the bottom
    # edge instead of running past it. `player-menu-idle` is the very same right-click
    # with that flag left off: with nothing playing it must open no menu at all.
    DISPLAY="$display" xdotool mousemove --sync 40 $(( window_height - 20 )) click 3
    sleep 1
    # Park the pointer off the block afterwards (clear of the menu, which is about
    # 240px wide): the cover and the title each have a tooltip of their own, and a
    # pointer left resting on them draws it over the menu's lowest rows.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width / 2 )) 300
    sleep 2
    ;;
  now-playing-menu)
    # The same right-click on the fullscreen Now Playing view's cover/title block
    # (opened at startup by --fake-open-now-playing, set above). The cover is centred in
    # the left half of the window, well above the player bar, so the menu opens
    # downwards here — unlike player-menu.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width / 4 )) \
      $(( window_height / 2 )) click 3
    sleep 1
    # Park the pointer clear of the menu, same reason as player-menu above.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 60 )) 100
    sleep 2
    ;;
  palette)
    # Ctrl+K opens the palette with an empty query: the whole registry, grouped, with
    # each action's current shortcut at the end of the row. --fake-player-playing (set
    # above) is what makes the transport rows available rather than greyed out.
    DISPLAY="$display" xdotool key ctrl+k
    sleep 1
    # Park the pointer off the rows, so no row is left hovered on top of the keyboard
    # selection (the first row, highlighted by the palette itself).
    DISPLAY="$display" xdotool mousemove --sync 100 $(( window_height - 120 ))
    sleep 2
    ;;
  palette-search)
    # The same palette with "grav" typed: the actions that match, then the fake
    # catalog's tracks, albums, artists and the sidebar playlists whose names match —
    # the same query the `search` page shot uses, so the two can be compared.
    DISPLAY="$display" xdotool key ctrl+k
    sleep 1
    DISPLAY="$display" xdotool type --delay 50 "grav"
    sleep 2
    DISPLAY="$display" xdotool mousemove --sync 100 $(( window_height - 120 ))
    sleep 2
    ;;
  palette-theme)
    # "theme" typed: an action that takes an argument, as one row per choice, with a
    # tick on the one in force — and the keyword rows ("dark", "light") that found it.
    DISPLAY="$display" xdotool key ctrl+k
    sleep 1
    DISPLAY="$display" xdotool type --delay 50 "theme"
    sleep 2
    DISPLAY="$display" xdotool mousemove --sync 100 $(( window_height - 120 ))
    sleep 2
    ;;
  sleep-menu)
    # The player bar's sleep (moon) button, in the bar's right zone between the quality
    # pill and the lyrics button: 353px in from the right edge (the zone is
    # right-aligned, so that offset holds at every width where the queue count still
    # shows) and 32px up from the bottom, the middle of the 64px controls row. Sitting
    # on the window's bottom edge, the menu flips upward like every other player bar
    # menu. --fake-player-playing (set above) means no click sequence to get a track in.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 353 )) \
      $(( window_height - 32 )) click 1
    sleep 1
    # Park the pointer off the menu, so no row is left hovered and the button's own
    # tooltip is not drawn over the rows.
    DISPLAY="$display" xdotool mousemove --sync 200 400
    sleep 2
    ;;
  now-playing-sleep)
    # The Now Playing header's sleep button (first of its four, 142px in from the right
    # edge, centred in the 12px-padded header), then "30 minutes" in the menu it opens:
    # the fourth row below the heading, 28px apart, so 133px below the click. The menu
    # has room below it here, so it drops downwards and is snapped back inside the right
    # edge; x is well within it either way.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 142 )) 28 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 100 )) 161 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync $(( window_width / 2 )) 400
    sleep 2
    ;;
  speed-menu)
    # The player bar's speed (gauge) button, one 32px button plus one 12px gap to the
    # left of the sleep moon above: 397px in from the right edge, same 32px up from the
    # bottom. Sitting on the window's bottom edge, its menu flips upward too.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 397 )) \
      $(( window_height - 32 )) click 1
    sleep 1
    # Park the pointer off the menu, so no row is left hovered and the button's own
    # tooltip is not drawn over the rows.
    DISPLAY="$display" xdotool mousemove --sync 200 400
    sleep 2
    ;;
  now-playing-speed)
    # The Now Playing header's speed button (one 32px button plus the header's 6px gap
    # to the left of the sleep moon, so 180px in from the right edge), then "1.5x" in
    # the menu it opens: the fifth preset row below the heading, 28px apart.
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 180 )) 28 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync $(( window_width - 120 )) 189 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync $(( window_width / 2 )) 400
    sleep 2
    ;;
  new-playlist)
    # The "+" next to the sidebar's Playlists heading opens the new-playlist dialog.
    DISPLAY="$display" xdotool mousemove --sync 191 305 click 1
    sleep 1
    DISPLAY="$display" xdotool type --delay 50 "Night Drive"
    sleep 1
    ;;
  lyrics)
    # Play Low Tide (which the fakes give a synced lyric), seek a third of the way in so
    # a line in the middle is the current one, then open the panel with L.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 250 click 1
    sleep 2
    # Ten Right presses (+5s each) is a steadier way in than aiming at the seek bar.
    DISPLAY="$display" xdotool key --repeat 10 --repeat-delay 120 Right
    sleep 2
    DISPLAY="$display" xdotool key l
    # Long enough for the auto-scroll to ease the current line to the middle. Frames are
    # produced slowly under Xvfb + lavapipe, so this is far longer than it needs to be
    # on a real display.
    sleep 10
    ;;
  lyrics-plain)
    # Salt Years (track 3) is the fixture track with a plain, unsynced lyric.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 600 358 click 1
    sleep 2
    DISPLAY="$display" xdotool key l
    sleep 2
    ;;
  history)
    DISPLAY="$display" xdotool mousemove --sync 100 200 click 1
    sleep 2
    ;;
  history-top)
    DISPLAY="$display" xdotool mousemove --sync 100 200 click 1
    sleep 2
    # The "Most played" tab, next to "Recently played" in the page header.
    DISPLAY="$display" xdotool mousemove --sync 520 35 click 1
    sleep 2
    # Park the pointer off the tab, so the shot shows the selected state and not hover.
    DISPLAY="$display" xdotool mousemove --sync 900 660
    sleep 1
    ;;
  activity)
    # "My activity", the sidebar row under "History".
    DISPLAY="$display" xdotool mousemove --sync 100 252 click 1
    sleep 2
    # Off the row, so the shot shows the selected state rather than hover.
    DISPLAY="$display" xdotool mousemove --sync 900 660
    sleep 1
    ;;
  blocked)
    # The "Hidden music" section: the settings page scrolled past Playback/Appearance/
    # Storage/Library. One block is made first (right-click the first album track, then
    # the "Block this track" row) so the list has a row to show rather than its empty
    # hint.
    DISPLAY="$display" xdotool mousemove --sync 318 130 click 1
    sleep 3
    DISPLAY="$display" xdotool mousemove --sync 500 250 click 3
    sleep 2
    # The block rows are the last two of the track menu; "Block this track" is the
    # second from the bottom.
    DISPLAY="$display" xdotool mousemove --sync 540 497 click 1
    sleep 2
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 2
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    # 20 notches since phase 7d added the "Allow AI-generated tracks" row to this
    # section: fewer and the block list below it is off the bottom of the window.
    for _ in $(seq 1 20); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  settings)
    # Ctrl+, opens the settings page (which also proves the shortcut).
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    ;;
  settings-crossfade)
    # The Playback section's last rows: Pre-amp, Crossfade and keep-awake. The pointer
    # parks in the right-hand margin so no row shows a hover state.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 6); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  settings-crossfade-on)
    # As settings-crossfade, then six clicks of the Crossfade row's "+": the value reads
    # "6 s" and the description changes from the gapless wording to the overlap one.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 6); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    for _ in $(seq 1 6); do
      DISPLAY="$display" xdotool mousemove --sync 377 335 click 1
      sleep 1
    done
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-loudness)
    # The Playback section's loudness rows with leveling off: the toggle and the target
    # row reading "Available once leveling is on.". The pointer parks in the right-hand
    # margin so no row shows a hover state.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 6); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  settings-loudness-on)
    # As settings-loudness, then the leveling toggle clicked on and the target's "+"
    # clicked twice: the value reads "-12 LUFS" and the description changes from
    # "Available once leveling is on." to the one naming the target and its range.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 6); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 280 361 click 1
    sleep 1
    for _ in 1 2; do
      DISPLAY="$display" xdotool mousemove --sync 423 483 click 1
      sleep 1
    done
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer)
    # The Equalizer section (phase 11's graphic EQ) as a fresh install has it: the
    # Output row (phase 16, "not known yet" without --fake-output-car), the preset
    # row on Flat, ten numbered points sitting on the 0 dB line, and point 1's panel
    # underneath (type/frequency/gain/Q/enabled/remove). The pointer parks in the
    # right-hand margin so no row shows a hover state. Pair with --height 900: the
    # graph plus the panel run well past an 800px window.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  settings-equalizer-rock)
    # As settings-equalizer, then the "Rock" preset clicked: the ten points redraw on
    # that curve and the description changes from the bypass wording to the headroom
    # one.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 595 216 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer-shelf)
    # As settings-equalizer, then point 1 (31.5 Hz) switched to Low shelf and boosted
    # +6 dB, and point 6 (1 kHz) dipped -6 dB: a boosted bass shelf with a dipped mid
    # bell, the brief's own example curve.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    # Point 1 is already selected (the panel's default), so its own handle needs no
    # click. The panel's Type row: the second icon button, "Low shelf".
    DISPLAY="$display" xdotool mousemove --sync 321 552 click 1
    sleep 1
    # The Gain slider: a click at 70% along its 200px rail is (6 - -15) / 30 = +6 dB.
    DISPLAY="$display" xdotool mousemove --sync 696 631 click 1
    sleep 2
    # Point 6's handle, still on the 0 dB line at 1 kHz (unaffected by point 1 above).
    DISPLAY="$display" xdotool mousemove --sync 830 371 click 1
    sleep 2
    # The Gain slider at 30% along its rail: (-6 - -15) / 30 = -6 dB.
    DISPLAY="$display" xdotool mousemove --sync 616 631 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer-lowpass)
    # As settings-equalizer, then an 11th point added near 6 kHz (double-clicking empty
    # graph space there — away from any of the ten ISO centres, so this is a genuine
    # add rather than landing on an existing handle) and switched to Low-pass: the
    # curve rolls off above the corner.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    # Empty graph space at ~6 kHz, 0 dB: a double click (two clicks inside the app's own
    # double-click window) adds a point there.
    DISPLAY="$display" xdotool mousemove --sync 1083 371
    DISPLAY="$display" xdotool click --repeat 2 --delay 80 1
    sleep 1
    # The new (11th) point's panel: the Type row's fourth icon, "Low-pass".
    DISPLAY="$display" xdotool mousemove --sync 397 552 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer-highpass)
    # As settings-equalizer, then an 11th point added near 600 Hz (empty graph space,
    # away from any of the ten ISO centres) and switched to High-pass: the curve rolls
    # off below the corner.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    # Empty graph space at ~600 Hz, 0 dB.
    DISPLAY="$display" xdotool mousemove --sync 750 371
    DISPLAY="$display" xdotool click --repeat 2 --delay 80 1
    sleep 1
    # The new (11th) point's panel: the Type row's fifth icon, "High-pass".
    DISPLAY="$display" xdotool mousemove --sync 435 552 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer-12-points)
    # As settings-equalizer, then two more points added (near 600 Hz and 6 kHz, both
    # empty graph space) on top of the ten ISO ones: the panel's own ceiling of twelve,
    # and the two-digit handle numbers (11, 12) that need the smaller handle font.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 750 371
    DISPLAY="$display" xdotool click --repeat 2 --delay 80 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1083 371
    DISPLAY="$display" xdotool click --repeat 2 --delay 80 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer-own-output-eq)
    # As settings-equalizer with --fake-output-car, then "Use a separate EQ for Car
    # Speakers" clicked: the edit target switches to "This output" and the button
    # becomes "Use the default EQ for Car Speakers" (phase 16).
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 410 192 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    sleep 1
    ;;
  settings-equalizer-outputs-list)
    # As settings-equalizer-own-output-eq, then scrolled further down: the "Outputs
    # with their own EQ" list (phase 16), one row (label, kind, Remove) for Car
    # Speakers.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 16); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 410 192 click 1
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 9); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  settings-keyboard | settings-keyboard-recording | settings-keyboard-conflict)
    # The Keyboard section (phase 7k): every action with the key that runs it, and the
    # Change/Clear/Reset buttons. The pointer parks in the right-hand margin between
    # steps so no row shows a hover state in the shot.
    #
    # -recording clicks "Change" on the first row (Play or pause), leaving it reading
    # "Press the keys…"; -conflict then presses N, which Next already runs, so the
    # "This shortcut is taken" dialog with its explicit Replace is what the shot shows.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1250 700
    for _ in $(seq 1 26); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    if [ "$page" != "settings-keyboard" ]; then
      DISPLAY="$display" xdotool mousemove --sync 1133 437 click 1
      sleep 1
      DISPLAY="$display" xdotool mousemove --sync 1250 700
      sleep 1
    fi
    if [ "$page" = "settings-keyboard-conflict" ]; then
      DISPLAY="$display" xdotool key n
      sleep 1
    fi
    ;;
  settings-bottom)
    # The same page scrolled to the sections below the fold (Storage onwards).
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 700 400
    for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  integrations)
    # The Integrations section, which is further down than settings-bottom reaches now
    # that each row carries a status line and its own controls. The pointer parks over
    # the section rather than over a row, so no hover state leaks into the shot.
    DISPLAY="$display" xdotool key ctrl+comma
    sleep 1
    DISPLAY="$display" xdotool mousemove --sync 1200 700
    for _ in $(seq 1 20); do
      DISPLAY="$display" xdotool click 5
    done
    sleep 1
    ;;
  text-input)
    # The search box, focused, with text typed and part of it selected: Ctrl+F to
    # focus, type, then Home followed by three Shift+Right to select "gra".
    DISPLAY="$display" xdotool key ctrl+f
    sleep 1
    DISPLAY="$display" xdotool type --delay 50 "gravity"
    sleep 1
    DISPLAY="$display" xdotool key Home
    DISPLAY="$display" xdotool key shift+Right shift+Right shift+Right
    sleep 1
    ;;
esac

mkdir -p "$(dirname "$out")"
DISPLAY="$display" xwd -root -display "$display" | magick xwd:- "$out"
echo "wrote $out"
