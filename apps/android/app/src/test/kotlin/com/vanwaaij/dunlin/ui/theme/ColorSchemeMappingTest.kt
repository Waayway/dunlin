package com.vanwaaij.dunlin.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Material-role table in [DunlinColorSchemes], asserted rather than documented.
 *
 * The roles are read back by reflection, not named one by one, so the test fails when
 * Material 3 *adds* a role the scheme does not map — which is the failure that matters: an
 * unmapped role silently keeps Material's baseline purple, and nothing in a screenshot of
 * Home would make that obvious until the one dialog that uses it opens.
 */
class ColorSchemeMappingTest {

    @Test
    fun `the dark scheme is the desktop's dark tokens, role for role`() {
        assertMaps(DarkColorScheme, DesktopTokens.Dark)
    }

    @Test
    fun `the light scheme is the desktop's light tokens, role for role`() {
        assertMaps(LightColorScheme, DesktopTokens.Light)
    }

    @Test
    fun `the two schemes really are two`() {
        assertNotEquals(hex(DarkColorScheme.background), hex(LightColorScheme.background))
        assertNotEquals(hex(DarkColorScheme.onSurface), hex(LightColorScheme.onSurface))
    }

    @Test
    fun `the veil behind a sheet is dark in both schemes`() {
        assertEquals(hex(DesktopTokens.Dark.background), hex(DarkColorScheme.scrim))
        assertEquals(hex(DesktopTokens.Dark.background), hex(LightColorScheme.scrim))
    }

    @Test
    fun `what Material puts on a filled error is readable on it`() {
        // theme.rs checks `danger` as *text* on a background, because the desktop never
        // fills a shape with it. Material does (`Snackbar`, a filled error button), so the
        // pair this scheme chose gets the same 4.5:1 bar the desktop holds itself to.
        for ((name, scheme) in listOf("dark" to DarkColorScheme, "light" to LightColorScheme)) {
            val ratio = contrastRatio(scheme.onError, scheme.error)
            assertTrue("$name: onError on error is only %.2f:1".format(ratio), ratio >= 4.5f)
        }
    }

    private fun assertMaps(scheme: ColorScheme, palette: DesktopPalette) {
        val actual = rolesOf(scheme)
        val expected = expected(palette)
        assertTrue("reflection found no colour roles at all", actual.size >= 36)
        assertEquals(
            "Material's colour roles and this app's mapping of them have diverged",
            expected.keys.toSortedSet(),
            actual.keys.toSortedSet(),
        )
        expected.forEach { (role, token) ->
            assertEquals("colorScheme.$role", token, actual.getValue(role))
        }
    }

    /**
     * Every `Color` property of [ColorScheme], as `role` to `aarrggbb`. A `Color` is a
     * value class, so its getter is name-mangled (`getPrimary-0d7_KjU`) and returns the
     * packed `ULong` as a `long` — which is exactly what makes these easy to tell apart
     * from any other getter the class may grow.
     */
    private fun rolesOf(scheme: ColorScheme): Map<String, String> =
        ColorScheme::class.java.methods
            .filter {
                it.parameterCount == 0 &&
                    it.returnType == java.lang.Long.TYPE &&
                    it.name.startsWith("get") &&
                    it.name.contains('-')
            }
            .associate { method ->
                val role = method.name.removePrefix("get").substringBefore('-')
                    .replaceFirstChar(Char::lowercaseChar)
                role to packedHex(method.invoke(scheme) as Long)
            }

    private fun expected(p: DesktopPalette): Map<String, String> = with(p) {
        mapOf(
            "primary" to accent,
            "onPrimary" to accentText,
            "primaryContainer" to selection,
            "onPrimaryContainer" to text,
            "inversePrimary" to accent,
            "secondary" to accent,
            "onSecondary" to accentText,
            "secondaryContainer" to surfaceActive,
            "onSecondaryContainer" to text,
            "tertiary" to accent,
            "onTertiary" to accentText,
            "tertiaryContainer" to surfaceActive,
            "onTertiaryContainer" to text,
            "background" to background,
            "onBackground" to text,
            "surface" to surface,
            "onSurface" to text,
            "surfaceVariant" to surfaceHover,
            "onSurfaceVariant" to textMuted,
            "surfaceTint" to surface,
            "inverseSurface" to surface,
            "inverseOnSurface" to text,
            "error" to danger,
            "onError" to accentText,
            "errorContainer" to surfaceActive,
            "onErrorContainer" to danger,
            "outline" to border,
            "outlineVariant" to border,
            "scrim" to SCRIM,
            "surfaceBright" to surface,
            "surfaceDim" to background,
            "surfaceContainer" to surface,
            "surfaceContainerHigh" to surface,
            "surfaceContainerHighest" to surface,
            "surfaceContainerLow" to surface,
            "surfaceContainerLowest" to surface,
            "primaryFixed" to selection,
            "primaryFixedDim" to accent,
            "onPrimaryFixed" to text,
            "onPrimaryFixedVariant" to textMuted,
            "secondaryFixed" to selection,
            "secondaryFixedDim" to accent,
            "onSecondaryFixed" to text,
            "onSecondaryFixedVariant" to textMuted,
            "tertiaryFixed" to selection,
            "tertiaryFixedDim" to accent,
            "onTertiaryFixed" to text,
            "onTertiaryFixedVariant" to textMuted,
        ).mapValues { hex(it.value) }
    }

    private fun hex(color: Color): String = "%08x".format(color.toArgb())

    /** The packed `Color.value` of an sRGB colour is its `aarrggbb` in the top 32 bits. */
    private fun packedHex(raw: Long): String = "%08x".format((raw ushr 32).toInt())

    /** WCAG contrast, the same arithmetic as `theme.rs`' `contrast_ratio`. */
    private fun contrastRatio(a: Color, b: Color): Float {
        val la = luminance(a)
        val lb = luminance(b)
        val hi = maxOf(la, lb)
        val lo = minOf(la, lb)
        return (hi + 0.05f) / (lo + 0.05f)
    }

    private fun luminance(color: Color): Float {
        fun channel(c: Float) =
            if (c <= 0.03928f) c / 12.92f else Math.pow(((c + 0.055f) / 1.055f).toDouble(), 2.4).toFloat()
        return 0.2126f * channel(color.red) + 0.7152f * channel(color.green) + 0.0722f * channel(color.blue)
    }
}
