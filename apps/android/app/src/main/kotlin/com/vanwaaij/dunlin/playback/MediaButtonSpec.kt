package com.vanwaaij.dunlin.playback

/**
 * One button [MediaButtonPlan] wants published — shuffle, repeat or the heart — before it
 * becomes a Media3 `CommandButton`. Its own type, separate from the `CommandButton` it ends
 * up as (built by [MediaButtonPreferences]), so a JVM test can check icons, order and
 * commands without constructing a `CommandButton`, which allocates an `android.os.Bundle`
 * in its constructor and so cannot run off-device — the same split
 * [LivePlaylist.trackIds] makes from [LivePlaylist.of].
 */
sealed interface MediaButtonSpec {

    /** One of `CommandButton.ICON_*`; a plain `Int` constant, safe to compare in a test. */
    val icon: Int

    val displayName: String

    /** Drives a `Player` command directly — shuffle, repeat — so the notification and the
     * lock screen get it too, not just Android Auto. */
    data class PlayerAction(
        override val icon: Int,
        override val displayName: String,
        /** One of `Player.COMMAND_SET_*`. */
        val command: Int,
        /** The value the tap sets the command to — a `Boolean` for shuffle, an `Int`
         * repeat-mode constant for repeat. */
        val parameter: Any,
    ) : MediaButtonSpec

    /** A custom `SessionCommand` the `Backend` has no `Player` command for — the heart. */
    data class SessionAction(
        override val icon: Int,
        override val displayName: String,
        val action: String,
        val isEnabled: Boolean,
    ) : MediaButtonSpec
}
