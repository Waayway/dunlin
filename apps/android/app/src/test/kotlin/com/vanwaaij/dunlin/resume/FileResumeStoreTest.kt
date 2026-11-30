package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * The store on a real filesystem. These tests are the "survives process death" claim:
 * every one of them drops the store object and builds a new one over the same directory,
 * which is exactly what happens when Android kills the process and Android Auto starts it
 * again hours later.
 */
class FileResumeStoreTest {

    @get:Rule
    val folder = TemporaryFolder()

    private fun store(dir: File = folder.root) =
        FileResumeStore(dir, io = Dispatchers.Unconfined)

    private fun session(position: Long = 61_234, playedAt: Long = 1_000_000) = ResumeSession(
        queue = listOf(
            ResumeTrack("1", "First", "Artist", "Album", "ar-1", "al-1", 200_000, null, false),
            ResumeTrack("2", "Second", "Artist", "Album", "ar-1", "al-1", 180_000, null, true),
        ),
        currentIndex = 0,
        positionMs = position,
        shuffle = ShuffleMode.Tracks,
        repeat = RepeatMode.All,
        lastPlayedAtEpochMs = playedAt,
        context = ResumeContext(ResumeContextKind.Album, "al-1", "Album"),
    )

    @Test
    fun `nothing stored reads as null`() = runTest {
        assertNull(store().read())
    }

    @Test
    fun `survives dropping the in-memory objects`() = runTest {
        store().write(session())
        // A different instance, as after process death: only the files carry the state.
        assertEquals(session(), store().read())
    }

    @Test
    fun `a position write updates only the position`() = runTest {
        val first = store()
        first.write(session(position = 1_000, playedAt = 1_000))
        first.writePosition(positionMs = 95_000, atEpochMs = 2_000)
        val read = store().read()
        assertEquals(95_000L, read?.positionMs)
        assertEquals(2_000L, read?.lastPlayedAtEpochMs)
        assertEquals(2, read?.queue?.size)
    }

    @Test
    fun `an older position file does not override a newer session`() = runTest {
        val subject = store()
        subject.writePosition(positionMs = 5, atEpochMs = 1)
        subject.write(session(position = 70_000, playedAt = 9_999))
        assertEquals(70_000L, store().read()?.positionMs)
    }

    @Test
    fun `a truncated session file reads as nothing stored, and does not throw`() = runTest {
        store().write(session())
        val file = File(folder.root, "resume-session")
        file.writeText(file.readText().take(20))
        assertNull(store().read())
    }

    @Test
    fun `a session file from an unknown newer version reads as nothing stored`() = runTest {
        store().write(session())
        val file = File(folder.root, "resume-session")
        file.writeText(file.readText().replaceFirst("dunlin-resume 1", "dunlin-resume 99"))
        assertNull(store().read())
    }

    @Test
    fun `clear removes both files`() = runTest {
        val subject = store()
        subject.write(session())
        subject.clear()
        assertNull(store().read())
        assertFalse(File(folder.root, "resume-session").exists())
        assertFalse(File(folder.root, "resume-position").exists())
    }

    @Test
    fun `writes into a directory that does not exist yet`() = runTest {
        val dir = File(folder.root, "nested/resume")
        store(dir).write(session())
        assertEquals(session(), store(dir).read())
    }

    @Test
    fun `no temporary file is left behind`() = runTest {
        store().write(session())
        assertEquals(
            emptyList<String>(),
            folder.root.list()?.filter { it.endsWith(".tmp") }.orEmpty(),
        )
    }

    /** The brief asks for the size and the time of a 500-track snapshot on disk. */
    @Test
    fun `a 500 track snapshot is small and quick to write`() = runTest {
        val big = session().copy(
            queue = (1..500).map {
                ResumeTrack(
                    trackId = it.toString(),
                    title = "Track $it",
                    artist = "Artist $it",
                    album = "Album $it",
                    artistId = "ar-$it",
                    albumId = "al-$it",
                    durationMs = 200_000,
                    artworkUri = "https://example.invalid/$it.jpg",
                    fromUserQueue = false,
                )
            },
        )
        val subject = store()
        val started = System.nanoTime()
        subject.write(big)
        val writeMs = (System.nanoTime() - started) / 1_000_000.0
        val bytes = File(folder.root, "resume-session").length()
        val readStarted = System.nanoTime()
        val read = subject.read()
        val readMs = (System.nanoTime() - readStarted) / 1_000_000.0
        println("500 tracks on disk: $bytes bytes, write ${writeMs}ms, read ${readMs}ms")
        assertEquals(500, read?.queue?.size)
    }
}
