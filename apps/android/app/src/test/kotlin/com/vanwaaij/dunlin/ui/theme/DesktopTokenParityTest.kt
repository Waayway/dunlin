package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * The drift alarm: every value in [DesktopTokens] and [DesktopSizes] is compared against
 * the literal in the desktop shell's `crates/app-ui/src/theme/{dark,light,sizes}.rs`,
 * parsed out of this checkout while the test runs. Phase 20a split the old monolithic
 * `theme.rs` into those files (`docs/design/implementation-20a.md`); [DesktopSource]
 * reads the new layout.
 *
 * Why a parsing test and not a generated file: the desktop is the source of truth and it is
 * Rust, the Android app is Kotlin, and there is no build step between them (the Gradle
 * build must stay runnable without cargo). So the copy is written by hand and this test is
 * what makes the copy honest — change a colour on the desktop and the Android build goes
 * red naming the token, instead of the two slowly becoming different products.
 *
 * Skipped, not failed, when the Rust is not in the checkout: see [DesktopSource]. Once it
 * IS in the checkout, a parse that finds nothing is a bug, not a reason to skip — every
 * [DesktopSource] accessor throws loudly on an empty result, so a theme restructuring this
 * parser has not caught up with fails here rather than silently comparing nothing to
 * nothing.
 */
class DesktopTokenParityTest {

    @Test
    fun `the dark palette is the desktop's dark palette, token for token`() {
        assertPaletteMatches("dark", DesktopTokens.Dark)
    }

    @Test
    fun `the light palette is the desktop's light palette, token for token`() {
        assertPaletteMatches("light", DesktopTokens.Light)
    }

    @Test
    fun `the sizes are the desktop's sizes`() {
        assumeTrue(DesktopSource.themeRs != null)
        val rust = DesktopSource.sizes()
        sizes().forEach { (name, ours) ->
            val theirs = rust[name] ?: error("theme/sizes.rs has no `$name` any more")
            assertEquals("$name differs from theme/sizes.rs", theirs.dp, ours)
        }
    }

    @Test
    fun `every desktop colour token has an Android counterpart`() {
        assumeTrue(DesktopSource.themeRs != null)
        assertEquals(
            "theme/dark.rs gained or lost a colour token; DesktopPalette has to follow",
            DesktopSource.colours("dark").keys.map(::camelCase).toSortedSet(),
            colours(DesktopTokens.Dark).keys.toSortedSet(),
        )
    }

    @Test
    fun `the desktop sizes with no Android counterpart are the ones with no phone equivalent`() {
        assumeTrue(DesktopSource.themeRs != null)
        val missing = DesktopSource.sizes().keys - sizes().keys
        assertEquals(
            "a desktop size token appeared or disappeared: decide what the phone does with it",
            setOf(
                // Pointer-driven or window-only chrome a phone has none of; the reasons are
                // in DesktopSizes' own doc comment and in docs/theme-parity.md.
                "sidebar_width",
                // The desktop grows a track row's number column per extra digit so a
                // 12,000-track list lines up; a phone row shows no number at all
                // (`ui/components/TrackRow.kt` leads with the cover), so there is no
                // column to widen.
                "row_number_extra_char_width",
                "palette_width",
                "palette_list_height",
                "palette_top_gap",
                "lyrics_edge_pad",
                "volume_slider_width",
                "volume_slider_width_narrow",
                "volume_readout_width",
                "shortcut_chord_width",
                "player_bar_breakpoint_wide",
                "player_bar_breakpoint_medium",
                "player_bar_breakpoint_narrow",
                "now_playing_chrome_reserve",
                // The desktop's mouse hit box around the thin seek and volume rails (20 px);
                // a phone's touch targets are the 48 dp Material minimum already.
                "rail_hit_height",
                // The desktop's own two-tier page/card margin split; a phone screen has one
                // outer-margin token ([DesktopSizes.padding]/[Dimens.gutter]).
                "page_padding",
            ),
            missing,
        )
    }

    @Test
    fun `the pre-Compose window background is the desktop's dark background`() {
        val colours = DesktopSource.file("apps/android/app/src/main/res/values/colors.xml")
        assumeTrue(colours != null && colours.isFile)
        // The window the Activity shows before the first Compose frame. A different colour
        // here is the flash of a wrong-coloured window on every cold start.
        val text = colours!!.readText()
        val background = Regex("""name="window_background">#([0-9A-Fa-f]{8})<""")
            .find(text)?.groupValues?.get(1)
            ?: error("colors.xml has no window_background")
        assertEquals(hex(DesktopTokens.Dark.background), background.lowercase())
    }

    private fun assertPaletteMatches(name: String, palette: DesktopPalette) {
        assumeTrue(DesktopSource.themeRs != null)
        val rust = DesktopSource.colours(name)
        assertTrue("theme/$name.rs: palette() parsed to nothing", rust.size >= 14)
        colours(palette).forEach { (field, ours) ->
            val theirs = rust[snakeCase(field)] ?: error("theme/$name.rs has no `${snakeCase(field)}`")
            assertEquals(
                "$name.$field: theme/$name.rs says 0x$theirs",
                "ff$theirs",
                hex(ours),
            )
        }
    }

    /** `Color` to the `aarrggbb` text the Rust `rgb()` literal becomes with full alpha. */
    private fun hex(color: Color): String = "%08x".format(color.toArgb())

    private fun snakeCase(camel: String): String =
        camel.replace(Regex("([A-Z])")) { "_" + it.groupValues[1].lowercase() }

    private fun camelCase(snake: String): String =
        snake.split('_').mapIndexed { i, part ->
            if (i == 0) part else part.replaceFirstChar(Char::uppercaseChar)
        }.joinToString("")

    /**
     * Both sides' fields, named rather than reflected: a token that is added to
     * [DesktopPalette] without being added here would silently go unchecked, and the
     * key-set tests above are what catch a token added to theme/dark.rs.
     */
    private fun colours(p: DesktopPalette): Map<String, Color> = mapOf(
        "background" to p.background,
        "surface" to p.surface,
        "surfaceHover" to p.surfaceHover,
        "surfaceActive" to p.surfaceActive,
        "border" to p.border,
        "borderFocus" to p.borderFocus,
        "text" to p.text,
        "textMuted" to p.textMuted,
        "accent" to p.accent,
        "accentText" to p.accentText,
        "selection" to p.selection,
        "danger" to p.danger,
        "aiBadgeBg" to p.aiBadgeBg,
        "aiBadgeText" to p.aiBadgeText,
    )

    private fun sizes(): Map<String, Dp> = mapOf(
        "player_bar_height" to DesktopSizes.playerBarHeight,
        "player_bar_seek_row_height" to DesktopSizes.playerBarSeekRowHeight,
        "player_bar_controls_row_height" to DesktopSizes.playerBarControlsRowHeight,
        "cover_size" to DesktopSizes.coverSize,
        "row_height" to DesktopSizes.rowHeight,
        "list_heading_height" to DesktopSizes.listHeadingHeight,
        "radius" to DesktopSizes.radius,
        "radius_small" to DesktopSizes.radiusSmall,
        "radius_md" to DesktopSizes.radiusMd,
        "radius_lg" to DesktopSizes.radiusLg,
        "gap" to DesktopSizes.gap,
        "gap_small" to DesktopSizes.gapSmall,
        "padding" to DesktopSizes.padding,
        "row_number_width" to DesktopSizes.rowNumberWidth,
        "small_cover_size" to DesktopSizes.smallCoverSize,
        "field_width" to DesktopSizes.fieldWidth,
        "icon_size" to DesktopSizes.iconSize,
        "icon_size_large" to DesktopSizes.iconSizeLarge,
        "play_button_size" to DesktopSizes.playButtonSize,
        "icon_button_size" to DesktopSizes.iconButtonSize,
        "row_icon_button_width" to DesktopSizes.rowIconButtonWidth,
        "rail_height" to DesktopSizes.railHeight,
        "rail_height_hover" to DesktopSizes.railHeightHover,
        "row_favorite_width" to DesktopSizes.rowFavoriteWidth,
        "row_quality_width" to DesktopSizes.rowQualityWidth,
        "row_duration_width" to DesktopSizes.rowDurationWidth,
        "now_playing_cover_max" to DesktopSizes.nowPlayingCoverMax,
        "lyrics_line_gap" to DesktopSizes.lyricsLineGap,
        // Phase 18: the phone draws the same equalizer graph the desktop page does, so
        // these stopped being desktop-only. `eq_band_label_width`/`eq_band_value_width`
        // were the *ten-band* equalizer's row widths and phase 11 removed them from
        // theme.rs, which is why they are no longer in the exemption list above.
        "eq_graph_height" to DesktopSizes.eqGraphHeight,
        "eq_handle_size" to DesktopSizes.eqHandleSize,
        "eq_handle_size_selected" to DesktopSizes.eqHandleSizeSelected,
        "eq_field_value_width" to DesktopSizes.eqFieldValueWidth,
        "eq_field_slider_width" to DesktopSizes.eqFieldSliderWidth,
        "eq_handle_font_size" to DesktopSizes.eqHandleFontSize,
        "eq_handle_font_size_small" to DesktopSizes.eqHandleFontSizeSmall,
    )

    @Test
    fun `the equalizer handle colours are the desktop's eight, in order`() {
        assumeTrue(DesktopSource.themeRs != null)
        mapOf("dark" to DesktopEqPointColors.Dark, "light" to DesktopEqPointColors.Light)
            .forEach { (name, ours) ->
                val theirs = DesktopSource.colourArray(name, "eq_point_colors")
                assertEquals("theme/$name.rs: eq_point_colors parsed to nothing", 8, theirs.size)
                assertEquals("$name eq_point_colors has a different length", theirs.size, ours.size)
                theirs.forEachIndexed { index, hex ->
                    assertEquals("$name eq_point_colors[$index]", "ff$hex", hex(ours[index]))
                }
            }
    }

    @Test
    fun `point colours wrap the way the desktop's index modulo length does`() {
        val colours = DesktopEqPointColors.Dark
        assertEquals(colours[0], DesktopEqPointColors.of(colours, 0))
        assertEquals(colours[7], DesktopEqPointColors.of(colours, 7))
        // Twelve points, eight colours: point 9 is colour 1 again, on both machines.
        assertEquals(colours[0], DesktopEqPointColors.of(colours, 8))
        assertEquals(colours[3], DesktopEqPointColors.of(colours, 11))
    }
}
