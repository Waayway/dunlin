package com.vanwaaij.dunlin.backend.rust

import uniffi.dunlin_ffi.Album
import uniffi.dunlin_ffi.Artist
import uniffi.dunlin_ffi.BandKind
import uniffi.dunlin_ffi.EqPoint
import uniffi.dunlin_ffi.EqPreset
import uniffi.dunlin_ffi.EqualizerSettings
import uniffi.dunlin_ffi.HistoryEntry
import uniffi.dunlin_ffi.HomeItem
import uniffi.dunlin_ffi.LibraryPage
import uniffi.dunlin_ffi.Lyrics
import uniffi.dunlin_ffi.LyricsLine
import uniffi.dunlin_ffi.OutputInfo
import uniffi.dunlin_ffi.OutputKind
import uniffi.dunlin_ffi.OutputProfile
import uniffi.dunlin_ffi.PlaybackStatus
import uniffi.dunlin_ffi.PlayerSnapshot
import uniffi.dunlin_ffi.Playlist
import uniffi.dunlin_ffi.Quality
import uniffi.dunlin_ffi.QueueItem
import uniffi.dunlin_ffi.QueueOrigin
import uniffi.dunlin_ffi.RepeatMode
import uniffi.dunlin_ffi.SearchResults
import uniffi.dunlin_ffi.Shelf
import uniffi.dunlin_ffi.ShuffleMode
import uniffi.dunlin_ffi.SleepTimer
import uniffi.dunlin_ffi.Track

/**
 * Records shaped exactly as the Rust core sends them, built by hand.
 *
 * Every field is a different value from every other field of the same type, and no field
 * is left at a default: that is what makes a mapping test able to catch two fields swapped,
 * which is the mistake a mapping layer actually makes.
 */
internal object FfiFixtures {

    fun track(
        id: String = "t1",
        releaseYear: UInt? = 2019u,
        addedAtUnix: ULong? = 1_764_000_000uL,
        ai: Boolean = true,
    ) = Track(
        id = id,
        title = "Shoreline Static",
        artistId = "ar1",
        artistName = "Harbour Lanterns",
        albumId = "al1",
        albumTitle = "Low Water",
        durationMs = 201_000uL,
        quality = Quality.HI_RES,
        trackNumber = 3u,
        discNumber = 2u,
        popularity = 71u,
        explicit = true,
        ai = ai,
        addedAtUnix = addedAtUnix,
        releaseYear = releaseYear,
        coverUrl = "https://resources/cover.jpg",
    )

    fun album(releaseYear: UInt? = 2019u, ai: Boolean = false) = Album(
        id = "al1",
        title = "Low Water",
        artistId = "ar1",
        artistName = "Harbour Lanterns",
        releaseYear = releaseYear,
        trackCount = 9u,
        quality = Quality.LOSSLESS,
        explicit = false,
        ai = ai,
        coverUrl = "https://resources/album.jpg",
    )

    fun artist() = Artist(id = "ar1", name = "Harbour Lanterns", pictureUrl = null)

    fun playlist(creatorName: String? = "You") = Playlist(
        id = "pl1",
        title = "Late Shift",
        creatorName = creatorName,
        trackCount = 42u,
        description = "Night drives",
        coverUrl = null,
    )

    fun mixedShelf() = Shelf(
        id = "radio",
        title = "Dunlin radio",
        items = listOf(
            HomeItem.Album(album()),
            HomeItem.Playlist(playlist()),
            HomeItem.Artist(artist()),
        ),
        isRecommendation = true,
    )

    fun library() = LibraryPage(
        favoriteTracks = listOf(track()),
        albums = listOf(album()),
        artists = listOf(artist()),
        playlists = listOf(playlist()),
    )

    fun searchResults() = SearchResults(
        query = "low water",
        tracks = listOf(track()),
        albums = listOf(album()),
        artists = listOf(artist()),
    )

    fun historyEntry() = HistoryEntry(
        id = 7L,
        track = track(),
        playedAtUnix = 1_764_000_000uL,
        listenedSecs = 180uL,
    )

    fun lyrics() = Lyrics(
        trackId = "t1",
        lines = listOf(LyricsLine(atMs = 1_000uL, text = "The tide goes out"), LyricsLine(atMs = null, text = "")),
        synced = true,
        provider = "Fixture Lyrics",
    )

    /**
     * `durationMs` is deliberately *not* the track's: the core sends the transport's
     * duration, and a mapping that reads it off the track would pass with equal values.
     */
    fun snapshot(error: String? = "the stream stalled") = PlayerSnapshot(
        status = PlaybackStatus.PLAYING,
        current = track(),
        positionMs = 12_000uL,
        durationMs = 199_000uL,
        shuffle = ShuffleMode.ALBUM_RUNS,
        repeat = RepeatMode.ALL,
        speed = 1.25f,
        volumePosition = 0.4f,
        sleepTimer = SleepTimer.After(30u),
        sleepRemainingSecs = 90uL,
        userQueue = listOf(
            QueueItem(entryId = "u:0", track = track(id = "t2"), origin = QueueOrigin.USER),
        ),
        contextQueue = listOf(
            QueueItem(entryId = "c:3", track = track(id = "t3"), origin = QueueOrigin.AUTOPLAY),
        ),
        contextLabel = "Low Water",
        error = error,
    )

    /** One peak point at 1 kHz and 0 dB — `app_core::EqPoint::default`'s own values. */
    fun flatPoint() = EqPoint(
        kind = BandKind.PEAK,
        frequencyHz = 1_000f,
        gainDb = 0f,
        q = 1.41f,
        enabled = true,
    )

    /** The equalizer an install starts with: Flat, no drawn curve, no pre-amp. */
    fun flatEqualizer() = EqualizerSettings(
        preset = EqPreset.FLAT,
        customPoints = emptyList(),
        preampDb = 0f,
        autoHeadroom = false,
    )

    /** A profile for `output`, so a test can set one up without calling the fake's writer. */
    fun outputProfile(
        key: String = "bluetooth:Car",
        label: String = "Car (Bluetooth)",
        kind: OutputKind = OutputKind.BLUETOOTH,
        settings: EqualizerSettings = flatEqualizer(),
    ) = OutputProfile(key = key, label = label, kind = kind, settings = settings)

    fun outputInfo(
        key: String = "bluetooth:Car",
        label: String = "Car (Bluetooth)",
        kind: OutputKind = OutputKind.BLUETOOTH,
    ) = OutputInfo(key = key, label = label, kind = kind)
}
