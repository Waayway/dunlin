package com.vanwaaij.dunlin.images

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** What `CoverArt` decides before Compose is involved, and when the gradient is drawn. */
class CoverModelsTest {

    @Before
    fun resetCounters() = ImageCounters.reset()

    @Test
    fun `no url is a placeholder with no reason`() {
        assertEquals(
            CoverModel.Placeholder(null),
            CoverModels.of(null, "A", CoverSize.Row, CoverKind.Standard),
        )
        assertEquals(
            CoverModel.Placeholder(null),
            CoverModels.of("  ", "A", CoverSize.Row, CoverKind.Standard),
        )
    }

    @Test
    fun `a tidal url is loaded at the size the surface asked for`() {
        val model = CoverModels.of(
            "https://resources.tidal.com/images/a/b/640x640.jpg",
            "A",
            CoverSize.Row,
            CoverKind.Standard,
        )
        assertEquals(
            CoverModel.Load("https://resources.tidal.com/images/a/b/160x160.jpg"),
            model,
        )
    }

    @Test
    fun `a disallowed url is a placeholder carrying the reason`() {
        val model = CoverModels.of("http://example.com/a.jpg", "A", CoverSize.Row, CoverKind.Standard)
        val placeholder = model as CoverModel.Placeholder
        assertTrue(placeholder.reason!!.contains("not https"))
    }

    @Test
    fun `a fixture url carries the initial as a fragment`() {
        assertEquals(
            CoverModel.Load("fixture://album/3#B"),
            CoverModels.of("fixture://album/3", "B", CoverSize.Row, CoverKind.Standard),
        )
    }

    @Test
    fun `a fixture url with no initial gets no fragment`() {
        assertEquals(
            CoverModel.Load("fixture://album/3"),
            CoverModels.of("fixture://album/3", "", CoverSize.Row, CoverKind.Standard),
        )
    }

    @Test
    fun `the initial is the first character upper-cased`() {
        assertEquals("B", CoverModels.initialOf("blue hour"))
        assertEquals("", CoverModels.initialOf(""))
    }

    @Test
    fun `the gradient is drawn in every phase but a shown image`() {
        assertTrue(CoverPhases.showsFallback(CoverPhase.None))
        assertTrue(CoverPhases.showsFallback(CoverPhase.Loading))
        assertTrue(CoverPhases.showsFallback(CoverPhase.Failed))
        assertFalse(CoverPhases.showsFallback(CoverPhase.Shown))
    }

    @Test
    fun `the initial is never drawn over a loaded image and never when switched off`() {
        assertTrue(CoverPhases.showsInitial(CoverPhase.Loading, showInitial = true))
        assertFalse(CoverPhases.showsInitial(CoverPhase.Shown, showInitial = true))
        assertFalse(CoverPhases.showsInitial(CoverPhase.Loading, showInitial = false))
    }

    @Test
    fun `the counters report a rejection and nothing else`() {
        assertEquals("no covers loaded yet", ImageCounters.describe())
        ImageCounters.rejected("host not allowed: example.com")
        assertTrue(ImageCounters.describe().contains("rejected by the allow-list"))
        ImageCounters.succeeded(ImageSourceKind.Memory)
        ImageCounters.succeeded(ImageSourceKind.Network)
        val line = ImageCounters.describe()
        assertTrue(line, line.contains("2 ok (1 memory, 0 disk, 1 network)"))
    }
}
