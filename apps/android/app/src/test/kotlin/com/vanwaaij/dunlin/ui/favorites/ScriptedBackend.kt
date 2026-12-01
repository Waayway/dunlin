package com.vanwaaij.dunlin.ui.favorites

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.CompletableDeferred

/**
 * A [Backend] whose two favourite calls are scripted, delegating everything else to
 * [FakeBackend] so the interface stays satisfied without a second hand-written stub.
 *
 * [libraryGate] is what makes "a heart tapped while the load is still running" a test and
 * not a race: the load suspends on it until the test completes it.
 */
class ScriptedBackend(
    /** The favourite track ids a successful `library()` returns. */
    private val favoriteIds: List<String> = emptyList(),
    /** How many `library()` calls fail before one succeeds. */
    private var libraryFailures: Int = 0,
    /** The answer to every `setFavorite`; replaceable mid-test. */
    var favoriteAnswer: BackendResult<Unit> = BackendResult.Ok(Unit),
    private val inner: Backend = FakeBackend(),
) : Backend by inner {

    /** Every call, in order: `setFavorite(1,true)`, `library`. */
    val calls = mutableListOf<String>()

    var libraryGate: CompletableDeferred<Unit>? = null

    override suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit> {
        calls += "setFavorite(${trackId.value},$favorite)"
        return favoriteAnswer
    }

    override suspend fun library(): BackendResult<Library> {
        calls += "library"
        libraryGate?.await()
        if (libraryFailures > 0) {
            libraryFailures--
            return BackendResult.Failed("HTTP 503 Service Unavailable: busy")
        }
        return BackendResult.Ok(
            Library(
                favoriteTracks = favoriteIds.map { track(it, isFavorite = true) },
                albums = emptyList(),
                artists = emptyList(),
                playlists = emptyList(),
            ),
        )
    }

    fun setFavoriteCalls(): List<String> = calls.filter { it.startsWith("setFavorite") }

    companion object {
        /** A track with just enough on it to be a row. */
        fun track(id: String, title: String = "Track $id", isFavorite: Boolean = false) = Track(
            id = TrackId(id),
            title = title,
            artistName = "Nocturne Engines",
            artistId = ArtistId("a1"),
            albumTitle = "Amber Static",
            albumId = AlbumId("al1"),
            durationMs = 200_000,
            quality = Quality.Lossless,
            isFavorite = isFavorite,
        )
    }
}
