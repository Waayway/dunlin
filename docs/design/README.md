# Dunlin visual identity

Status: **approved by the owner on 2026-12-03** (logo, rust accent, 16 px body, Manrope, the Vibes panel as drawn).
This folder is the source of truth for how Dunlin looks on the desktop and the phone. Work that changes colours, type,
shape or the logo starts here, and a change to any value below is a change to this file first.

- `style-guide.pdf`: the whole guide on one page (renders on GitHub). `style-guide.html`: the same, self-contained and
  interactive (open it in a browser; the Vibes section is a working prototype).
- `logo/final/`: the chosen logo as SVG. `logo/alternative-round2-dunlin/`: a set-aside alternative, kept for reference.
- `assets/fonts/manrope/` (repo root): the static Manrope files and their licence.
- Decisions: `docs/plans/2026-11-29-decisions-log.md`, D15 (identity) and D16 (Vibes).

## Principles

1. Quiet chrome, loud covers: the interface is warm neutral; the strongest colour on a screen is album art.
2. One accent, used sparingly: rust marks what you act on or what is playing (play button, progress, playing row, liked
   heart, focus). It never fills a panel.
3. Numbers line up: durations, row numbers, times, dB and counts use tabular figures everywhere.
4. The same on every screen: desktop and phone use one set of colour, type and shape tokens, including one 16 px body.

## Logo: "A bird, a note and a letter"

A lowercase d is a bowl and an upright stem; an eighth note is a bowl and a stem with a hook; a dunlin is a small
shorebird with a long bill that droops at the tip. The bowl is the body (and the note head), the neck is the stem, the
bill is the flag. No wave glyph, no cyan, no TIDAL lettering. No illustrations anywhere in the product.

- Colours: slate tile `#14171a`, rust ring `#e0703c`, cream neck `#efe6d6`. Light surfaces: ink neck `#1d1a16`, deep
  rust ring `#b8481a` (a logo colour; UI accent text uses `#a23d10`, see below).
- The eye sits inside the head (centre 602, 299 in the 1000-unit mark space; first draft was 590, 292).
- Wordmark: "dunlin", Manrope ExtraBold, tracking -2.5%, outlined paths (`wordmark.svg`). Lockups: `lockup-on-dark.svg`,
  `lockup-on-light.svg`. Clear space around a lockup is half the bowl's diameter; minimum height 16 px for the mark, 24 px
  for the lockup. Use the single-colour mark (`mark-mono.svg`) at 24 px and below.
- Files here: `app-icon.svg` and `app-icon-macos.svg` (the original masked artwork, kept as the reference the plain
  geometry below is checked against — nothing renders these two directly any more), `android/ic_launcher_*.svg` (the
  masked design spec for the adaptive icon; `apps/android/.../res/drawable/` carries the built VectorDrawables),
  `mark-dark.svg`, `mark-light.svg` (still masked; nothing consumes them yet), `mark-mono.svg`, `lockup-on-dark.svg`,
  `lockup-on-light.svg` (plain geometry), `wordmark.svg` (always plain, outlined paths), `params.json` (paths, eye,
  colours). The repo ships icons from `assets/icons/dunlin.svg` (full-bleed: Linux, Windows, web) and
  `assets/icons/dunlin-macos.svg` (824 px tile inset on the 1024 grid).
- The masked files draw the gap between neck and bowl, and the eye, with an SVG `<mask>`. ImageMagick and Android
  vector drawables do not render masks reliably, so every file the repo actually ships from or builds a
  VectorDrawable's `pathData` out of is plain geometry instead: the gap is an arc of the bowl's own circle (radius
  248 about its centre, not a mask-cut ring) and the eye is a second subpath removed by an even-odd fill. See
  `docs/design/implementation-20b.md` for the derivation and the pixel-equivalence checks against the masked
  originals.

## Colour

Every value fills an existing field of `Theme` (`crates/app-ui/src/theme.rs`) or its Kotlin mirror; it is a re-colour, not a new
structure. The phone uses the same values.

| Token (`Theme` field) | Dark | Light | Role |
|---|---|---|---|
| background | `#101214` | `#f6f3ed` | window |
| surface | `#171a1d` | `#ffffff` | sidebar, cards, player bar |
| surface_hover | `#20252a` | `#ece8df` | row and button hover |
| surface_active | `#292f35` | `#e0dbcf` | selected nav item, pressed |
| border | `#6f7479` | `#85807a` | outlines that must be seen (3:1) |
| text | `#f2eee7` | `#1d1a16` | titles and body |
| text_muted | `#a8a296` | `#5c574e` | second lines, metadata |
| accent, border_focus | `#e8743b` | `#a23d10` | rust: play, progress, playing row, liked heart, focus |
| accent_text | `#1b0d05` | `#ffffff` | label on an accent fill |
| selection | `#5b2d17` | `#f1c7ad` | selected text |
| danger | `#f0627a` | `#b3261e` | errors (moved off the brand hue) |
| ai_badge_text | `#6bb7d1` | `#1e6a84` | informational pills |
| ai_badge_bg | `#17313b` | `#d6e9f0` | pill fill |

Contrast is computed with the WCAG 2.1 formula and every pair passes in both themes: text 4.5:1, borders and controls 3:1.
**The accent is also used as text** (the playing row's title, on `surface_hover`), so it must reach 4.5:1 on EVERY surface it
sits on, not only 3:1: the first light accent `#b8481a` was 4.32:1 on `#ece8df` and failed that, and the second, `#b24212`, was 4.67 on the hover tone but only 4.13 on `surface_active` (the selected row). Lowest ratios now:
accent on surface_hover 5.14 (dark) and 5.35 (light), accent on surface_active 4.50 (dark, the tightest pair in the app) and 4.73 (light),
text_muted on surface_hover 6.09 and 5.86, accent_text on accent 6.32 and 6.54, border on surface 3.70 and 3.91.

## Type

One typeface, **Manrope**, bundled on every platform (Regular 400, SemiBold 600, Bold 700; no italics, no light).
Today the desktop sets no font and no scale: everything is the platform UI font at 16 px. One scale for desktop and phone:

| Step | Size / line | Weight | Tracking | Used for |
|---|---|---|---|---|
| Display | 40 / 44 | 700 | -2.5% | full-screen Now Playing title, first-run screens |
| Title 1 | 28 / 34 | 700 | -2.5% | page headings: album, playlist, artist, settings |
| Title 2 | 22 / 28 | 700 | 0 | section headings |
| Title 3 | 18 / 24 | 600 | 0 | card and dialog titles |
| **Body** | **16 / 22** | 400 (row titles 600) | 0 | track and menu text, settings |
| Caption | 13 / 18 | 400, muted | 0 | artist line, metadata, helper text |
| Label | 12 / 16 | 700, caps | +6% | pills, badges, column heads |
| Lyrics | 24 / 36 | 600 current line, 400 others | 0 | lyrics view |

Rules: sentence case (capitals only for Label); one line per title in a row or card, truncated; nothing below 12 px; text
size follows the operating system and is not a Vibes control. Line heights are fixed so a fallback font never changes a
row's height. Manrope's default digits are proportional (measured at 40 px: "1111" is 62 px wide, "8888" 93 px), so a
**numeric** style turns `tnum` on for durations, row numbers, times, dB and counts (track rows already do, through
`FontFeatures`). Coverage of the bundled files: Latin, Latin Extended, Cyrillic, Greek, Vietnamese. Chinese, Japanese,
Korean, Arabic, Hebrew, Thai and Devanagari fall back to the system font; how that looks beside Manrope in gpui is unproven.

## Space, shape, depth

- 4 px grid: 4, 8, 12, 16, 24, 32, 48. Radii 4 (pills), 8 (buttons, fields, covers), 12 (cards, menus), 16 (sheets, dialogs), full (play button).
- Depth comes from tone first: canvas, surface, raised (lighter on dark, shadow on light), overlay (dialogs, palette).
- Token changes in `theme.rs`: `gap_small` 6 to 8; `row_height` 48 to 56 (Comfortable); `small_cover_size` 28 to 32;
  `sidebar_width` 220 to 248; new `radius_md` 12, `radius_lg` 16, `page_padding` 24. Unchanged: player bar 84, play button 40, icon
  button 32, rail 4 / 6, cover 160. Phone: touch targets 48 dp, list rows 64 dp, screen padding 16 dp.

## Icons and motion

Lucide from `gpui-kit-assets` (already shipped); stroke 1.75; 16 px in rows, 20 px in the player and sidebar, 24 px on the
phone; play, pause and liked hearts are filled; liked is rust, not red (red is for errors). Motion: 120 ms (hover, press),
200 ms (selection, menus), 320 ms (pages, now-playing expand), `cubic-bezier(0.2, 0, 0, 1)`; nothing over 400 ms;
reduced motion turns every transition into a 120 ms cross-fade.

## Vibes (Settings, Appearance)

A panel of six vibes (Dunlin, Dusk, Studio, Cover art, Daylight, Clear) over fine controls. Everything is checked by a
contrast guard, and the accent can follow the cover of what is playing.

| Control | Options | Default |
|---|---|---|
| Vibe | Dunlin, Dusk, Studio, Cover art, Daylight, Clear | Dunlin |
| Theme | System, Light, Dark | System (exists today) |
| Accent | Rust, Amber, Moss, Teal, Sky, Iris, Rose, Mono, custom hue, Follow the music | Rust |
| Surfaces | Neutral, Warm, Cool, From the cover | Neutral |
| Corners | Sharp, Default, Round (radius scale 0.5, 1, 1.5) | Default |
| Density | Compact, Comfortable, Spacious (row 48, 56, 64 px) | Comfortable |
| Now Playing backdrop | Plain, Blurred cover (70% scrim), Gradient | Plain |
| Contrast | Standard, High (text, borders and accent to 7:1) | Standard |

Not a Vibes control, on purpose: typeface, type scale and weights, icon set, layout, text size.

**Follow the music** (the prototype in `style-guide.html` runs steps 1 to 5 on six synthetic covers):

1. Take the cover of the playing track (already downloaded for display) and shrink it to 64 by 64.
2. Convert each pixel to OKLCH; ignore L below 0.18, L above 0.96 and chroma below 0.04.
3. Sort the rest into 24 hue buckets weighted by chroma squared times `(1 - |L - 0.62|)`; take the strongest bucket and its two
   neighbours (circular mean hue, mean chroma).
4. If under 6% of the pixels survived, the cover has no vivid colour: keep the user's own accent.
5. Otherwise clamp chroma to 0.09 to 0.17 and move lightness (dark theme starts at 0.72 and goes up; light starts at 0.50 and
   goes down) until the accent reaches 4.6:1 (7:1 in High contrast) on the hover surface and its label colour reaches 4.5:1.
6. Cross-fade to it over 320 ms (instant with reduced motion), cache by cover, and skip the change when the new accent is
   almost the same as the current one so tracks of one album do not flicker. (Specification only; not in the prototype.)

Guardrails: every accent (preset, custom hue or cover) is fitted until the contrast pairs pass; text and backgrounds are never
taken from a cover (at most a faint surface tint, chroma 0.014); the blurred backdrop is scrimmed and its worst-case text contrast is
computed; Reset to Dunlin is one tap; no setting changes layout or text size. The prototype's exhaustive test (every combination
of theme, contrast, tint, backdrop, accent, hue, follow flag and cover: 5,376) had zero failures.

Architecture (not built yet): a new shared crate `vibes` with pure functions `extract(rgba, w, h)` and
`resolve(settings, mode, cover colour)`; the contrast helper from the theme tests moves in as the guard; persisted `vibes`
setting at schema version 16 (main is at 15); the desktop theme is built from the resolved tokens and the function that sets
the global theme also syncs the kit theme on every change; the phone receives the same resolved tokens from the Rust core
over the FFI so the two cannot drift.

## Phases

| Phase | Scope | State |
|---|---|---|
| 20a | Tokens and type: rust colours, Manrope, the one 16 px scale, size tokens, desktop and phone | desktop done, android mirrors next |
| 20b | Logo and icons: artwork, every platform icon size, outlined wordmark, Android adaptive icon | done |
| 21a | `vibes` crate: resolve, extract, exhaustive guard test, settings v16, no UI | after 20a |
| 21b | Vibes panel and live theme on the desktop | after 21a |
| 21c | Vibes screen on the phone and parity of the resolved tokens | after 21a |
| 20c | Component polish on the new tokens, including the layered-SVG lockup in the sidebar head | after 20a, 20b |

## Not proven yet

- Phase 20a proved, on this headless Linux/X11 host (Xvfb + Mesa lavapipe, `scripts/shot.sh`): Manrope draws for Latin,
  Cyrillic, Greek and Vietnamese (diacritics included), `tnum` really does line up tabular figures (the row number
  column, durations, the player bar's dB readout, the equalizer's value columns), row heights stay fixed with mixed
  scripts on the same row, a long title in any of those scripts still truncates to one line before the row's
  fixed-width trailing columns, and the Arabic fallback renders correctly including right-to-left shaping — see
  `docs/screenshots/tokens/after/mixed-script{,-light}.png`. Still not proven: that gpui draws bundled static Manrope
  correctly on Wayland, macOS and Windows (only this X11 host was available); Hebrew (not in the mixed-script fixture);
  and CJK, which this host's fallback font does not cover at all — the mixed-script screenshot shows the Japanese row
  as empty glyph boxes, which says nothing about the owner's own machines' CJK fallback.
- That 16 px body fits the sidebar, rows and player bar at the owner's fractional scale of 1.5 on Hyprland (desktop;
  untested here — no real display).
- That Follow the music picks good colours from real TIDAL covers (the prototype used six synthetic ones), and that gpui can
  change the accent smoothly and keep the kit theme in sync on every track change.
- All mockups are browser renderings at 1x, not screenshots of the gpui or Compose apps.
