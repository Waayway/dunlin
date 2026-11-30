package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ResumeCodecTest {

    private fun track(id: String, title: String = "Title $id", userQueue: Boolean = false) = ResumeTrack(
        trackId = id,
        title = title,
        artist = "Artist $id",
        album = "Album $id",
        artistId = "ar-$id",
        albumId = "al-$id",
        durationMs = 214_000,
        artworkUri = "https://example.invalid/$id.jpg",
        fromUserQueue = userQueue,
    )

    private fun session(queue: List<ResumeTrack> = listOf(track("1"), track("2", userQueue = true))) =
        ResumeSession(
            queue = queue,
            currentIndex = 0,
            positionMs = 61_234,
            shuffle = ShuffleMode.KeepAlbumRuns,
            repeat = RepeatMode.All,
            lastPlayedAtEpochMs = 1_764_500_000_000,
            context = ResumeContext(ResumeContextKind.Album, "al-1", "Blue Hour"),
        )

    @Test
    fun `round trips a session`() {
        val original = session()
        assertEquals(original, ResumeCodec.decode(ResumeCodec.encode(original)))
    }

    @Test
    fun `round trips a title holding the separator, a backslash and a newline`() {
        val nasty = track("3", title = "A|B\\C\nD")
        val decoded = ResumeCodec.decode(ResumeCodec.encode(session(listOf(nasty))))
        assertEquals("A|B\\C\nD", decoded?.queue?.first()?.title)
    }

    @Test
    fun `keeps the user-queue split`() {
        val decoded = ResumeCodec.decode(ResumeCodec.encode(session()))
        assertEquals(listOf(false, true), decoded?.queue?.map { it.fromUserQueue })
    }

    @Test
    fun `null artwork survives as null, not as an empty string`() {
        val noArt = track("4").copy(artworkUri = null)
        val decoded = ResumeCodec.decode(ResumeCodec.encode(session(listOf(noArt))))
        assertNull(decoded?.queue?.first()?.artworkUri)
    }

    /**
     * The migration test: this is a literal version-1 payload. If the format ever changes
     * without a version bump and an old-version branch in [ResumeCodec.decode], this test
     * fails — which is the point, because the file on the owner's phone is written by the
     * version he installed last, not by the one being built.
     */
    @Test
    fun `decodes a stored version 1 payload`() {
        val stored = """
            dunlin-resume 1
            index 1
            position 42000
            shuffle On
            repeat One
            played 1764500000000
            context Playlist|pl-7|Late night
            t 101|First|Artist A|Album A|ar-1|al-1|200000|https://example.invalid/a.jpg|0
            t 102|Second|Artist B|Album B|ar-2|al-2|180000||1
        """.trimIndent()
        val session = ResumeCodec.decode(stored)
        assertNotNull(session)
        assertEquals(1, session?.currentIndex)
        assertEquals(42_000L, session?.positionMs)
        assertEquals(ShuffleMode.On, session?.shuffle)
        assertEquals(RepeatMode.One, session?.repeat)
        assertEquals(ResumeContextKind.Playlist, session?.context?.kind)
        assertEquals("pl-7", session?.context?.id)
        assertEquals(2, session?.queue?.size)
        assertEquals("Second", session?.current?.title)
        assertNull(session?.queue?.get(1)?.artworkUri)
    }

    @Test
    fun `a truncated file reads as nothing stored`() {
        val full = ResumeCodec.encode(session())
        val truncated = full.substring(0, full.length / 2)
        assertNull(ResumeCodec.decode(truncated))
    }

    @Test
    fun `an unknown newer version reads as nothing stored`() {
        val newer = ResumeCodec.encode(session()).replaceFirst("dunlin-resume 1", "dunlin-resume 2")
        assertNull(ResumeCodec.decode(newer))
    }

    @Test
    fun `garbage and empty input read as nothing stored`() {
        assertNull(ResumeCodec.decode(""))
        assertNull(ResumeCodec.decode("hello"))
        assertNull(ResumeCodec.decode("dunlin-resume 1\nindex x\n"))
    }

    @Test
    fun `an index outside the queue reads as nothing stored`() {
        val broken = ResumeCodec.encode(session()).replaceFirst("index 0", "index 9")
        assertNull(ResumeCodec.decode(broken))
    }

    /** The brief asks for the numbers; they are printed so the report can quote them. */
    @Test
    fun `a 500 track queue stays small and fast`() {
        val big = session((1..500).map { track(it.toString()) })
        val started = System.nanoTime()
        val encoded = ResumeCodec.encode(big)
        val decoded = ResumeCodec.decode(encoded)
        val elapsedMs = (System.nanoTime() - started) / 1_000_000.0
        println("500-track queue: ${encoded.length} bytes, encode+decode ${elapsedMs}ms")
        assertEquals(500, decoded?.queue?.size)
        assertTrue("expected under 128 KiB, was ${encoded.length}", encoded.length < 128 * 1024)
        assertTrue("expected under 500ms, was $elapsedMs", elapsedMs < 500)
    }

    @Test
    fun `position file round trips and rejects junk`() {
        val position = PositionCodec.Position(123_456, 1_764_500_000_000)
        assertEquals(position, PositionCodec.decode(PositionCodec.encode(position)))
        assertNull(PositionCodec.decode(""))
        assertNull(PositionCodec.decode("dunlin-position 1\n"))
        assertNull(PositionCodec.decode("dunlin-position 2\n1 2\n"))
        assertNull(PositionCodec.decode("dunlin-position 1\nx y\n"))
    }
}
