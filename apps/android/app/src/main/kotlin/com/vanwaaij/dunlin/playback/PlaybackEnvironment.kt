package com.vanwaaij.dunlin.playback

/**
 * The two things about the phone that a resume decision depends on and that cannot be
 * answered from stored state: can we have audio focus, and is the owner on a call.
 *
 * An interface so [com.vanwaaij.dunlin.resume.ResumeController] is a JVM test away from a
 * device; the real one is [AndroidPlaybackEnvironment].
 */
interface PlaybackEnvironment {

    /** Requests `AUDIOFOCUS_GAIN`; false when another app will not give focus up. */
    fun requestAudioFocus(): Boolean

    fun abandonAudioFocus()

    /** True during a phone or VoIP call, read from the audio mode (needs no permission). */
    fun isInCall(): Boolean

    companion object {
        /** For tests and previews: focus is always granted, never in a call. */
        val Permissive: PlaybackEnvironment = object : PlaybackEnvironment {
            override fun requestAudioFocus() = true
            override fun abandonAudioFocus() = Unit
            override fun isInCall() = false
        }
    }
}
