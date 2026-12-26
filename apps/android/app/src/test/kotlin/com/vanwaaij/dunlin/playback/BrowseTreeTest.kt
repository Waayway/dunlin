package com.vanwaaij.dunlin.playback

import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.resume.ResumeSession
import com.vanwaaij.dunlin.resume.ResumeStore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class BrowseTreeTest {

    private object NoResume : ResumeStore {
        override suspend fun read(): ResumeSession? = null
        override suspend fun write(session: ResumeSession) = Unit
        override suspend fun writePosition(positionMs: Long, atEpochMs: Long) = Unit
        override suspend fun clear() = Unit
    }

    private val tree = BrowseTree(FakeBackend(), NoResume)

    @Test
    fun `the root offers no Search folder -- the car's own search box drives onSearch`() =
        runBlocking {
            // D-26: a "Search" folder that is always empty just opened to nothing in a car.
            val titles = tree.children(MediaNode.Root).map { it.mediaMetadata.title }
            assertFalse(titles.any { it == "Search" })
            assertNull(MediaIds.decode("node/search"))
        }

    @Test
    fun `the root is Recent, Playlists, Albums and Favourites, in that order`() = runBlocking {
        val titles = tree.children(MediaNode.Root).map { it.mediaMetadata.title.toString() }
        assertEquals(listOf("Recent", "Playlists", "Albums", "Favourites"), titles)
    }
}
