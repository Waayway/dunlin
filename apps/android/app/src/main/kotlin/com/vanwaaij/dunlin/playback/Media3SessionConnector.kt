package com.vanwaaij.dunlin.playback

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine

/**
 * The real [SessionConnector]: starts `PlaybackService` in the foreground and connects a
 * `MediaController` to its session.
 *
 * **`ContextCompat.startForegroundService` and not `startService`**, as a belt to Media3's
 * braces. Media3 starts the service itself the moment it decides to go foreground
 * (`MediaNotificationManager.startForeground` → `ContextCompat.startForegroundService` →
 * `Service.startForeground`), but it only decides that *after* a controller has connected
 * and reported a playing player — and nothing may touch the foreground-service machinery
 * while the app is in the background. Starting it here, at the moment the user presses
 * play with the app on screen, is a start from the foreground, which is always allowed.
 *
 * The 5-second contract that comes with `startForegroundService` is Media3's to satisfy and
 * it does, in one method, with no suspension between the two calls. What shortens the
 * window as far as it can be shortened is `PlaybackService.onCreate` calling `addSession`
 * itself: the notification manager's own controller then starts connecting when the service
 * is created rather than when ours finishes connecting.
 */
@UnstableApi
class Media3SessionConnector(private val context: Context) : SessionConnector {

    private var controller: MediaController? = null

    override fun startService() {
        ContextCompat.startForegroundService(
            context,
            Intent(context, PlaybackService::class.java).setAction(ACTION_PLAYBACK_STARTED),
        )
    }

    override suspend fun connect(): Boolean {
        if (controller != null) return true
        val token = SessionToken(context, ComponentName(context, PlaybackService::class.java))
        val future = MediaController.Builder(context, token).buildAsync()
        val connected = suspendCancellableCoroutine { continuation ->
            future.addListener(
                {
                    continuation.resume(
                        runCatching { future.get() }
                            .onFailure { Log.w(ServiceLog.TAG, "controller: ${it.message}", it) }
                            .getOrNull(),
                    )
                },
                // The controller must be built on the thread that will drive it, and
                // MediaController.Builder already defaults to the caller's looper — which
                // is the main one, because the link is collected on Dispatchers.Main.
                Runnable::run,
            )
            continuation.invokeOnCancellation { MediaController.releaseFuture(future) }
        }
        controller = connected
        return connected != null
    }

    override fun release() {
        controller?.release()
        controller = null
    }

    companion object {
        /**
         * The action the service sees when playback started it. It carries no payload: the
         * player's own state is the only honest description of what to do, and
         * `onStartCommand` must not disagree with it.
         */
        const val ACTION_PLAYBACK_STARTED: String = "com.vanwaaij.dunlin.action.PLAYBACK_STARTED"
    }
}
