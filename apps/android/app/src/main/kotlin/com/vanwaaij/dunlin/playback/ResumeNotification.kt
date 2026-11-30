package com.vanwaaij.dunlin.playback

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import com.vanwaaij.dunlin.MainActivity
import com.vanwaaij.dunlin.R
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.resume.ResumePolicy

/**
 * The one notification this phase posts itself: "Nothing to resume yet". It exists because
 * silence is the worst possible answer in a car — if a resume request arrives and there is
 * genuinely nothing stored, the owner should be told, not left wondering whether the app is
 * broken.
 *
 * Media3 owns the playback notification; this is a separate, low-importance channel so it
 * can never be confused with it, and tapping it opens the app.
 */
object ResumeNotification {

    private const val CHANNEL_ID = "dunlin-resume"
    private const val NOTIFICATION_ID = 4201

    /**
     * [text] is the policy's own reason, so "nothing stored yet" and "sign in first" reach
     * the notification shade as different sentences rather than as one vague one.
     */
    fun showNothingToResume(
        context: Context,
        text: String = ResumePolicy.NOTHING_STORED,
        log: CarLog = CarLog.None,
    ) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, "Resume", NotificationManager.IMPORTANCE_LOW).apply {
                description = "Why Dunlin could not resume playback"
            },
        )
        val open = PendingIntent.getActivity(
            context,
            0,
            Intent(context, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notification = Notification.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_launcher_foreground)
            .setContentTitle("Dunlin")
            .setContentText(text)
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        manager.notify(NOTIFICATION_ID, notification)
        log.log("notification: $text")
    }
}
