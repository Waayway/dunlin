package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.ShuffleOrder
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.SleepTimerCountdown
import com.vanwaaij.dunlin.domain.Track
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * The simulated transport behind [FakeBackend]: it owns the [PlayerState] and the queue
 * mechanics, and advances on [tick] instead of on decoded audio. No sound is produced.
 *
 * It is not thread-safe on its own; [FakeBackend] holds a mutex around every call, which
 * is also why nothing here suspends.
 */
internal class FakePlayer(private val shuffleSeed: Long) {

    private val _state = MutableStateFlow(PlayerState(volumePosition = DEFAULT_VOLUME))
    val state: StateFlow<PlayerState> = _state.asStateFlow()

    val current: PlayerState get() = _state.value

    /**
     * Every write to the state goes through here, so `durationMs` can never drift from
     * `current`. The real core sends the transport's own duration as a field of the
     * snapshot; the fake has only the track's, so it mirrors that.
     */
    private var published: PlayerState
        get() = _state.value
        set(value) {
            _state.value = value.copy(durationMs = value.current?.durationMs ?: 0)
        }

    private val played = mutableListOf<Track>()
    private var entryCounter = 0
    private var elapsedMs = 0L
    private var sleepArmedAtMs = 0L

    /** Loads [tracks] (already AI-filtered), starting at [startAt] if it is in the list. */
    fun load(tracks: List<Track>, contextLabel: String, startAt: Track?, source: PlaySource?) {
        val ordered = ShuffleOrder.shuffleTracks(tracks, current.shuffle, shuffleSeed)
        val from = ordered.indexOfFirst { it.id == startAt?.id }.takeIf { it >= 0 } ?: 0
        val queue = ordered.drop(from) + ordered.take(from)
        elapsedMs = 0
        sleepArmedAtMs = 0
        played.clear()
        published = current.copy(
            status = PlaybackStatus.Playing,
            current = queue.first(),
            positionMs = 0,
            contextLabel = contextLabel,
            contextQueue = queue.drop(1).toQueueItems("ctx"),
            contextSource = source,
        )
    }

    fun resume(): Boolean {
        if (current.current == null) return false
        published = current.copy(status = PlaybackStatus.Playing)
        return true
    }

    fun pause() {
        published = current.copy(status = PlaybackStatus.Paused)
    }

    fun seek(ms: Long) {
        published = current.copy(positionMs = ms.coerceIn(0, current.durationMs))
    }

    fun next() = advance()

    /** Restarts the track unless playback is still near its start, like the desktop does. */
    fun previous() {
        if (current.positionMs > RESTART_WINDOW_MS) {
            published = current.copy(positionMs = 0)
            return
        }
        val earlier = played.removeLastOrNull()
        if (earlier == null) {
            published = current.copy(positionMs = 0)
            return
        }
        val leaving = current.current
        published = current.copy(
            current = earlier,
            positionMs = 0,
            contextQueue = listOfNotNull(leaving).toQueueItems("ctx") + current.contextQueue,
        )
    }

    fun enqueue(tracks: List<Track>) {
        published = current.copy(userQueue = current.userQueue + tracks.toQueueItems("user"))
    }

    /** "Play next": ahead of whatever [enqueue] already put in the user queue. */
    fun enqueueNext(tracks: List<Track>) {
        published = current.copy(userQueue = tracks.toQueueItems("user") + current.userQueue)
    }

    fun clearUserQueue() {
        published = current.copy(userQueue = emptyList())
    }

    fun removeEntry(entryId: String) {
        published = current.copy(
            userQueue = current.userQueue.filterNot { it.entryId == entryId },
            contextQueue = current.contextQueue.filterNot { it.entryId == entryId },
        )
    }

    /**
     * Starts playing the entry named `entryId`, in whichever queue it is in, skipping
     * (not removing) whatever came before it in that queue; the other queue is left
     * alone. A tap on a queue row is a jump, not a fresh one-track [load].
     */
    fun jumpToEntry(entryId: String) {
        val snapshot = current
        val userIndex = snapshot.userQueue.indexOfFirst { it.entryId == entryId }
        if (userIndex >= 0) {
            val target = snapshot.userQueue[userIndex]
            snapshot.current?.let { played += it }
            published = snapshot.copy(
                current = target.track,
                positionMs = 0,
                userQueue = snapshot.userQueue.drop(userIndex + 1),
            )
            return
        }
        val contextIndex = snapshot.contextQueue.indexOfFirst { it.entryId == entryId }
        if (contextIndex >= 0) {
            val target = snapshot.contextQueue[contextIndex]
            snapshot.current?.let { played += it }
            published = snapshot.copy(
                current = target.track,
                positionMs = 0,
                contextQueue = snapshot.contextQueue.drop(contextIndex + 1),
            )
        }
    }

    fun setShuffle(mode: ShuffleMode) {
        val reordered = if (mode == ShuffleMode.Off) {
            current.contextQueue
        } else {
            ShuffleOrder.shuffleTracks(current.contextQueue.map { it.track }, mode, shuffleSeed)
                .toQueueItems("ctx")
        }
        published = current.copy(shuffle = mode, contextQueue = reordered)
    }

    fun setRepeat(mode: RepeatMode) {
        published = current.copy(repeat = mode)
    }

    fun setVolumePosition(position: Float) {
        published = current.copy(volumePosition = position.coerceIn(0f, 1f))
    }

    /** F-24: live state, not persisted — same as the real player's. */
    fun setSpeed(speed: Float) {
        published = current.copy(speed = speed.coerceIn(0.5f, 2f))
    }

    fun setSleepTimer(timer: SleepTimer) {
        sleepArmedAtMs = elapsedMs
        published = current.copy(sleepTimer = timer)
    }

    /** Drops whatever the AI filter now rejects out of both queues. */
    fun dropTracks(predicate: (Track) -> Boolean) {
        published = current.copy(
            userQueue = current.userQueue.filterNot { predicate(it.track) },
            contextQueue = current.contextQueue.filterNot { predicate(it.track) },
        )
    }

    /** Replaces the current track in place, for a favourite toggle. */
    fun updateCurrent(transform: (Track) -> Track) {
        val track = current.current ?: return
        published = current.copy(current = transform(track))
    }

    /** Advances the simulated playback by [deltaMs]: position, track change, sleep timer. */
    fun tick(deltaMs: Long) {
        val snapshot = current
        if (snapshot.status != PlaybackStatus.Playing || snapshot.current == null) return
        elapsedMs += deltaMs
        val position = snapshot.positionMs + deltaMs
        val ended = position >= snapshot.durationMs
        if (SleepTimerCountdown.shouldStop(snapshot.sleepTimer, elapsedMs - sleepArmedAtMs, ended)) {
            published = snapshot.copy(
                status = PlaybackStatus.Paused,
                positionMs = if (ended) snapshot.durationMs else position,
                sleepTimer = SleepTimer.Off,
            )
            return
        }
        if (!ended) {
            published = snapshot.copy(positionMs = position)
            return
        }
        advance()
    }

    /** What the sleep-timer countdown shows; null when nothing is armed. */
    fun sleepTimerDisplay(): String? =
        SleepTimerCountdown.display(current.sleepTimer, elapsedMs - sleepArmedAtMs)

    /**
     * Clears everything about what is loaded — what signing out needs (D26): nothing
     * should keep playing, or keep showing as playing, for an account that just left.
     * `volumePosition`/`shuffle`/`repeat` survive, the same as starting a fresh queue
     * keeps them in [load].
     */
    fun stop() {
        played.clear()
        elapsedMs = 0
        sleepArmedAtMs = 0
        published = current.copy(
            status = PlaybackStatus.Idle,
            current = null,
            positionMs = 0,
            userQueue = emptyList(),
            contextQueue = emptyList(),
            contextLabel = "",
            contextSource = null,
            sleepTimer = SleepTimer.Off,
            error = null,
        )
    }

    private fun advance() {
        val snapshot = current
        if (snapshot.repeat == RepeatMode.One && snapshot.current != null) {
            published = snapshot.copy(positionMs = 0, status = PlaybackStatus.Playing)
            return
        }
        snapshot.current?.let { played += it }
        val fromUser = snapshot.userQueue.firstOrNull()
        val upcoming = fromUser ?: snapshot.contextQueue.firstOrNull()
        if (upcoming == null) {
            restartOrStop(snapshot)
            return
        }
        published = snapshot.copy(
            status = PlaybackStatus.Playing,
            current = upcoming.track,
            positionMs = 0,
            userQueue = if (fromUser != null) snapshot.userQueue.drop(1) else snapshot.userQueue,
            contextQueue = if (fromUser != null) snapshot.contextQueue else snapshot.contextQueue.drop(1),
        )
    }

    private fun restartOrStop(snapshot: PlayerState) {
        if (snapshot.repeat == RepeatMode.All && played.isNotEmpty()) {
            val again = played.toList()
            played.clear()
            published = snapshot.copy(
                status = PlaybackStatus.Playing,
                current = again.first(),
                positionMs = 0,
                contextQueue = again.drop(1).toQueueItems("ctx"),
            )
            return
        }
        stop()
    }

    private fun List<Track>.toQueueItems(prefix: String): List<QueueItem> = map { track ->
        entryCounter += 1
        QueueItem(entryId = "$prefix-$entryCounter", track = track)
    }

    private companion object {
        const val DEFAULT_VOLUME = 0.7f
        const val RESTART_WINDOW_MS = 3_000L
    }
}
