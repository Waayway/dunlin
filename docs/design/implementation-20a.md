# Phase 20a implementation: where each token lives (desktop)

Companion to `docs/design/README.md` (the spec) — this is the map from that spec to the actual Rust. Desktop only;
`apps/android` mirrors this after it lands (phase 20a's second worker), and its Kotlin parity test
(`DesktopTokenParityTest.kt`) parses `theme.rs` for the palette, so it will need updating once the Android token
values move too.

## Module layout

`crates/app-ui/src/theme.rs` is the root: the `Theme` struct (every color and size field, `Copy`), `dark()`/`light()`/
`for_appearance()`/`for_choice()`, `set_theme` (the one place that pushes our tokens onto the gpui-kit theme and sets
our global — `AppShell` and the system-appearance/settings-override paths all go through it, never `cx.set_global`
directly), and the WCAG `contrast_ratio`/luminance helpers. Everything else is `crates/app-ui/src/theme/`, one file
per concern, none over ~300 lines:

| File | Holds |
|---|---|
| `sizes.rs` | `base()`: every size/radius/spacing token, shared by both palettes (colors there are a placeholder `dark()`/`light()` always overwrite). |
| `dark.rs` | The dark palette's colors (`docs/design/README.md`'s colour table) on top of `sizes::base()`. |
| `light.rs` | The light palette's colors, same shape as `dark.rs`. |
| `fonts.rs` | Manrope bundling/registration, the root font + fallback chain. |
| `kit.rs` | `kit_colors`: projects `Theme` onto gpui-kit's `ThemeColor`. |
| `type_scale.rs` | The eight-step type scale, `TypeScaleExt`, `numeric()`. |
| `tests.rs`, `contrast_tests.rs` | `#[cfg(test)]` only. |

## Colours

`dark.rs`/`light.rs`: `background`, `surface`, `surface_hover`, `surface_active`, `border`, `border_focus`, `text`,
`text_muted`, `accent` (`#e8743b` dark / `#b24212` light), `accent_text`, `selection`, `danger`, `ai_badge_bg`,
`ai_badge_text`, `eq_point_colors` (8, point 1 now the accent, the other 7 reordered so no two array-adjacent points
land on confusable hues — `theme::tests::eq_point_colors_stay_apart`). Contrast is enforced by
`theme/contrast_tests.rs`, extended this phase to cover every pair in the README's contrast paragraph, including the
one the first light accent missed: accent-as-text on `surface_hover`/`surface_active` at 4.5:1 in both themes
(`accent_as_text_reaches_the_body_text_bar_on_hover_and_active_surfaces`).

## Shape and size tokens

`sizes.rs`: `gap_small` (8), `row_height` (56), `small_cover_size` (32), `sidebar_width` (248), `radius_md` (12,
cards/menus/the palette's result rows), `radius_lg` (16, dialogs/the palette's own overlay), `page_padding` (24), plus
every other fixed-width column (`row_number_width`/`row_number_extra_char_width`, `row_duration_width`,
`row_quality_width`, `row_favorite_width`, `volume_readout_width`, `eq_field_value_width`, `shortcut_chord_width`, the
player bar's three responsive breakpoints) documented field-by-field on the `Theme` struct in `theme.rs`.

## Fonts

`theme/fonts.rs`: the three bundled weights (Regular/SemiBold/Bold) via `include_bytes!` from `assets/fonts/manrope/`
(the ExtraBold file and the OFL licence stay out of the binary — nothing in the app uses that weight), registered once
at start-up (`register_fonts`, called from `main` right after `gpui::init`) through `cx.text_system().add_fonts`.
Never panics: a registration failure logs a warning and `family()`/`root_font()` keep answering gpui's
`.SystemUIFont` instead. `root_font()` is set once on the render tree's root (`crate::app`) so every element inherits
Manrope, with a fallback chain (`.SystemUIFont`, Segoe UI, Noto Sans, Adwaita Sans, Cantarell, DejaVu Sans, Arial) for
glyphs Manrope lacks — gpui's text backend resolves a fallback per missing *glyph*, not per run, so one title mixing
Latin and, say, Arabic still draws in a single pass.

## The type scale

`theme/type_scale.rs`: `TypeStep { size, line_height, weight }`, one `const` per step (`DISPLAY`, `TITLE_1`,
`TITLE_2`, `TITLE_3`, `BODY`, `BODY_STRONG`, `CAPTION`, `LABEL`, `LYRICS_ACTIVE`, `LYRICS_INACTIVE`), all matching the
README's table exactly (`the_scale_matches_the_readme_table`) and all carrying a **fixed** line height rather than
gpui's default phi ratio (`every_step_is_a_fixed_line_height_not_the_default_phi`). `ROOT = BODY`, set on the render
tree's root alongside `root_font()` so the whole app starts from 16/22 instead of gpui's inherited ~16/26.
`TypeScaleExt` (`Styled + Sized`) adds `.type_display()` … `.type_label()`, `.type_lyrics_active()` /
`.type_lyrics_inactive()`, and `.numeric()` (turns the `tnum` OpenType feature on — Manrope's default digits are
proportional, so every numeric column needs this explicitly).

Applied per the README's mapping: page headings → `type_title1()`; section headings → `type_title2()`; card/dialog
titles → `type_title3()`; row/menu text → `type_body()`, with a track row's own title at `type_body_strong()`;
artist/metadata lines → `type_caption()` (muted colour set at the call site, same as before); pills/badges/column
heads/eyebrows → `type_label()` plus `.to_uppercase()` at the call site (the scale only carries size/weight, not
content-casing); the Now Playing title → `type_display()`; lyrics → `type_lyrics_active()`/`type_lyrics_inactive()`
(`pages/lyrics.rs` — the current line semibold, every other line regular, both the same size/line height, replacing
the old `theme.lyrics_text` + a manual `BOLD` override).

`.numeric()` is on every fixed-width numeric column: the row number column and duration column (`track_row.rs`), the
player bar's seek-row elapsed/total labels and dB readout (`seek_row.rs`, `volume.rs`), and the equalizer's
preamp/frequency/gain/Q values (`preamp_row.rs`, `point_panel.rs`) — the last four were still missing it when this
part of the phase picked the work back up; see the `fix(app-ui)` commit on this branch.

## Verification

`cargo test -p app-ui` covers: the scale against the README table, fixed (non-phi) line heights, `ROOT == BODY`,
`numeric()` actually setting `tnum`, the bundled font bytes being non-empty distinct TrueType files, the fallback
chain's shape, and (pre-existing, re-verified after the font/scale change) the row-number-column character-count
rules and the track-title truncation pixel-bounds tests. Screenshots (`docs/screenshots/tokens/{before,after}/`, see
the phase report for what each one shows) are the check for everything that is about actual glyph metrics rather than
the token values themselves: the player bar's three responsive tiers at 900/1000/1100px, a 103-track list's row
numbers, the equalizer's value columns, a long title/artist, and a new fixture album (`app-fakes`' "World Mix",
`--fake-open-mixed-script`) with one track title per script — Latin, Cyrillic, Greek, Vietnamese, Japanese, Arabic.
