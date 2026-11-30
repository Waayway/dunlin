package com.vanwaaij.dunlin.notify

/** What the app knows about its permission to post a notification. */
enum class NotificationAccess {
    /** Below API 33: there is no runtime permission and notifications are on. */
    NotNeeded,

    /** Granted — the media notification and the lock-screen controls will appear. */
    Granted,

    /** Never asked. The app asks at the first play, not at launch. */
    NotAsked,

    /** Asked and refused. Never asked again; playback is unaffected. */
    Denied,
}

/**
 * When to ask for `POST_NOTIFICATIONS`, and what to say about it afterwards.
 *
 * **At the first play, not at launch.** A permission dialog on the first frame of an app
 * asks the user to agree to something they have no reason for yet, and Android's own
 * guidance is to ask in context. The context here is "you just pressed play": the sentence
 * is [RATIONALE], and it is the truth — the permission buys lock-screen and notification
 * controls and nothing else.
 *
 * **A denial is remembered and never re-asked.** Android itself stops showing the dialog
 * after two refusals, so a third request is a silent no-op that looks like a bug; and this
 * app has no business nagging about a notification.
 *
 * **Playback is unaffected either way.** A `mediaPlayback` foreground service is allowed to
 * run with its notification hidden: the service keeps running, the music keeps playing, and
 * what the user sees instead is the app under Settings → Apps → Dunlin → "Running", plus
 * the foreground-service entry in the task manager / "Active apps" shade on phones that
 * have one. What they lose is the lock-screen transport, the cover on the lock screen, and
 * the notification's play/pause/next buttons.
 *
 * Pure; `NotificationPermissionTest` covers every row.
 */
object NotificationPermission {

    /** The one sentence shown before the system dialog. */
    const val RATIONALE: String =
        "So you can control playback from the lock screen."

    /** What Diagnostics shows for each state. */
    fun describe(access: NotificationAccess): String = when (access) {
        NotificationAccess.NotNeeded -> "not needed on this Android version"
        NotificationAccess.Granted -> "granted"
        NotificationAccess.NotAsked -> "not asked yet (asked at the first play)"
        NotificationAccess.Denied -> "denied — playback still works, no lock-screen controls"
    }

    /**
     * Whether to show the system dialog now.
     *
     * Only on a first play, only when the state is [NotificationAccess.NotAsked]: granted
     * needs nothing, denied was a decision, and `NotNeeded` has no dialog to show.
     */
    fun shouldRequest(access: NotificationAccess, startedPlaying: Boolean): Boolean =
        startedPlaying && access == NotificationAccess.NotAsked

    /**
     * The state after the system answers. A grant is a grant; anything else is a denial
     * that is written down.
     */
    fun afterAnswer(granted: Boolean): NotificationAccess =
        if (granted) NotificationAccess.Granted else NotificationAccess.Denied

    /**
     * The state for a running app, from the three things that can be known: the API level,
     * whether the permission is held, and whether a denial was remembered.
     */
    fun stateOf(needsPermission: Boolean, granted: Boolean, wasDenied: Boolean): NotificationAccess =
        when {
            !needsPermission -> NotificationAccess.NotNeeded
            granted -> NotificationAccess.Granted
            wasDenied -> NotificationAccess.Denied
            else -> NotificationAccess.NotAsked
        }
}
