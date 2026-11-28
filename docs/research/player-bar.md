# Player bar layout: how other apps do it

Status: research notes, 2026-11-28, for phase 5d (two-row player bar). Read from source where noted;
otherwise from using the app. No GPL code copied (see AGENTS.md) — layout ideas only.

## What was looked at

- **Spotify, TIDAL desktop, Qobuz**: all a one-row, 3-column grid (`1fr auto 1fr`). Left = cover + title +
  artist + like. Centre = transport buttons with the time slider directly beneath them, not spanning the
  full bar. Right = secondary controls (queue, lyrics, devices, volume). The play button stays dead-centre
  of the *window* because the grid's outer columns are equal `fr` units, not because it is centred within
  its own row.
- **Feishin** (`playerbar.tsx`, gpui-unrelated but open source, read from source): the same 3-column grid,
  confirming the above is the converged pattern for a desktop music client, not one app's quirk.
- **YouTube Music, Apple Music's mini bar, Plexamp**: a thin seek line along the very top edge of the bar,
  spanning the full width (it grows or shows a knob on hover), with the transport/secondary controls in a
  second row below it. This is the layout the owner asked for: timeline above, buttons below.
- **Hummingbird** (`src/ui/controls.rs`, this project's gpui/architecture reference): a 60px bar with the
  info section, scrubber and secondary controls as separate entities in one row — closer to the
  Spotify/TIDAL shape than YouTube Music's.

## Common rules across all of them

- Play/pause is the largest control (~36-40px), a filled circle; prev/next are plain icons either side.
- Shuffle/repeat are icons that change colour (accent) when active; repeat-one shows a small "1" badge
  rather than a separate icon style.
- Times are tabular figures at the ends of the slider: elapsed on the left, the track's total on the
  right (TIDAL desktop; some apps toggle total/remaining on click — out of scope here, see the phase-5d
  report's open questions).
- The title is always one line, ellipsis-truncated, never wraps.
- The quality badge sits as a small pill near the volume control.
- Everything has a hover/pressed state and a tooltip; the bar degrades gracefully at narrow widths by
  hiding its lowest-priority items first (quality pill, then secondary labels/counts, then shrinking the
  volume slider) rather than overflowing or wrapping.

## What this phase builds

Row 1 (full width, ~20px): the seek bar (reusing the existing click/drag/keyboard-arrow seek component)
with the elapsed/total labels at its ends. Row 2 (~64px), three zones, `flex: 1 / auto / flex: 1` so the
centre zone stays visually centred regardless of how much content sits either side of it:

- left (min 220px): cover, title/artist (both truncating, both links), favorite heart.
- centre: shuffle, prev, play/pause (large), next, repeat.
- right, right-aligned: quality pill, lyrics, queue (with count), volume (icon + slider).

Icons: vendored from Lucide (ISC licence) rather than Phosphor, since Lucide's icon names matched this
list almost one-to-one (`skip-back`/`skip-forward`/`shuffle`/`repeat`/`repeat-1`/`list-music`/`mic`/
`volume-0..2`/`volume-x`) with no renaming needed. See `crates/app-ui/assets/icons/LICENSE` for the full
text and exactly which icons are vendored.
