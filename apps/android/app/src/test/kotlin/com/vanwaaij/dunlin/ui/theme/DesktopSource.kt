package com.vanwaaij.dunlin.ui.theme

import java.io.File

/**
 * Reads the desktop shell's own `theme.rs` out of the checkout the tests are running in,
 * so the Kotlin copies of its tokens can be compared against the Rust source rather than
 * against a second hand-written copy of it.
 *
 * Found by walking up from the working directory (Gradle runs unit tests with the module
 * directory, `apps/android/app`, as `user.dir`) until a directory holds the file. A
 * checkout that does not have it — a source archive of `apps/android` alone — makes
 * [themeRs] null, and the tests that need it skip instead of failing: they are a
 * drift alarm, not a reason an Android-only build cannot be tested.
 */
object DesktopSource {

    private const val THEME_RS = "crates/app-ui/src/theme.rs"

    val repoRoot: File? by lazy {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, THEME_RS).isFile) dir = dir.parentFile
        dir
    }

    val themeRs: String? by lazy { repoRoot?.let { File(it, THEME_RS).readText() } }

    fun file(relative: String): File? = repoRoot?.let { File(it, relative) }

    /**
     * The body of one `Theme::<name>()` constructor, from its `pub fn` line to the `}` that
     * closes the `Self { ... }` literal. Both constructors are flat lists of
     * `field: rgb(0x......)` / `field: px(0.0)` lines, so a line-by-line parse is enough —
     * and a parse that stops working is itself a signal that theme.rs has been restructured
     * and this file should be looked at.
     */
    private fun body(name: String): String {
        val source = requireNotNull(themeRs) { "theme.rs is not in this checkout" }
        val start = source.indexOf("pub fn $name() -> Self {")
        require(start >= 0) { "theme.rs has no `pub fn $name()` any more" }
        val end = source.indexOf("\n    }", start)
        require(end > start) { "theme.rs: `pub fn $name()` is not closed as expected" }
        return source.substring(start, end)
    }

    private val COLOUR = Regex("""^\s*(\w+): rgb\(0x([0-9a-fA-F]{6})\),$""")
    private val SIZE = Regex("""^\s*(\w+): px\(([0-9.]+)\),$""")

    /** Every `field: rgb(0x......)` of `Theme::<name>()`, as `field_name` to `rrggbb`. */
    fun colours(name: String): Map<String, String> = body(name).lineSequence()
        .mapNotNull { COLOUR.matchEntire(it) }
        .associate { it.groupValues[1] to it.groupValues[2].lowercase() }

    /** Every `field: px(...)` of `Theme::<name>()`, as `field_name` to its value. */
    fun sizes(name: String): Map<String, Float> = body(name).lineSequence()
        .mapNotNull { SIZE.matchEntire(it) }
        .associate { it.groupValues[1] to it.groupValues[2].toFloat() }

    private val ARRAY_COLOUR = Regex("""rgb\(0x([0-9a-fA-F]{6})\)""")

    /**
     * The `rgb(0x......)` entries of one `field: [ ... ]` array of `Theme::<name>()`, in
     * order — `eq_point_colors`, which is the only array token and so is not matched by
     * [colours]' own line regex (its entries have no `field:` in front of them).
     */
    fun colourArray(name: String, field: String): List<String> {
        val body = body(name)
        val start = body.indexOf("$field: [")
        if (start < 0) return emptyList()
        val end = body.indexOf("],", start)
        if (end < start) return emptyList()
        return ARRAY_COLOUR.findAll(body.substring(start, end))
            .map { it.groupValues[1].lowercase() }
            .toList()
    }
}
