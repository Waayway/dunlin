# Looking like the desktop: every token, and every place this still differs

The desktop shell's `crates/app-ui/src/theme/{dark,light,sizes,type_scale}.rs` is the source
of truth for this app's colours, type, sizes and radii. Phase 9j replaced the Android-only
palette phase 9a invented with the desktop's own tokens; phase 20a re-coloured both to the
owner's approved visual identity (`docs/design/README.md`) — warm neutrals, the rust accent,
Manrope, and one 16 px/sp body — and split the old monolithic `theme.rs` into the files
above.

Nothing in this document was seen on a screen: this build host has no phone, no emulator and
no GPU, and Compose previews cannot be rendered here. What is checked is that the numbers
match and that no screen writes a colour of its own; what it *looks* like is the owner's
checklist in the README.

## Where the numbers live

| file | what |
|---|---|
| `ui/theme/DesktopTokens.kt` | the fourteen colours, dark and light, from `dark::palette()` / `light::palette()` |
| `ui/theme/DesktopSizes.kt` | the `px` size tokens a phone has a use for |
| `ui/theme/DesktopType.kt` | the bundled Manrope font and the eight-step type scale, and the evidence for both |
| `ui/theme/DunlinColorSchemes.kt` | the one mapping of tokens onto Material 3's colour roles |
| `ui/theme/Typography.kt`, `Shapes.kt`, `Dimens.kt` | the type, shapes and sizes built from the above |
| `ui/theme/CoverGradient.kt` | the cover placeholder, ported from `components/cover.rs` |

Unit tests keep them honest, and they run in the ordinary `./gradlew :app:testDebugUnitTest`:

- **`DesktopTokenParityTest`** parses `theme/dark.rs`, `theme/light.rs` and `theme/sizes.rs`
  out of the checkout and compares every colour and size, both palettes; it fails if a file
  gains or loses a token, and it checks the pre-Compose window background in
  `res/values/colors.xml` too. It *skips* (rather than fails) if the Rust is not in the
  checkout — but once it IS, an empty parse is a bug, not a skip (see `DesktopSource`).
- **`TypographyTest`** does the same for the type scale against `theme/type_scale.rs`, plus
  the Material-role mapping, the bundled font and the three allowed weights.
- **`ColorSchemeMappingTest`** reflects over Material's `ColorScheme` and fails if any role
  is unmapped — an unmapped role keeps Material's baseline purple — and checks each role's
  value.
- **`NoRawColoursTest`** fails if any file outside `ui/theme/` writes `Color(0x…)` or a
  named `Color.White`-style constant.
- **`ShapeAndSizeTest`**, **`CoverGradientTest`** do the same for the shapes and sizes, and
  the placeholder's hues.

## The colour tokens, and where each one is used on the phone

Dark / light values are the `theme.field = rgb(0x…)` literals of `theme/dark.rs` /
`theme/light.rs`.

| desktop token | dark | light | where it is used on Android |
|---|---|---|---|
| `background` | `101214` | `f6f3ed` | every page (`Scaffold`'s container), `surfaceDim`, the pre-Compose window background (`res/values/colors.xml`), and the scrim behind a sheet (the **dark** value in both themes) |
| `surface` | `171a1d` | `ffffff` | the top bar, the bottom navigation bar, the mini player and player bar, cards, bottom sheets, dialogs, menus, the snackbar; also `surfaceTint` (so elevation never shifts a colour) and the whole `surfaceContainer*` ladder |
| `surface_hover` | `20252a` | `ece8df` | `surfaceVariant` |
| `surface_active` | `292f35` | `e0dbcf` | the selected bottom-bar item and selected chips (`secondaryContainer`), the "E" and quality pills, `errorContainer` |
| `border` | `6f7479` | `85807a` | `outline` and `outlineVariant`: every divider, outlined button and text-field border |
| `border_focus` | `e8743b` | `a23d10` | — see "still differs" below |
| `text` | `f2eee7` | `1d1a16` | all primary text (`onSurface`, `onBackground`), the selected nav label, the snackbar's text |
| `text_muted` | `a8a296` | `5c574e` | `onSurfaceVariant`: second lines, metadata, unselected nav labels, the pills' text |
| `accent` | `e8743b` | `a23d10` | `primary`, `secondary`, `tertiary`, `inversePrimary`: the play button, the seek and volume fill, the switch, the slider, the snackbar's action |
| `accent_text` | `1b0d05` | `ffffff` | `onPrimary`/`onSecondary`/`onTertiary`/`onError`: the glyph inside the play button |
| `selection` | `5b2d17` | `f1c7ad` | `primaryContainer` and the `*Fixed` family |
| `danger` | `f0627a` | `b3261e` | `error`: the snackbar's icon, destructive text, `onErrorContainer` |
| `ai_badge_bg` | `17313b` | `d6e9f0` | the AI badge's fill |
| `ai_badge_text` | `6bb7d1` | `1e6a84` | the AI badge's letters |

The full Material-role table, with the reason for each role, is the doc comment of
`ui/theme/DunlinColorSchemes.kt` and is asserted by `ColorSchemeMappingTest`.

**The liked heart.** The desktop still draws the liked heart pink-red (a known desktop
deviation from its own guide — the heart should be the accent, like the playing row). This
app does **not** copy that deviation: the heart follows `accent`, per `docs/design/README.md`
("liked is rust, not red — red is for errors").

## Type

`theme/type_scale.rs`'s eight fixed steps (`docs/design/README.md`'s type table), each a
size, a line height and a weight:

| step | size/line | weight | Material role(s) |
|---|---|---|---|
| `display` | 40/44 | bold | `displaySmall` (the sign-in code, `DeviceCodePanel.kt`) |
| `title1` | 28/34 | bold | `headlineLarge`, `headlineMedium` (page headings) |
| `title2` | 22/28 | bold | `titleLarge` (section headings) |
| `title3` | 18/24 | semibold | `headlineSmall` (card/dialog titles) |
| `body` | 16/22 | regular / semibold | `bodyLarge`, `bodyMedium` / `titleMedium`, `labelLarge` |
| `caption` | 13/18 | regular / semibold | `bodySmall` / `titleSmall` |
| `label` | 12/16 | bold | `labelMedium`, `labelSmall` (pills, badges) |
| `lyrics` | 24/36 | regular / semibold | `displayLarge` / `displayMedium` (`LyricsPane.kt`'s inactive/active line) |

The full role-by-role table, with the reason for each mapping, is the doc comment of
`ui/theme/Typography.kt`.

**Manrope, bundled.** `app/build.gradle.kts`'s `copyManropeFonts` task copies the repo's one
copy of the three weights (`assets/fonts/manrope/Manrope-{Regular,SemiBold,Bold}.ttf` — the
same files `crates/app-ui`'s `include_bytes!` embeds) into a generated
`app/build/generated/fonts/res/font/` directory, renamed to the lowercase names Android
resources require. Nothing is checked in twice. `DesktopType.family` is a `FontFamily` of
the three weights; `DesktopType.numeric()` turns the `tnum` OpenType feature on, the same way
the desktop's `TypeScaleExt::numeric()` does, applied at `Timeline.kt`'s elapsed/remaining
labels, `TrackRow.kt`'s duration column and `EqValueSlider.kt`'s readout.

**Fixed line heights.** Phase 20a moved the lyric line off a desktop size token
(`lyrics_text`, now gone from `theme/sizes.rs`) and onto the type scale; this app's
`DesktopType.lyrics` follows, with a fixed 36 sp line height rather than the earlier
`size × φ` approximation (there is no longer a desktop "lyric size" to apply φ to).

**Material's fifteen `*Emphasized` type roles** cannot be set: the `Typography` constructor
that takes them is `internal` in material3 1.4.0. No component this app draws uses them; one
that did would render at Material's own size and weight instead of the desktop's.

## Sizes and radii

| desktop token | value | Android |
|---|---|---|
| `padding` | 16 | `Dimens.gutter`: every page's padding |
| `gap` | 12 | `Dimens.gap`; `Dimens.gapLarge` is two of them |
| `gap_small` | 8 | `Dimens.gapSmall`, and the pills' horizontal padding |
| `radius` | 8 | Material's `small` shape tier: buttons, fields, covers |
| `radius_small` | 4 | Material's `extraSmall`, and `Dimens.badgeCorner`: pills and badges |
| `radius_md` | 12 | Material's `medium` shape tier: cards, menus |
| `radius_lg` | 16 | Material's `large`/`extraLarge` shape tiers: sheets, dialogs |
| `cover_size` | 160 | `Dimens.albumCard`, `Dimens.detailHeaderArt` |
| `row_height` | 56 | `Dimens.miniPlayerArt` (the mini player's cover) |
| `player_bar_controls_row_height` | 64 | `Dimens.miniPlayerHeight` |
| `row_quality_width` | 64 | `Dimens.qualityColumn` |
| `row_duration_width` | 48 | `Dimens.durationColumn` |
| `rail_height` | 4 | `Dimens.timelineHeight` (the seek bar) |
| `now_playing_cover_max` | 560 | `Dimens.nowPlayingMaxArt` (a cap; a phone is narrower) |
| `row_number_width` | 32 | `Dimens.sheetHandleWidth` |
| `field_width` | 360 | `Dimens.detailPaneMin` |

`px` to `dp` is one for one: both are logical units the platform multiplies by the display
scale, so there is no conversion factor to get wrong.

**The shape ladder no longer collapses to two tiers.** Phase 20a gave the desktop four radii
instead of two; `ui/theme/Shapes.kt` now uses all four (`extraSmall`→`radius_small`,
`small`→`radius`, `medium`→`radius_md`, `large`/`extraLarge`→`radius_lg`) instead of
collapsing everything above `extraSmall` onto one value.

## Every place this still differs, and why

**Six sizes, because a finger is not a pointer.** Material's accessibility floor is a 48 dp
target.

| Android | desktop token | why |
|---|---|---|
| `touchTarget` 48 | `icon_button_size` 32 | a 32 dp button is missed as often as it is hit |
| `playButton` 56 | `play_button_size` 40 | the same, for the one control that matters most |
| `heartColumn` 40 | `row_favorite_width` 28 | a tappable heart in a list row |
| `rowHeight` 60 | `row_height` 56 | a phone row is two lines (title over artist); the desktop's is one |
| `rowArt` 44 | — (the desktop row's cover is a hard-coded `px(32.)`, not a token) | it fills the two-line row |
| `artistAvatar` 52 | — | a round avatar in a one-line row |

**Two spacings smaller than the desktop's smallest.** `gapTiny` (4) is the pills' vertical
padding — a 12 sp line box is tighter than the desktop's 16 px one — and `mosaicCorner` (1)
is the grout of a playlist's 2×2 mosaic, which the desktop builds differently.

**`page_padding`** (24, the desktop's own page-content margin, bigger than a card's `padding`)
has no Android counterpart: a phone screen uses one outer-margin token (`padding`/
`Dimens.gutter`, 16 dp), not the desktop's two-tier split.

**Icon sizes.** Material's `Icon` default is 24 dp; the desktop's `icon_size` is 16 and
`icon_size_large` 20. The Android screens pass no size, so they get 24. Left alone
deliberately: a 16 dp icon on a phone is both hard to see and hard to hit, and it is a
value the owner may want to judge on the device before it is changed.

**`border_focus`** (the focus ring) has no Android use yet: a phone has no pointer focus,
and Compose's focus indication appears with a keyboard or a D-pad. It is in
`DesktopTokens` ready for the car and keyboard work, and is deliberately *not* mapped onto
Material's `outline` (which is `border`, the colour of every divider).

**The desktop's hover states** (`surface_hover` on pointer-over) have no phone equivalent at
all; the token is mapped to `surfaceVariant` so it is still used, and press feedback is
Compose's own ripple over `onSurface`, not a token.

**The window chrome.** The desktop paints a sidebar, a two-row player bar and a command
palette that a phone does not have (hence the size tokens listed as absent in
`DesktopSizes`' doc comment). The bottom navigation bar is the sidebar's counterpart and
uses the sidebar's own colours: `surface` behind it, `surface_active` + `text` for the
selected item, `text_muted` for the rest (`components/sidebar.rs:288-290`).
