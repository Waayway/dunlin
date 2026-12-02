package com.vanwaaij.dunlin.audio

/**
 * Where the samples of the track that is playing right now are actually going, as
 * [AndroidPcmOutput] learns it from its own `AudioTrack`.
 *
 * One `@Volatile` field for the process, and deliberately so small: the `AudioTrack` is
 * owned by the audio engine (a Rust thread calling in through UniFFI) while the thing that
 * needs the answer is `PlaybackService`'s route watcher. Threading a handle between those
 * two would mean giving the sink a dependency on the service; a published fact has no
 * direction and no lifecycle to get wrong. Null means "no track open" — never "the
 * speaker" — and then [OutputRoutes.choose] falls back to the connected-device list.
 */
object RoutedOutput {

    @Volatile
    var current: RouteDevice? = null

    /** Called by the sink on open, on a routing change, and with null on release. */
    fun publish(device: RouteDevice?) {
        current = device
    }

    /** What a route change should do next; set by `ActiveOutputs` while it is watching. */
    @Volatile
    var onChange: (() -> Unit)? = null

    fun changed(device: RouteDevice?) {
        publish(device)
        onChange?.invoke()
    }
}
