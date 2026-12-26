package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.HomeItem
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.QueueOrigin
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.TrackId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dunlin_ffi.AudioCacheLimit as FfiAudioCacheLimit
import uniffi.dunlin_ffi.BufferAhead as FfiBufferAhead
import uniffi.dunlin_ffi.LoginStatus as FfiLoginStatus
import uniffi.dunlin_ffi.PlaySource as FfiPlaySource
import uniffi.dunlin_ffi.Quality as FfiQuality
import uniffi.dunlin_ffi.RepeatMode as FfiRepeatMode
import uniffi.dunlin_ffi.ShuffleMode as FfiShuffleMode
import uniffi.dunlin_ffi.SleepTimer as FfiSleepTimer

/**
 * The adapter's mapping functions, against the real generated UniFFI types.
 *
 * These run on the JVM and never load `libdunlin_ffi.so`: the generated records and enums
 * are plain Kotlin data classes, and only *calling* the core touches JNA. So this suite
 * does prove the mapping against the types the phone will really see, and proves nothing
 * at all about the native library.
 */
class MappingTest {

    // ---- enums ----

    @Test
    fun `every quality tier maps, including the one that was renamed`() {
        assertEquals(Quality.Normal, EnumMapping.quality(FfiQuality.NORMAL))
        assertEquals(Quality.High, EnumMapping.quality(FfiQuality.HIGH))
        assertEquals(Quality.Lossless, EnumMapping.quality(FfiQuality.LOSSLESS))
        assertEquals(Quality.HiRes, EnumMapping.quality(FfiQuality.HI_RES))
        // F-12: the codec-truthful word the desktop pill shows, not a separate Android one.
        assertEquals("AAC", Quality.Normal.label)
    }

    @Test
    fun `shuffle and repeat round trip through the FFI names`() {
        ShuffleMode.entries.forEach { mode ->
            assertEquals(mode, EnumMapping.shuffle(EnumMapping.shuffle(mode)))
        }
        RepeatMode.entries.forEach { mode ->
            assertEquals(mode, EnumMapping.repeat(EnumMapping.repeat(mode)))
        }
        assertEquals(FfiShuffleMode.TRACKS, EnumMapping.shuffle(ShuffleMode.Tracks))
        assertEquals(FfiShuffleMode.ALBUM_RUNS, EnumMapping.shuffle(ShuffleMode.AlbumRuns))
        assertEquals(FfiRepeatMode.ONE, EnumMapping.repeat(RepeatMode.One))
    }

    @Test
    fun `the buffer-ahead setting round trips through the FFI names`() {
        BufferAhead.entries.forEach { ahead ->
            assertEquals(ahead, EnumMapping.bufferAhead(EnumMapping.bufferAhead(ahead)))
        }
        assertEquals(FfiBufferAhead.STANDARD, EnumMapping.bufferAhead(BufferAhead.Standard))
        assertEquals(FfiBufferAhead.LONG, EnumMapping.bufferAhead(BufferAhead.Long))
    }

    @Test
    fun `the audio-cache limit round trips through the FFI names`() {
        AudioCacheLimit.entries.forEach { limit ->
            assertEquals(limit, EnumMapping.audioCacheLimit(EnumMapping.audioCacheLimit(limit)))
        }
        assertEquals(FfiAudioCacheLimit.ONE_GB, EnumMapping.audioCacheLimit(AudioCacheLimit.OneGb))
        assertEquals(FfiAudioCacheLimit.TWENTY_GB, EnumMapping.audioCacheLimit(AudioCacheLimit.TwentyGb))
    }

    @Test
    fun `the sleep timer round trips, minutes and all`() {
        SleepTimer.options.forEach { timer ->
            assertEquals(timer, EnumMapping.sleepTimer(EnumMapping.sleepTimer(timer)))
        }
        assertEquals(FfiSleepTimer.After(30u), EnumMapping.sleepTimer(SleepTimer.After(30)))
        assertEquals(SleepTimer.After(45), EnumMapping.sleepTimer(FfiSleepTimer.After(45u)))
    }

    @Test
    fun `every playback status maps`() {
        assertEquals(PlaybackStatus.Idle, EnumMapping.status(uniffi.dunlin_ffi.PlaybackStatus.IDLE))
        assertEquals(PlaybackStatus.Playing, EnumMapping.status(uniffi.dunlin_ffi.PlaybackStatus.PLAYING))
        assertEquals(PlaybackStatus.Paused, EnumMapping.status(uniffi.dunlin_ffi.PlaybackStatus.PAUSED))
        assertEquals(
            PlaybackStatus.Buffering,
            EnumMapping.status(uniffi.dunlin_ffi.PlaybackStatus.BUFFERING),
        )
    }

    // ---- records ----

    @Test
    fun `a track keeps every field, with widths and ids converted`() {
        val track = CatalogMapping.track(FfiFixtures.track())
        assertEquals(TrackId("t1"), track.id)
        assertEquals("Shoreline Static", track.title)
        assertEquals(ArtistId("ar1"), track.artistId)
        assertEquals(AlbumId("al1"), track.albumId)
        assertEquals(201_000L, track.durationMs)
        assertEquals(Quality.HiRes, track.quality)
        assertEquals(3, track.trackNumber)
        assertEquals(2, track.discNumber)
        assertEquals(71, track.popularity)
        assertTrue(track.isExplicit)
        assertTrue(track.isAiGenerated)
        assertEquals(1_764_000_000L, track.addedAtEpochSecond)
        assertEquals(2019, track.releaseYear)
        assertEquals("https://resources/cover.jpg", track.coverUrl)
        // The core does not send it, so the mapping must not invent it.
        assertEquals(false, track.isFavorite)
    }

    @Test
    fun `a missing year and a missing added date stay null rather than becoming zero`() {
        val track = CatalogMapping.track(FfiFixtures.track(releaseYear = null, addedAtUnix = null))
        assertNull(track.releaseYear)
        assertNull(track.addedAtEpochSecond)
        assertNull(CatalogMapping.album(FfiFixtures.album(releaseYear = null)).year)
    }

    @Test
    fun `an album carries the AI label the D4 filter needs`() {
        assertTrue(CatalogMapping.album(FfiFixtures.album(ai = true)).isAiGenerated)
        assertEquals(false, CatalogMapping.album(FfiFixtures.album(ai = false)).isAiGenerated)
    }

    @Test
    fun `a playlist with no creator stays null, and the description comes across`() {
        val playlist = CatalogMapping.playlist(FfiFixtures.playlist(creatorName = null))
        assertNull(playlist.creatorName)
        assertEquals("Night drives", playlist.description)
        assertEquals(PlaylistId("pl1"), playlist.id)
        assertEquals(42, playlist.trackCount)
    }

    @Test
    fun `a shelf maps all three kinds of item, each with its own key`() {
        val shelf = CatalogMapping.shelf(FfiFixtures.mixedShelf())
        assertEquals(3, shelf.items.size)
        assertTrue(shelf.items[0] is HomeItem.AlbumItem)
        assertTrue(shelf.items[1] is HomeItem.PlaylistItem)
        assertTrue(shelf.items[2] is HomeItem.ArtistItem)
        assertEquals(listOf("al-al1", "pl-pl1", "ar-ar1"), shelf.items.map { it.key })
        assertTrue(shelf.isRecommendation)
    }

    @Test
    fun `LibraryPage becomes Library with the same four lists`() {
        val library = CatalogMapping.library(FfiFixtures.library())
        assertEquals(1, library.favoriteTracks.size)
        assertEquals(1, library.albums.size)
        assertEquals(1, library.artists.size)
        assertEquals(1, library.playlists.size)
    }

    @Test
    fun `search results tolerate the core having no playlists`() {
        val results = CatalogMapping.searchResults(FfiFixtures.searchResults())
        assertEquals("low water", results.query)
        assertEquals(1, results.tracks.size)
        assertEquals(emptyList<Nothing>(), results.playlists)
    }

    @Test
    fun `a history entry keeps the listened seconds and drops the row id`() {
        val entry = CatalogMapping.historyEntry(FfiFixtures.historyEntry())
        assertEquals(1_764_000_000L, entry.playedAtEpochSecond)
        assertEquals(180L, entry.listenedSecs)
    }

    @Test
    fun `lyrics keep the provider and the renamed synced flag`() {
        val lyrics = CatalogMapping.lyrics(FfiFixtures.lyrics())
        assertTrue(lyrics.isSynced)
        assertEquals("Fixture Lyrics", lyrics.provider)
        assertEquals(2, lyrics.lines.size)
        assertEquals(1_000L, lyrics.lines[0].atMs)
        assertNull(lyrics.lines[1].atMs)
    }

    // ---- the player ----

    @Test
    fun `the snapshot brings over the fields the UI gained`() {
        val state = PlayerMapping.snapshot(FfiFixtures.snapshot(), contextSource = null)
        assertEquals(PlaybackStatus.Playing, state.status)
        assertEquals(12_000L, state.positionMs)
        // The transport's duration, not the track's: they differ in this fixture on purpose.
        assertEquals(199_000L, state.durationMs)
        assertEquals(201_000L, state.current?.durationMs)
        assertEquals(90L, state.sleepRemainingSecs)
        assertEquals("the stream stalled", state.error)
        assertEquals("Low Water", state.contextLabel)
        assertEquals(1.25f, state.speed)
        assertEquals(listOf("u:0"), state.userQueue.map { it.entryId })
        assertEquals(listOf("c:3"), state.contextQueue.map { it.entryId })
        assertEquals(QueueOrigin.User, state.userQueue[0].origin)
        assertEquals(QueueOrigin.Autoplay, state.contextQueue[0].origin)
    }

    @Test
    fun `the context source is the one the adapter remembers, since the core never echoes it`() {
        val source = PlaySource.Album(AlbumId("al1"))
        val state = PlayerMapping.snapshot(FfiFixtures.snapshot(), contextSource = source)
        assertSame(source, state.contextSource)
    }

    @Test
    fun `every play source maps to the core's own variant`() {
        assertEquals(
            FfiPlaySource.SingleTrack("t1"),
            PlayerMapping.playSource(PlaySource.SingleTrack(TrackId("t1"))),
        )
        assertEquals(
            FfiPlaySource.Album("al1", "t2"),
            PlayerMapping.playSource(PlaySource.Album(AlbumId("al1"), TrackId("t2"))),
        )
        assertEquals(
            FfiPlaySource.Playlist("pl1", null),
            PlayerMapping.playSource(PlaySource.Playlist(PlaylistId("pl1"))),
        )
        assertEquals(
            FfiPlaySource.ArtistTopTracks("ar1", null),
            PlayerMapping.playSource(PlaySource.ArtistTopTracks(ArtistId("ar1"))),
        )
        assertEquals(
            FfiPlaySource.Tracks(listOf("t1", "t2"), "History", "t2"),
            PlayerMapping.playSource(
                PlaySource.Tracks(listOf(TrackId("t1"), TrackId("t2")), "History", TrackId("t2")),
            ),
        )
    }

    @Test
    fun `the idle snapshot is a stopped player, not a crash`() {
        val state = PlayerMapping.snapshot(PlayerMapping.idleSnapshot(), contextSource = null)
        assertEquals(PlaybackStatus.Idle, state.status)
        assertNull(state.current)
        assertEquals(0L, state.durationMs)
        assertNull(state.error)
    }

    // ---- the session ----

    @Test
    fun `every login state maps`() {
        assertEquals(
            com.vanwaaij.dunlin.domain.LoginStatus.LoggedOut,
            SessionMapping.loginStatus(FfiLoginStatus.LoggedOut),
        )
        assertEquals(
            com.vanwaaij.dunlin.domain.LoginStatus.AwaitingBrowser("https://login"),
            SessionMapping.loginStatus(FfiLoginStatus.AwaitingBrowser("https://login")),
        )
        assertEquals(
            com.vanwaaij.dunlin.domain.LoginStatus.AwaitingDeviceCode("https://link", "ABCD"),
            SessionMapping.loginStatus(FfiLoginStatus.AwaitingDeviceCode("https://link", "ABCD")),
        )
        assertEquals(
            com.vanwaaij.dunlin.domain.LoginStatus.LoggedIn("thijs"),
            SessionMapping.loginStatus(FfiLoginStatus.LoggedIn("thijs")),
        )
        assertEquals(
            com.vanwaaij.dunlin.domain.LoginStatus.Failed("expired"),
            SessionMapping.loginStatus(FfiLoginStatus.Failed("expired")),
        )
    }
}
