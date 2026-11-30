package com.vanwaaij.dunlin.playback

/**
 * Lets the long-lived [com.vanwaaij.dunlin.resume.ResumeController] (built once in the DI
 * container) use the audio focus and call state of the *service*, which only exists while
 * there is something to play.
 *
 * Without this the dependency would be circular: the controller needs the environment, the
 * environment's callbacks need the player, and the player needs the controller. The
 * service sets [current] in `onCreate` and clears it in `onDestroy`; until then the
 * permissive default applies, which only ever happens when no player exists.
 */
class PlaybackEnvironmentHolder : PlaybackEnvironment {

    var current: PlaybackEnvironment = PlaybackEnvironment.Permissive

    override fun requestAudioFocus(): Boolean = current.requestAudioFocus()

    override fun abandonAudioFocus() = current.abandonAudioFocus()

    override fun isInCall(): Boolean = current.isInCall()
}
