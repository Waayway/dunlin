package com.vanwaaij.dunlin.playback

import android.app.Service
import android.content.Intent
import android.os.IBinder

/**
 * Placeholder media service. It exists so the manifest entry, the foreground service type
 * `mediaPlayback` and the lock-screen/Bluetooth hooks are already in place; it plays NO
 * audio in phase 9a.
 *
 * Phase 8/9b replaces this with a real `androidx.media3.session.MediaSessionService`:
 * `onCreate` builds a `MediaSession` over a `Player` implementation that forwards to the
 * shared Rust engine (`dunlin-ffi`), so the notification, Bluetooth transport and Android
 * Auto metadata come from the same player state the Compose UI shows. It is written as a
 * plain [Service] here on purpose: subclassing `MediaSessionService` without a player
 * crashes on first bind, and a crashing service is worse than an empty one.
 */
class PlaybackService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Nothing to do until there is a player. Do not promote to foreground: Android
        // kills a foreground service that posts no media notification.
        return START_NOT_STICKY
    }
}
