package com.vanwaaij.dunlin.ui.theme

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * The rule the whole phase rests on, as a test: **`ui/theme/` is the only place a colour is
 * written.** Everywhere else reads `MaterialTheme.colorScheme` or [LocalDesktopPalette].
 *
 * A lint rule would be the tidier home for this, but a custom lint check means a second
 * Gradle module and a `lint-checks` dependency for one rule; a unit test that reads the
 * source tree costs nothing and fails in the same `testDebugUnitTest` run the owner already
 * watches. It is deliberately dumb — a text scan — because the thing being prevented is
 * also dumb: someone pasting a hex value into a screen.
 */
class NoRawColoursTest {

    /** `Color(0x…)`, and the named constants that are just as raw (`Color.White`). */
    private val forbidden = listOf(
        Regex("""Color\(0x"""),
        Regex("""Color\.(White|Black|Red|Green|Blue|Gray|LightGray|DarkGray|Yellow|Cyan|Magenta)\b"""),
    )

    @Test
    fun `no screen or component writes a colour of its own`() {
        val ui = uiSources()
        assumeTrue(ui != null)
        val offenders = ui!!.walkTopDown()
            .filter { it.isFile && it.extension == "kt" }
            .filterNot { it.parentFile.name == "theme" }
            .filter { file -> forbidden.any { it.containsMatchIn(file.readText()) } }
            .map { it.name }
            .toSortedSet()
        assertEquals(
            "a colour was written outside ui/theme: read it from MaterialTheme.colorScheme " +
                "or LocalDesktopPalette instead",
            emptySet<String>(),
            offenders,
        )
    }

    @Test
    fun `the theme itself is where the colours are`() {
        val ui = uiSources()
        assumeTrue(ui != null)
        // The complement of the test above: if this ever found nothing, the scan would be
        // looking at the wrong directory and the test above would be green for free.
        val writers = File(ui, "theme").walkTopDown()
            .filter { it.isFile && it.extension == "kt" }
            .count { file -> forbidden.any { it.containsMatchIn(file.readText()) } }
        org.junit.Assert.assertTrue("ui/theme writes no colours at all?", writers > 0)
    }

    /**
     * `app/src/main/kotlin/.../ui`, found from the unit test's working directory (the
     * module directory) and, failing that, from the repository root.
     */
    private fun uiSources(): File? {
        val relative = "src/main/kotlin/com/vanwaaij/dunlin/ui"
        val local = File(System.getProperty("user.dir") ?: ".", relative)
        if (local.isDirectory) return local
        return DesktopSource.file("apps/android/app/$relative")?.takeIf { it.isDirectory }
    }
}
