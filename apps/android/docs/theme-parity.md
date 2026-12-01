# Looking like the desktop: every token, and every place this still differs

The desktop shell's `crates/app-ui/src/theme.rs` is the source of truth for this app's
colours, sizes and radii. Phase 9j replaced the Android-only palette phase 9a invented with
those tokens, exactly.

Nothing in this document was seen on a screen: this build host has no phone, no emulator and
no GPU, and Compose previews cannot be rendered here. What is checked is that the numbers
match and that no screen writes a colour of its own; what it *looks* like is the owner's
checklist in the README.

## Where the numbers live

| file | what |
|---|---|
| `ui/theme/DesktopTokens.kt` | the fourteen colours, dark and light, from `Theme::dark()` / `Theme::light()` |
| `ui/theme/DesktopSizes.kt` | the `px` size tokens a phone has a use for |
| `ui/theme/DesktopType.kt` | what the desktop asks for in type, and the evidence for it |
| `ui/theme/DunlinColorSchemes.kt` | the one mapping of tokens onto Material 3's colour roles |
| `ui/theme/Typography.kt`, `Shapes.kt`, `Dimens.kt` | the type, shapes and sizes built from the above |
| `ui/theme/CoverGradient.kt` | the cover placeholder, ported from `components/cover.rs` |

Four unit tests keep them honest, and they run in the ordinary
`./gradlew :app:testDebugUnitTest`:

- **`DesktopTokenParityTest`** parses `theme.rs` out of the checkout and compares every
  value, both palettes, plus the sizes; it fails if `theme.rs` gains or loses a token, and
  it checks the pre-Compose window background in `res/values/colors.xml` too. It *skips*
  (rather than fails) if `theme.rs` is not in the checkout.
- **`ColorSchemeMappingTest`** reflects over Material's `ColorScheme` and fails if any role
  is unmapped — an unmapped role keeps Material's baseline purple — and checks each role's
  value.
- **`NoRawColoursTest`** fails if any file outside `ui/theme/` writes `Color(0x…)` or a
  named `Color.White`-style constant.
- **`TypographyTest`**, **`ShapeAndSizeTest`**, **`CoverGradientTest`** do the same for the
  type scale, the shapes and sizes, and the placeholder's hues.

## The colour tokens, and where each one is used on the phone

Dark / light values are the `rgb(0x…)` literals of `theme.rs`.

| desktop token | dark | light | where it is used on Android |
|---|---|---|---|
| `background` | `121212` | `f4f4f2` | every page (`Scaffold`'s container), `surfaceDim`, the pre-Compose window background (`res/values/colors.xml`), and the scrim behind a sheet (the **dark** value in both themes) |
| `surface` | `181818` | `ffffff` | the top bar, the bottom navigation bar, the mini player and player bar, cards, bottom sheets, dialogs, menus, the snackbar; also `surfaceTint` (so elevation never shifts a colour) and the whole `surfaceContainer*` ladder |
| `surface_hover` | `242424` | `e9e9e6` | `surfaceVariant` |
| `surface_active` | `2a2a2a` | `dedede` | the selected bottom-bar item and selected chips (`secondaryContainer`), the "E" and quality pills, `errorContainer` |
| `border` | `686868` | `8a8a8a` | `outline` and `outlineVariant`: every divider, outlined button and text-field border |
| `border_focus` | `3ba7e0` | `0f6fa3` | — see "still differs" below |
| `text` | `f2f2f2` | `1c1c1a` | all primary text (`onSurface`, `onBackground`), the selected nav label, the snackbar's text |
| `text_muted` | `9a9a9a` | `5a5a57` | `onSurfaceVariant`: second lines, metadata, unselected nav labels, the pills' text |
| `accent` | `3ba7e0` | `0f6fa3` | `primary`, `secondary`, `tertiary`, `inversePrimary`: the play button, the seek and volume fill, the switch, the slider, the snackbar's action |
| `accent_text` | `061219` | `ffffff` | `onPrimary`/`onSecondary`/`onTertiary`/`onError`: the glyph inside the play button |
| `selection` | `1d4f6b` | `9ecbea` | `primaryContainer` and the `*Fixed` family |
| `danger` | `e05a4f` | `9c2b22` | `error`: the snackbar's icon, destructive text, `onErrorContainer` |
| `ai_badge_bg` | `15314a` | `d7eaf7` | the AI badge's fill |
| `ai_badge_text` | `8fd0f5` | `0a5a82` | the AI badge's letters |

The full Material-role table, with the reason for each role, is the doc comment of
`ui/theme/DunlinColorSchemes.kt` and is asserted by `ColorSchemeMappingTest`.

## Type

`theme.rs` has no type scale. Its only type tokens are `lyrics_text` (24) and
`lyrics_line_gap` (14). Everything else in the desktop shell renders at the inherited
default:

| what | the desktop's answer | the evidence |
|---|---|---|
| family | `".SystemUIFont"` — the platform's own UI font | `gpui-component-0.11.0/src/theme/mod.rs:796`; `gpui-base-0.11.0/src/theme_tokens.rs:191`; `gpui-0.2.2/src/style.rs:406` |
| **bundled font file** | **none anywhere** | no `.ttf`/`.otf` in `gpui-kit-0.11.0`, `gpui-kit-assets-0.11.0` (its `assets/` is Lucide SVG icons), `gpui-component-0.11.0` or `gpui-base-0.11.0` |
| size | `px(16.)`, as the rem, inherited by every view | `theme/mod.rs:797`, applied by `root.rs:731`; Dunlin's own code sets a text size in exactly one place, `pages/lyrics.rs:258` |
| line height | `phi()` = `relative(1.618034)` → 25.9 px at 16 px | `gpui-0.2.2/src/geometry.rs:3572` |
| weights | the default (400), and `FontWeight::BOLD` (700) twice | `pages/now_playing/left.rs:48`, `pages/lyrics.rs:264` |

So Android asks for the device's own sans (`FontFamily.SansSerif`) and bundles nothing —
there is no licence to note and no `NOTICE` change. A phone with a different system font
follows it exactly as the desktop follows the one in the OS.

For the ladder a phone needs (a screen heading has to be able to differ from a row), the
five steps are that same theme's typography tokens — `gpui-base`'s
`TypographyTokens::default()`, `theme_tokens.rs:193-197`, which the kit's own widgets use:
`xs` 12/16, `sm` 14/20, `md` 16/24, `lg` 18/28, `xl` 20/28. `md` is the body of this app
because 16/24 *is* what the desktop renders at (16 × 1.618 = 25.9, i.e. the same line to
within a pixel). The role-by-role table is the doc comment of `ui/theme/Typography.kt`.

## Sizes and radii

| desktop token | value | Android |
|---|---|---|
| `padding` | 16 | `Dimens.gutter`: every page's padding |
| `gap` | 12 | `Dimens.gap`; `Dimens.gapLarge` is two of them |
| `gap_small` | 6 | `Dimens.gapSmall`, and the pills' horizontal padding |
| `radius` | 8 | Material's `small`, `medium`, `large` and `extraLarge` shape tiers: cards, covers, sheets, dialogs |
| `radius_small` | 4 | Material's `extraSmall`, and `Dimens.badgeCorner` |
| `cover_size` | 160 | `Dimens.albumCard`, `Dimens.detailHeaderArt` |
| `row_height` | 48 | `Dimens.miniPlayerArt` (the mini player's cover) |
| `player_bar_controls_row_height` | 64 | `Dimens.miniPlayerHeight` |
| `row_quality_width` | 64 | `Dimens.qualityColumn` |
| `row_duration_width` | 48 | `Dimens.durationColumn` |
| `rail_height` | 4 | `Dimens.timelineHeight` (the seek bar) |
| `now_playing_cover_max` | 560 | `Dimens.nowPlayingMaxArt` (a cap; a phone is narrower) |
| `row_number_width` | 32 | `Dimens.sheetHandleWidth` |
| `field_width` | 360 | `Dimens.detailPaneMin` |

`px` to `dp` is one for one: both are logical units the platform multiplies by the display
scale, so there is no conversion factor to get wrong.

## Every place this still differs, and why

**Six sizes, because a finger is not a pointer.** Material's accessibility floor is a 48 dp
target.

| Android | desktop token | why |
|---|---|---|
| `touchTarget` 48 | `icon_button_size` 32 | a 32 dp button is missed as often as it is hit |
| `playButton` 56 | `play_button_size` 40 | the same, for the one control that matters most |
| `heartColumn` 40 | `row_favorite_width` 28 | a tappable heart in a list row |
| `rowHeight` 60 | `row_height` 48 | a phone row is two lines (title over artist); the desktop's is one |
| `rowArt` 44 | — (the desktop row's cover is a hard-coded `px(32.)`, not a token) | it fills the two-line row |
| `artistAvatar` 52 | — | a round avatar in a one-line row |

**Two spacings smaller than the desktop's smallest.** `gapTiny` (4) is the pills' vertical
padding — a 12 sp line box is tighter than the desktop's 16 px one — and `mosaicCorner` (1)
is the grout of a playlist's 2×2 mosaic, which the desktop builds differently.

**Icon sizes.** Material's `Icon` default is 24 dp; the desktop's `icon_size` is 16 and
`icon_size_large` 20. The Android screens pass no size, so they get 24. Left alone
deliberately: a 16 dp icon on a phone is both hard to see and hard to hit, and it is a
value the owner may want to judge on the device before it is changed.

**`border_focus`** (the focus ring) has no Android use yet: a phone has no pointer focus,
and Compose's focus indication appears with a keyboard or a D-pad. It is in
`DesktopTokens` ready for the car and keyboard work, and is deliberately *not* mapped onto
Material's `outline` (which is `border`, the colour of every divider).

**Material's fifteen `*Emphasized` type roles** cannot be set: the `Typography` constructor
that takes them is `internal` in material3 1.4.0. No component this app draws uses them;
one that did would render at Material's own size and weight instead of the desktop's.

**The lyric line's gap.** The desktop's `lyrics_line_gap` (14) is a flex gap *between* two
lyric line elements, on top of the line's own φ height. On Android the lyric style carries
the φ line height (24/39) and the gap between lines is the list's own spacing, so a long
wrapped lyric line breaks slightly tighter than it does on the desktop.

**The desktop's hover states** (`surface_hover` on pointer-over) have no phone equivalent at
all; the token is mapped to `surfaceVariant` so it is still used, and press feedback is
Compose's own ripple over `onSurface`, not a token.

**The window chrome.** The desktop paints a sidebar, a two-row player bar and a command
palette that a phone does not have (hence the size tokens listed as absent in
`DesktopSizes`' doc comment). The bottom navigation bar is the sidebar's counterpart and
uses the sidebar's own colours: `surface` behind it, `surface_active` + `text` for the
selected item, `text_muted` for the rest (`components/sidebar.rs:288-290`).
