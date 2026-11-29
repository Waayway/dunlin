# Fullscreen Now Playing view: how other apps do it

Status: research notes, 2026-11-29, for phase 6f (fullscreen Now Playing view). From the lead's own
observation of Spotify's "Now playing view"/full screen, TIDAL desktop's full screen player, Apple Music's
full screen player and Feishin's full screen player (gpui-unrelated, open source — layout ideas only, no
GPL code read or copied, per AGENTS.md).

## The converged pattern

- The large cover sits on the left (Spotify, TIDAL desktop) or centre (Apple Music), never the right —
  title/artist/album sit directly beneath it, not beside it.
- A switchable right-hand panel: Lyrics and Queue are universal; some (Spotify) add Credits/Related. One
  panel is shown at a time, selected by a small tab/segmented control, not stacked.
- The transport bar (play/pause, seek, volume) stays at the bottom, in its ordinary place — the fullscreen
  view replaces everything *above* it, not the bar itself.
- The background is derived from the cover's own dominant colour, as a soft gradient fading into the
  theme's normal surface — never a hard-edged colour block, and some apps (Apple Music) blur the art itself
  behind it rather than compute a flat colour. This project computes a colour rather than blurring the art:
  cheaper (no image-compositing dependency), and the gradient is the part every reference app actually
  shows regardless of whether it also blurs.
- Escape, or a small "collapse"/chevron-down control, closes the view and returns to wherever the user was.

## What this phase builds

Left: the cover (as big as the window's height allows, capped so it never dominates an ultrawide window),
title (links to the album), artist (links to the artist), the album name, the real stream-format quality
pill, the favorite heart — reusing `AppShell::cover`/`artist_link`/`album`-link idiom/`favorite_track_button`
/`quality_badge`, the same components every other page already draws these from. Right: gpui-kit's `Tab`/
`TabBar` ("Lyrics" | "Queue"), reusing the existing lyrics panel (3c) and the queue page's body (extracted
into `AppShell::queue_contents` so there is one queue renderer, not two) unchanged in behaviour. The
background is a pure function over a downscaled copy of the cover's own pixels (`pages::now_playing::color`),
blended toward the theme surface until body text drawn on top still clears the same 4.5:1 contrast bar every
other surface in this app is held to (`theme::contrast_ratio`, reused rather than a second contrast check).
Below about 1000px wide (reusing the player bar's own "medium" breakpoint — the same width, not a second
near-duplicate token) the panel moves under the cover instead of beside it, rather than becoming a hidden
toggle: nothing the owner might want is one click further away at a narrow window, it just reflows.

Real OS fullscreen (`Window::toggle_fullscreen`, F11 or a header button) is independent of this overlay —
an overlay that covers the sidebar is not the same thing as the window itself going fullscreen, and the
owner can want either without the other.
