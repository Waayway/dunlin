package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch

/**
 * Keeps the [ResumeStore] in step with the player, for the whole life of the process.
 *
 * It subscribes to [Backend.playerState] once (the backend's flow is the single source of
 * truth; this adds no second clock and no polling) and asks [ResumeWriteDecider] what each
 * observation deserves. Writes go to the store's own IO dispatcher, so nothing here
 * touches the main thread beyond the flow collection itself.
 *
 * [flush] is the "write it now" entry point for activity `onStop`, service `onDestroy`,
 * `onTaskRemoved` and `Player.release`.
 */
class ResumeRecorder(
    private val backend: Backend,
    private val store: ResumeStore,
    private val scope: CoroutineScope,
    private val clock: () -> Long,
    private val log: CarLog = CarLog.None,
    private val decider: ResumeWriteDecider = ResumeWriteDecider(),
) {

    private var job: Job? = null
    private var lastWritten: ResumeSession? = null
    private var lastPositionWriteAt = 0L

    /** The snapshot last seen, so [flush] can write without waiting for an emission. */
    private var latest: PlayerState? = null

    fun start() {
        if (job != null) return
        job = scope.launch {
            backend.playerState.collect { state -> observe(state) }
        }
    }

    fun stop() {
        job?.cancel()
        job = null
    }

    /** Writes the current snapshot whatever the decider would have said, unless it is empty. */
    fun flush(reason: String) {
        val state = latest ?: return
        val session = ResumeSnapshot.of(state, clock()) ?: return
        if (session.isEmpty) return
        lastWritten = session
        lastPositionWriteAt = clock()
        scope.launch {
            store.write(session)
            log.log("resume store: wrote ${session.queue.size} tracks ($reason)")
        }
    }

    /** Visible for tests: one observation, synchronously decided. */
    internal suspend fun observe(state: PlayerState) {
        latest = state
        val now = clock()
        val next = ResumeSnapshot.of(state, now)
        when (
            val write = decider.decide(
                previous = lastWritten,
                next = next,
                isPlaying = state.status == PlaybackStatus.Playing,
                lastPositionWriteAtMs = lastPositionWriteAt,
                nowMs = now,
            )
        ) {
            is ResumeWrite.Session -> {
                lastWritten = write.session
                lastPositionWriteAt = now
                store.write(write.session)
                log.log("resume store: wrote ${write.session.queue.size} tracks (${write.reason})")
            }

            is ResumeWrite.Position -> {
                lastPositionWriteAt = now
                store.writePosition(write.positionMs, write.atEpochMs)
            }

            ResumeWrite.Nothing -> Unit
        }
    }
}
