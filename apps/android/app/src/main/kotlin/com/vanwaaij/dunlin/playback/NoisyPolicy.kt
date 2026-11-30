package com.vanwaaij.dunlin.playback

/**
 * `ACTION_AUDIO_BECOMING_NOISY` means the audio route is about to change in a way that
 * would blast music out of the phone's own speaker — headphones unplugged, a Bluetooth
 * device gone. The normal answer is "pause", and that is the default here.
 *
 * The brief's exception is the car: while Android Auto is driving the session, a route
 * change is part of how the car works (the stereo switching source, a call ending), and
 * pausing would leave the owner with silence he has to fix while driving. The signal used
 * is the honest one the session actually has: an Android Auto controller is connected
 * (`MediaSession.isAutoCompanionController`), or the active output is the car's own
 * automotive bus.
 *
 * Note what is *not* used: a Bluetooth device address or name. That would need the
 * Bluetooth permission, which this phase deliberately does not ask for.
 */
object NoisyPolicy {

    fun shouldPause(androidAutoConnected: Boolean, outputIsAutomotiveBus: Boolean): Boolean =
        !androidAutoConnected && !outputIsAutomotiveBus
}
