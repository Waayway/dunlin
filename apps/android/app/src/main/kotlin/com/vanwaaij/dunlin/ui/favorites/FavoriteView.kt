package com.vanwaaij.dunlin.ui.favorites

import androidx.compose.runtime.Immutable
import com.vanwaaij.dunlin.domain.Track

/**
 * Every heart in the app, in one immutable value. [FavoriteState] publishes it; the heart
 * in [com.vanwaaij.dunlin.ui.components.TrackRow] is the only thing that reads it.
 *
 * Three layers, newest first, which is the whole of the optimistic-with-rollback
 * behaviour:
 *
 * 1. [pending] — a tap whose write has not answered yet. Dropping the entry **is** the
 *    rollback (the same trick as the desktop's `favorite_pending.rs`), so there is no
 *    second copy of "what it was before" to get out of step.
 * 2. [written] — what a successful write said. Beats the loaded set, which may be a
 *    snapshot from before the tap.
 * 3. [loadedIds] — the favourite track ids the last successful library load returned.
 *
 * With none of the three holding an answer the track's own [Track.isFavorite] is the only
 * evidence there is: the backend fills it from the same library snapshot
 * (`backend/rust/FavoriteMarks.kt`), so a filled heart there is real, while a hollow one
 * only means "this snapshot did not say" — hence [HeartState.Unknown] rather than
 * [HeartState.NotLiked].
 */
@Immutable
data class FavoriteView(
    val loadedIds: Set<String> = emptySet(),
    val written: Map<String, Boolean> = emptyMap(),
    val pending: Map<String, Boolean> = emptyMap(),
    /** False until a library load has succeeded at least once. */
    val isLoaded: Boolean = false,
) {

    /** What to draw for [track]. */
    fun heart(track: Track): HeartState {
        val id = track.id.value
        pending[id]?.let { return it.heart }
        confirmed(id)?.let { return it.heart }
        return if (track.isFavorite) HeartState.Liked else HeartState.Unknown
    }

    /** What a tap on [track] is asking for: the opposite of what is drawn now. */
    fun nextFor(track: Track): Boolean = heart(track) != HeartState.Liked

    /** What the backend last said about [id], or null when nobody knows. */
    fun confirmed(id: String): Boolean? = written[id] ?: if (isLoaded) id in loadedIds else null

    /** A tap, applied before the call goes out. */
    internal fun intending(id: String, favorite: Boolean): FavoriteView =
        copy(pending = pending + (id to favorite))

    /**
     * A write came back ok: remember it, and drop the intent **only if it is still the one
     * that was written**. A second tap during the call has already replaced it, and that
     * newer intent is what the user is looking at.
     */
    internal fun confirming(id: String, favorite: Boolean): FavoriteView = copy(
        written = written + (id to favorite),
        pending = if (pending[id] == favorite) pending - id else pending,
    )

    /** A write failed, or had nothing to do: drop the intent and fall back a layer. */
    internal fun rollingBack(id: String, favorite: Boolean): FavoriteView =
        if (pending[id] == favorite) copy(pending = pending - id) else this

    /** A library load landed. [written] survives it; it is newer than any snapshot. */
    internal fun withLoaded(ids: Set<String>): FavoriteView =
        copy(loadedIds = ids, isLoaded = true)

    private val Boolean.heart: HeartState get() = if (this) HeartState.Liked else HeartState.NotLiked
}
