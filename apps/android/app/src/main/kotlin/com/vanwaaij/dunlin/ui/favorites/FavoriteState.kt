package com.vanwaaij.dunlin.ui.favorites

import androidx.compose.runtime.Stable
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.feedback.UserAction
import com.vanwaaij.dunlin.ui.feedback.reportFailure
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * The one place that knows whether a track is a favourite, and the one place that changes
 * it. App-scoped, so the same heart in Collection, in a search result and in the queue is
 * the same heart.
 *
 * What it fixes, and why each part is there:
 *
 * - **a tap is visible at once** ([toggle] writes the intent on the caller's thread before
 *   any coroutine runs), so a tap during the favourites load is never a silent no-op;
 * - **a refused write rolls back and says so** — the heart returns to what the backend
 *   last confirmed and [ActionFeedback] shows `Couldn't like "…": <reason>` with a Retry;
 * - **a successful write reconciles that one id**, not the page: the five ViewModels used
 *   to re-request the whole album/artist/playlist/library after every tap, which is a
 *   round trip and a flicker for a change the app already knows the answer to;
 * - **two taps in a row end up truthful**: writes for one id are serialised ([writers])
 *   and each one re-reads the latest intent inside the lock, so the last tap wins and a
 *   pair of taps that cancel out makes no call at all;
 * - **a failed id load is not silence**: three tries, [RETRY_DELAYS] apart, one message
 *   with a Retry, and every heart stays [HeartState.Unknown] until a load succeeds.
 *
 * `Backend` has no "is this one track a favourite" call — favourites are a list and
 * `setFavorite` is a command (see [com.vanwaaij.dunlin.backend.rust.FavoriteMarks]) — so
 * the one-item reconciliation is the confirmed write itself, which is the same fact a
 * re-read would return, for no second request.
 */
@Stable
class FavoriteState(
    private val backend: Backend,
    private val feedback: ActionFeedback,
    private val scope: CoroutineScope,
    /** The waits between the id-set load's tries; the desktop's `favorites.rs` numbers. */
    private val retryDelaysMs: List<Long> = RETRY_DELAYS,
) : FavoriteHearts {

    private val _view = MutableStateFlow(FavoriteView())
    override val view: StateFlow<FavoriteView> = _view.asStateFlow()

    /** One mutex per track id: two taps on one heart queue, taps on two hearts do not. */
    private val writers = ConcurrentHashMap<String, Mutex>()

    private val loadLock = Mutex()
    private var loading: Deferred<BackendResult<Library>>? = null

    /**
     * Flip the heart for [track]. Returns immediately; the write happens in the app scope,
     * so navigating away mid-call does not cancel it.
     */
    override fun toggle(track: Track) {
        val id = track.id.value
        val wanted = _view.value.nextFor(track)
        // Before anything suspends: the heart moves under the finger, in every load state.
        _view.update { it.intending(id, wanted) }
        scope.launch { write(track) }
    }

    /**
     * Asks for the favourite ids once. Idempotent and shared: concurrent callers (the
     * shell on its first frame, the container's library probe) await one request.
     */
    suspend fun ensureLoaded() {
        if (!_view.value.isLoaded) load()
    }

    /**
     * The id-set load, with its retries, as a [Library] — the container's diagnostics line
     * is built from the same answer, so the app asks TIDAL for the library once at start.
     */
    suspend fun load(): BackendResult<Library> {
        val attempt = loadLock.withLock {
            loading ?: scope.async { attemptLoad() }.also { loading = it }
        }
        val result = attempt.await()
        loadLock.withLock { if (loading === attempt) loading = null }
        return result
    }

    /** The Retry button on a failed load, and Collection's pull-to-retry. */
    fun retryLoad() {
        scope.launch { load() }
    }

    private suspend fun write(track: Track) {
        val id = track.id.value
        writerFor(id).withLock {
            val before = _view.value
            // The newest intent, not the one this call was launched for: a second tap
            // during the first write has already replaced it.
            val wanted = before.pending[id] ?: return@withLock
            if (wanted == before.confirmed(id)) {
                // Two taps that cancelled out, or a load that agrees: nothing to write.
                _view.update { it.rollingBack(id, wanted) }
                return@withLock
            }
            val action = UserAction.favorite(adding = wanted)
            val result = backend.setFavorite(track.id, wanted)
            val ok = result.reportFailure(
                feedback = feedback,
                action = action,
                subject = track.title,
                subjectId = id,
                retry = { toggle(track) },
            )
            _view.update {
                if (ok) it.confirming(id, wanted) else it.rollingBack(id, wanted)
            }
        }
    }

    private suspend fun attemptLoad(): BackendResult<Library> {
        var last: BackendResult<Library> = BackendResult.Loading
        for (attempt in 0..retryDelaysMs.size) {
            if (attempt > 0) delay(retryDelaysMs[attempt - 1])
            last = backend.library()
            if (last is BackendResult.Ok) {
                val ids = last.value.favoriteTracks.mapTo(HashSet()) { it.id.value }
                _view.update { it.withLoaded(ids) }
                return last
            }
        }
        // Only after the last try, and only once: a message per try would be three cards
        // for one failure.
        last.reportFailure(feedback, UserAction.LoadFavorites, retry = ::retryLoad)
        return last
    }

    private fun writerFor(id: String): Mutex = writers.getOrPut(id) { Mutex() }

    companion object {
        /** Two retries after the first try, as `crates/app-ui/src/favorite_action.rs`. */
        val RETRY_DELAYS: List<Long> = listOf(400L, 1_200L)
    }
}
