package com.vanwaaij.dunlin.domain

import com.vanwaaij.dunlin.ui.theme.DesktopSource
import org.junit.Assert.assertEquals
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * The drift alarm for [EqLimits] and [label] — the same technique [DesktopSource] already
 * uses for the theme tokens: the Rust source is parsed out of the checkout while the test
 * runs, so a range or a label changed on the shared side fails the Android build by name
 * instead of leaving a slider that ends somewhere the core does not.
 *
 * Skipped, not failed, when the Rust crates are not in the checkout.
 */
class EqLimitsParityTest {

    @Test
    fun `the point ranges are app-core's own`() {
        val source = rust("crates/app-core/src/eq_point.rs") ?: return
        assertEquals(EqLimits.MIN_FREQUENCY_HZ, constant(source, "MIN_FREQUENCY_HZ"))
        assertEquals(EqLimits.MAX_FREQUENCY_HZ, constant(source, "MAX_FREQUENCY_HZ"))
        assertEquals(EqLimits.MIN_GAIN_DB, constant(source, "MIN_GAIN_DB"))
        assertEquals(EqLimits.MAX_GAIN_DB, constant(source, "MAX_GAIN_DB"))
        assertEquals(EqLimits.MIN_Q, constant(source, "MIN_Q"))
        assertEquals(EqLimits.MAX_Q, constant(source, "MAX_Q"))
    }

    @Test
    fun `the point count is app-core's own`() {
        val source = rust("crates/app-core/src/parametric_eq.rs") ?: return
        assertEquals(EqLimits.MIN_POINTS.toFloat(), constant(source, "MIN_POINTS"))
        assertEquals(EqLimits.MAX_POINTS.toFloat(), constant(source, "MAX_POINTS"))
    }

    @Test
    fun `the pre-amp range is app-core's own`() {
        val source = rust("crates/app-core/src/equalizer_settings.rs") ?: return
        assertEquals(EqLimits.PREAMP_MIN_DB, constant(source, "PREAMP_MIN_DB"))
        assertEquals(EqLimits.PREAMP_MAX_DB, constant(source, "PREAMP_MAX_DB"))
    }

    @Test
    fun `the graph sample rate, the shared Q and the profile cap are app-core's own`() {
        rust("crates/app-core/src/eq_response.rs")?.let {
            assertEquals(EqLimits.GRAPH_SAMPLE_RATE.toFloat(), constant(it, "GRAPH_SAMPLE_RATE"))
        }
        rust("crates/app-core/src/eq_bands.rs")?.let {
            assertEquals(EqLimits.DEFAULT_Q, constant(it, "EQ_BAND_Q"))
        }
        rust("crates/app-core/src/eq_profiles.rs")?.let {
            assertEquals(EqLimits.MAX_OUTPUT_PROFILES.toFloat(), constant(it, "MAX_OUTPUT_PROFILES"))
        }
    }

    @Test
    fun `every label is the word the desktop uses`() {
        rust("crates/eq-design/src/band_kind.rs")?.let { source ->
            BandKind.entries.forEach { kind ->
                assertEquals("BandKind::${kind.name}", arm(source, kind.name), kind.label)
            }
        }
        rust("crates/app-core/src/eq_preset.rs")?.let { source ->
            EqPreset.entries.forEach { preset ->
                assertEquals("EqPreset::${preset.name}", arm(source, preset.name), preset.label)
            }
        }
        rust("crates/app-core/src/output_kind.rs")?.let { source ->
            OutputKind.entries.forEach { kind ->
                assertEquals("OutputKind::${kind.name}", arm(source, kind.name), kind.label)
            }
        }
    }

    @Test
    fun `uses_gain names exactly the three kinds that have a level, as eq-design says`() {
        val source = rust("crates/eq-design/src/band_kind.rs") ?: return
        // `fn uses_gain` is `matches!(self, Self::Peak | Self::LowShelf | Self::HighShelf)`:
        // what is asserted is which kinds it names, not how the match is spelled.
        val body = source.substringAfter("fn uses_gain").substringBefore("\n    }")
        BandKind.entries.forEach { kind ->
            val named = body.contains("Self::${kind.name}")
            assertEquals("BandKind::${kind.name} in uses_gain", named, kind.usesGain)
        }
    }

    /** The source of a Rust file, or null (and the caller returns) when it is absent. */
    private fun rust(path: String): String? {
        val file = DesktopSource.file(path)
        assumeTrue(DesktopSource.repoRoot != null)
        return file?.takeIf { it.isFile }?.readText()
    }

    /** `pub const NAME: T = <number>;` — the value, whatever the type and separators. */
    private fun constant(source: String, name: String): Float {
        val match = Regex("""\b$name\s*:\s*\w+\s*=\s*(-?[0-9_.]+)\s*;""").find(source)
            ?: error("the Rust side no longer has `$name`")
        return match.groupValues[1].replace("_", "").toFloat()
    }

    /** `Self::Name => "label",` — the string on the right of a `label()` match arm. */
    private fun arm(source: String, name: String): String =
        Regex("""Self::$name\s*=>\s*"([^"]*)"""").find(source)?.groupValues?.get(1)
            ?: error("the Rust side no longer labels `$name`")
}
