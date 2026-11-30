package com.vanwaaij.dunlin.playback

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioManager
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import com.vanwaaij.dunlin.MainActivity
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.resume.ResumeLogEntry
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * The media session. It is a `MediaLibraryService` and not a plain `MediaSessionService`
 * because two of the things the owner wants need a browsable library: Android Auto's
 * browse tree, and the system's media-resumption notification (which Media3 only offers
 * for a `MediaLibraryService`).
 *
 * What happens when a drive starts, in order:
 *
 * 1. Android Auto asks the last-used media app to resume. If this process is gone, the
 *    request arrives as a media button through `androidx.media3.session.MediaButtonReceiver`
 *    (declared in the manifest) or as a controller connection, and the service is started.
 * 2. [onCreate] builds [DunlinPlayer] over the existing `Backend` and immediately restores
 *    the stored session **paused**, so the car shows the last track with a play button and
 *    never an empty session.
 * 3. Android Auto sends `play`. With nothing loaded in the backend, that is "resume the
 *    last content": [DunlinPlayer] routes it to the resume path, which asks
 *    `ResumePolicy` and then loads the stored queue at the stored position.
 * 4. Media3's resumption path (`onPlaybackResumption` in [DunlinSessionCallback]) covers
 *    the system UI and Bluetooth button variants of the same request.
 *
 * The app never starts playback on its own: there is no `CarConnection` watcher and no
 * connection broadcast receiver here, on purpose
 * (developer.android.com/training/cars/media/enable-playback).
 */
@UnstableApi
class PlaybackService : MediaLibraryService() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private var session: MediaLibrarySession? = null
    private var player: DunlinPlayer? = null
    private var environment: AndroidPlaybackEnvironment? = null
    private var androidAutoConnected = false
    private var volumeBeforeDuck: Float? = null
    private var idleStop: Job? = null
    private lateinit var log: CarLog

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action != AudioManager.ACTION_AUDIO_BECOMING_NOISY) return
            val pause = NoisyPolicy.shouldPause(
                androidAutoConnected = androidAutoConnected,
                outputIsAutomotiveBus = environment?.outputIsAutomotiveBus() == true,
            )
            log.log("becoming noisy: ${if (pause) "pausing" else "car output, keeping playing"}")
            if (pause) player?.pause()
        }
    }

    override fun onCreate() {
        super.onCreate()
        val container = AppContainer.from(application)
        val car = container.car
        log = car.log

        val dunlinPlayer = DunlinPlayer(
            backend = container.backend,
            scope = scope,
            onResumeRequest = {
                car.controller.resume(requestedBy = session?.controllerForCurrentRequest?.packageName ?: SELF)
            },
            onRelease = { car.recorder.flush("player released") },
            log = log,
        )
        player = dunlinPlayer
        dunlinPlayer.start()

        environment = AndroidPlaybackEnvironment(
            context = this,
            log = log,
            isPlaying = { dunlinPlayer.isPlaying },
            onPause = { dunlinPlayer.pause() },
            onResume = { dunlinPlayer.play() },
            onDuck = { ducking -> duck(dunlinPlayer, ducking) },
        ).also { car.environment.current = it }

        val callback = DunlinSessionCallback(
            browseTree = car.browseTree,
            resume = car.controller,
            scope = scope,
            onRestorePaused = { stored -> dunlinPlayer.restore(stored) },
            onNothingToResume = { reason -> ResumeNotification.showNothingToResume(this, reason, log) },
            onAndroidAutoConnected = { connected -> androidAutoConnected = connected },
            log = log,
        )

        session = MediaLibrarySession.Builder(this, dunlinPlayer, callback)
            .setSessionActivity(sessionActivity())
            .build()

        // The session starts out showing the stored queue, paused. Reading the store is a
        // file read on the IO dispatcher; the player shows IDLE for those few milliseconds.
        scope.launch {
            car.resumeLog.load()
            dunlinPlayer.restore(car.store.read())
        }

        registerReceiver(noisyReceiver, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))

        // Stop the service when it has nothing to do. The player's own state is the only
        // honest signal, so it is the one we watch.
        scope.launch {
            container.backend.playerState.collect { state -> watchForIdle(state) }
        }
    }

    /**
     * A foreground service that is paused with an empty queue is holding a notification,
     * a wake lock's worth of goodwill and a process the system would rather have back. So:
     * **[IDLE_STOP_MS] after playback stops with nothing queued, the service stops itself.**
     *
     * Ten minutes, and the number is a compromise between two real cases. Shorter would
     * kill the session during the kind of pause that is a conversation or a shop, and the
     * next play would be a cold start (the process, the core, the session, the first
     * stream). Much longer and a phone in a pocket keeps a media notification all evening
     * for a queue that has already ended. The resume store is written on every pause
     * anyway, so what is lost by stopping is start-up time and never a queue.
     *
     * Nothing stops the service while something is paused *mid-queue*: that is exactly the
     * state Android Auto resumes from, and it is the owner's complaint about his old player.
     */
    private fun watchForIdle(state: PlayerState) {
        val busy = state.status == PlaybackStatus.Playing ||
            state.current != null ||
            state.userQueue.isNotEmpty() ||
            state.contextQueue.isNotEmpty()
        if (busy) {
            idleStop?.cancel()
            idleStop = null
            return
        }
        if (idleStop != null) return
        idleStop = scope.launch {
            delay(IDLE_STOP_MS)
            log.log("service: idle for ${IDLE_STOP_MS / 60_000} minutes with nothing queued, stopping")
            stopSelf()
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? = session

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val result = super.onStartCommand(intent, flags, startId)
        if (intent?.action == ACTION_TEST_RESUME) {
            // Settings > Android Auto and car > "Test resume now": the same code path a
            // real resume request takes, minus Android Auto.
            val car = AppContainer.from(application).car
            scope.launch { car.controller.resume(requestedBy = ResumeLogEntry.SELF) }
        }
        return result
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        AppContainer.from(application).car.recorder.flush("app swiped away")
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        val car = AppContainer.from(application).car
        car.recorder.flush("service destroyed")
        car.environment.current = PlaybackEnvironment.Permissive
        unregisterReceiver(noisyReceiver)
        environment?.abandonAudioFocus()
        session?.release()
        session = null
        player?.release()
        player = null
        scope.cancel()
        super.onDestroy()
    }

    private fun duck(player: DunlinPlayer, ducking: Boolean) {
        if (ducking) {
            if (volumeBeforeDuck == null) volumeBeforeDuck = player.volume
            player.volume = (volumeBeforeDuck ?: player.volume) * FocusPolicy.DUCK_FACTOR
        } else {
            volumeBeforeDuck?.let { player.volume = it }
            volumeBeforeDuck = null
        }
    }

    private fun sessionActivity(): PendingIntent = PendingIntent.getActivity(
        this,
        0,
        Intent(this, MainActivity::class.java),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    companion object {
        private const val SELF = ResumeLogEntry.SELF
        private const val ACTION_TEST_RESUME = "com.vanwaaij.dunlin.action.TEST_RESUME"

        /** How long a paused, empty session keeps the service alive; see `watchForIdle`. */
        private const val IDLE_STOP_MS = 10 * 60 * 1000L

        /**
         * Runs the resume path from the app. It goes through the service on purpose: that
         * is what makes the button test the real thing — the service starting, the session
         * restoring, the notification appearing — and not just the policy.
         */
        fun testResume(context: Context) {
            context.startService(
                Intent(context, PlaybackService::class.java).setAction(ACTION_TEST_RESUME),
            )
        }
    }
}
