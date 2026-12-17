package com.vanwaaij.dunlin.ui.theme

import java.io.File

/**
 * Reads the desktop shell's own theme files out of the checkout the tests are running in,
 * so the Kotlin copies of its tokens can be compared against the Rust source rather than
 * against a second hand-written copy of it.
 *
 * Phase 20a split the old monolithic `theme.rs` into `theme/{dark,light,sizes,type_scale}.rs`
 * (`docs/design/implementation-20a.md`), so this reads those instead: colours from
 * `theme/dark.rs`/`theme/light.rs` (each a `palette()` function that mutates a
 * `sizes::base()` `Theme`, one `theme.field = rgb(0x......);` line per colour), sizes from
 * `theme/sizes.rs` (`base()`, a struct literal with one `field: px(......),` line per size,
 * shared by both palettes), and the type scale from `theme/type_scale.rs` (one
 * `pub const NAME: TypeStep = TypeStep { ... };` block per step).
 *
 * Found by walking up from the working directory (Gradle runs unit tests with the module
 * directory, `apps/android/app`, as `user.dir`) until a directory holds `theme/dark.rs`. A
 * checkout that does not have it — a source archive of `apps/android` alone — makes every
 * `*Rs` property null, and the tests that need one skip instead of failing: they are a
 * drift alarm, not a reason an Android-only build cannot be tested. Once a file IS found,
 * though, a parse that comes back empty is a bug in this parser or a restructuring of the
 * Rust it has not caught up with — never a reason to quietly skip — so every parsing
 * function here throws loudly on an empty result instead of returning it.
 */
object DesktopSource {

    private const val THEME_DIR = "crates/app-ui/src/theme"
    private const val DARK_RS = "$THEME_DIR/dark.rs"
    private const val LIGHT_RS = "$THEME_DIR/light.rs"
    private const val SIZES_RS = "$THEME_DIR/sizes.rs"
    private const val TYPE_SCALE_RS = "$THEME_DIR/type_scale.rs"

    val repoRoot: File? by lazy {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, DARK_RS).isFile) dir = dir.parentFile
        dir
    }

    val darkRs: String? by lazy { repoRoot?.let { File(it, DARK_RS).readText() } }
    val lightRs: String? by lazy { repoRoot?.let { File(it, LIGHT_RS).readText() } }
    val sizesRs: String? by lazy { repoRoot?.let { File(it, SIZES_RS).readText() } }
    val typeScaleRs: String? by lazy { repoRoot?.let { File(it, TYPE_SCALE_RS).readText() } }

    /** Any of the four used as the "is the repo in this checkout at all" probe. */
    val themeRs: String? get() = darkRs

    fun file(relative: String): File? = repoRoot?.let { File(it, relative) }

    /**
     * The body of `dark.rs` or `light.rs`'s `palette()` function, from its `pub(super) fn`
     * line to the `theme` it returns. Both files are a flat list of
     * `theme.field = rgb(0x......);` lines plus one `theme.eq_point_colors = [ ... ];`
     * array, so a line-by-line parse is enough — and a parse that stops working is itself a
     * signal that the file has been restructured and this parser should be looked at.
     */
    private fun paletteBody(name: String): String {
        val source = requireNotNull(if (name == "dark") darkRs else lightRs) {
            "theme/$name.rs is not in this checkout"
        }
        val start = source.indexOf("pub(super) fn palette() -> Theme {")
        require(start >= 0) { "theme/$name.rs has no `pub(super) fn palette()` any more" }
        val end = source.indexOf("\n    theme\n}", start)
        require(end > start) { "theme/$name.rs: `palette()` is not closed as expected" }
        return source.substring(start, end)
    }

    private val COLOUR = Regex("""^\s*theme\.(\w+) = rgb\(0x([0-9a-fA-F]{6})\);$""")
    private val SIZE = Regex("""^\s*(\w+): px\(([0-9.]+)\),$""")
    private val ARRAY_COLOUR = Regex("""rgb\(0x([0-9a-fA-F]{6})\)""")

    /** Every `theme.field = rgb(0x......);` of `dark.rs`/`light.rs`'s `palette()`. */
    fun colours(name: String): Map<String, String> {
        val result = paletteBody(name).lineSequence()
            .mapNotNull { COLOUR.matchEntire(it) }
            .associate { it.groupValues[1] to it.groupValues[2].lowercase() }
        require(result.isNotEmpty()) { "theme/$name.rs: parsed no colours out of palette()" }
        return result
    }

    /** Every `field: px(...)` of `sizes.rs`'s `base()`, shared by both palettes. */
    fun sizes(): Map<String, Float> {
        val source = requireNotNull(sizesRs) { "theme/sizes.rs is not in this checkout" }
        val start = source.indexOf("pub(super) fn base() -> Theme {")
        require(start >= 0) { "theme/sizes.rs has no `pub(super) fn base()` any more" }
        val end = source.indexOf("\n}", start)
        require(end > start) { "theme/sizes.rs: `base()` is not closed as expected" }
        val result = source.substring(start, end).lineSequence()
            .mapNotNull { SIZE.matchEntire(it) }
            .associate { it.groupValues[1] to it.groupValues[2].toFloat() }
        require(result.isNotEmpty()) { "theme/sizes.rs: parsed no sizes out of base()" }
        return result
    }

    /**
     * The `rgb(0x......)` entries of one `theme.field = [ ... ];` array of `dark.rs`'s or
     * `light.rs`'s `palette()`, in order — `eq_point_colors`, which is the only array token
     * and so is not matched by [colours]' own line regex (its entries have no `theme.field =`
     * in front of them).
     */
    fun colourArray(name: String, field: String): List<String> {
        val body = paletteBody(name)
        val start = body.indexOf("theme.$field = [")
        require(start >= 0) { "theme/$name.rs has no `$field` array any more" }
        val end = body.indexOf("];", start)
        require(end > start) { "theme/$name.rs: `$field` array is not closed as expected" }
        val result = ARRAY_COLOUR.findAll(body.substring(start, end))
            .map { it.groupValues[1].lowercase() }
            .toList()
        require(result.isNotEmpty()) { "theme/$name.rs: `$field` array parsed to nothing" }
        return result
    }

    /** One `pub const NAME: TypeStep = TypeStep { size, line_height, weight };` block. */
    data class RustStep(val size: Float, val lineHeight: Float, val weight: Float)

    private val TYPE_STEP = Regex(
        """pub const (\w+): TypeStep = TypeStep \{\s*""" +
            """size: px\(([0-9.]+)\),\s*""" +
            """line_height: px\(([0-9.]+)\),\s*""" +
            """weight: FontWeight::(\w+),\s*""" +
            """\};""",
    )

    private val RUST_WEIGHTS = mapOf("NORMAL" to 400f, "SEMIBOLD" to 600f, "BOLD" to 700f)

    /** Every named step of `type_scale.rs`, keyed by its `const` name (`"DISPLAY"`, ...). */
    fun typeSteps(): Map<String, RustStep> {
        val source = requireNotNull(typeScaleRs) { "theme/type_scale.rs is not in this checkout" }
        val result = TYPE_STEP.findAll(source).associate { match ->
            val (name, size, lineHeight, weight) = match.destructured
            val weightValue = requireNotNull(RUST_WEIGHTS[weight]) {
                "theme/type_scale.rs: unknown FontWeight::$weight for $name"
            }
            name to RustStep(size.toFloat(), lineHeight.toFloat(), weightValue)
        }
        require(result.isNotEmpty()) { "theme/type_scale.rs: parsed no TypeStep constants" }
        return result
    }
}
