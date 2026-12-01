package com.vanwaaij.dunlin.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * That no text style was invented: every one of Material's roles is a step of the desktop's
 * own scale, in the device's own sans, at one of the two weights the desktop uses.
 *
 * Read back by reflection so a Material release that adds a role cannot slip through with
 * Material's default (`Medium`, 500, in a family of Material's choosing) still on it.
 */
class TypographyTest {

    private val steps = listOf(
        DesktopType.xs,
        DesktopType.sm,
        DesktopType.md,
        DesktopType.lg,
        DesktopType.xl,
        DesktopType.lyrics,
    )

    @Test
    fun `every style is a step of the desktop's scale`() {
        val styles = stylesOf(DunlinTypography)
        assertEquals("Material's type roles changed", 15, styles.size)
        styles.forEach { (role, style) ->
            val step = DesktopType.Step(style.fontSize, style.lineHeight)
            assertTrue(
                "typography.$role is ${style.fontSize}/${style.lineHeight}, " +
                    "which is not a step of the desktop's scale",
                steps.contains(step),
            )
        }
    }

    @Test
    fun `every style is in the device's own sans`() {
        stylesOf(DunlinTypography).forEach { (role, style) ->
            assertEquals("typography.$role", DesktopType.family, style.fontFamily)
        }
    }

    @Test
    fun `only the two weights the desktop uses appear`() {
        val allowed = setOf(FontWeight.Normal, FontWeight.Bold)
        stylesOf(DunlinTypography).forEach { (role, style) ->
            assertTrue("typography.$role is ${style.fontWeight}", allowed.contains(style.fontWeight))
        }
    }

    @Test
    fun `the body of the app is the size the desktop renders at`() {
        // gpui's rem is the kit's font_size, px(16.), and every Dunlin desktop view inherits
        // it; `md` is that size, and these are the roles the screens use for a title line.
        assertEquals(16.sp, DunlinTypography.titleMedium.fontSize)
        assertEquals(16.sp, DunlinTypography.bodyLarge.fontSize)
    }

    @Test
    fun `the lyric step is theme_rs' own lyric size at a phi line height`() {
        assumeTrue(DesktopSource.themeRs != null)
        val rust = DesktopSource.sizes("dark")
        assertEquals(rust.getValue("lyrics_text"), DesktopType.lyrics.size.value, 0.001f)
        assertEquals(
            (rust.getValue("lyrics_text") * DesktopType.PHI).toInt().toFloat(),
            DesktopType.lyrics.lineHeight.value,
            0.001f,
        )
        assertTrue(DesktopType.PHI > 1.6f && DesktopType.PHI < 1.62f)
    }

    /**
     * The type roles this app can set. Material's fifteen `*Emphasized` roles are left out
     * because they cannot be set — the `Typography` constructor that takes them is
     * `internal` in material3 — and no component this app draws reads them.
     */
    private fun stylesOf(typography: Typography): Map<String, TextStyle> =
        Typography::class.java.methods
            .filter { it.parameterCount == 0 && it.returnType == TextStyle::class.java }
            .associate {
                it.name.removePrefix("get").replaceFirstChar(Char::lowercaseChar) to
                    it.invoke(typography) as TextStyle
            }
            // material3 1.4.0 compiles them to `getTitleLargeEmphasized$material3`: they are
            // internal, which is exactly why they are not ours to set.
            .filterKeys { !it.contains("Emphasized") }
}
