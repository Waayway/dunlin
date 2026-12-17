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
 * own eight-step scale, in the bundled Manrope, at one of the three weights the desktop
 * uses. [DesktopSource.typeSteps] parses `theme/type_scale.rs` at test time, so a size,
 * line height or weight that drifts from the Rust fails here instead of only showing up as
 * a visual regression.
 *
 * Read back by reflection so a Material release that adds a role cannot slip through with
 * Material's default (`Medium`, 500, in a family of Material's choosing) still on it.
 */
class TypographyTest {

    private val steps = listOf(
        DesktopType.display,
        DesktopType.title1,
        DesktopType.title2,
        DesktopType.title3,
        DesktopType.body,
        DesktopType.caption,
        DesktopType.label,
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
    fun `every style is in the bundled Manrope`() {
        stylesOf(DunlinTypography).forEach { (role, style) ->
            assertEquals("typography.$role", DesktopType.family, style.fontFamily)
        }
    }

    @Test
    fun `only the three weights the desktop uses appear`() {
        val allowed = setOf(FontWeight.Normal, FontWeight.SemiBold, FontWeight.Bold)
        stylesOf(DunlinTypography).forEach { (role, style) ->
            assertTrue("typography.$role is ${style.fontWeight}", allowed.contains(style.fontWeight))
        }
    }

    @Test
    fun `the body of the app is the size the desktop renders at`() {
        // The owner's "one 16 px body" decision: every Dunlin view, desktop or phone,
        // renders row and menu text at 16 sp/px; `md` from the old five-step scale and
        // `body` from the new eight-step one are both that size.
        assertEquals(16.sp, DunlinTypography.titleMedium.fontSize)
        assertEquals(16.sp, DunlinTypography.bodyLarge.fontSize)
    }

    @Test
    fun `every named step matches the desktop's type scale, token for token`() {
        assumeTrue(DesktopSource.themeRs != null)
        val rust = DesktopSource.typeSteps()
        mapOf(
            "DISPLAY" to DesktopType.display,
            "TITLE_1" to DesktopType.title1,
            "TITLE_2" to DesktopType.title2,
            "TITLE_3" to DesktopType.title3,
            "BODY" to DesktopType.body,
            "CAPTION" to DesktopType.caption,
            "LABEL" to DesktopType.label,
        ).forEach { (name, step) ->
            val theirs = rust[name] ?: error("type_scale.rs has no `$name` any more")
            assertEquals("$name: size", theirs.size, step.size.value, 0.001f)
            assertEquals("$name: line height", theirs.lineHeight, step.lineHeight.value, 0.001f)
        }
    }

    @Test
    fun `the lyric step is the desktop's lyric step, active and inactive, at a fixed line height`() {
        // Phase 20a removed `lyrics_text` from the desktop's size tokens in favour of this
        // type-scale step (`docs/design/implementation-20a.md`): the active and inactive
        // lyric lines share one size and line height and differ only by weight, which is
        // why [DesktopType.lyrics] is one step shared by `displayLarge`/`displayMedium`
        // rather than two.
        assumeTrue(DesktopSource.themeRs != null)
        val rust = DesktopSource.typeSteps()
        val active = rust["LYRICS_ACTIVE"] ?: error("type_scale.rs has no `LYRICS_ACTIVE` any more")
        val inactive = rust["LYRICS_INACTIVE"] ?: error("type_scale.rs has no `LYRICS_INACTIVE` any more")
        assertEquals("LYRICS_ACTIVE: size", active.size, DesktopType.lyrics.size.value, 0.001f)
        assertEquals("LYRICS_ACTIVE: line height", active.lineHeight, DesktopType.lyrics.lineHeight.value, 0.001f)
        assertEquals("LYRICS_INACTIVE: size", inactive.size, DesktopType.lyrics.size.value, 0.001f)
        assertEquals(
            "LYRICS_INACTIVE: line height",
            inactive.lineHeight,
            DesktopType.lyrics.lineHeight.value,
            0.001f,
        )
        assertEquals("LYRICS_ACTIVE: weight", 600f, active.weight, 0.001f)
        assertEquals("LYRICS_INACTIVE: weight", 400f, inactive.weight, 0.001f)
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
