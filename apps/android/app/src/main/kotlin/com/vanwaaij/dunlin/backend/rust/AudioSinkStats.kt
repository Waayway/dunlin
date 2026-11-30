package com.vanwaaij.dunlin.backend.rust

/**
 * What the audio sink has been asked to do, for Diagnostics.
 *
 * It lives here, next to the FFI, rather than inside the sink itself, because the sink is
 * created and destroyed by the Rust playback thread and the Settings screen has no handle
 * on it. Counters only — no PCM, no track id, nothing that could identify what is playing.
 *
 * Phase 9e step 7 (the Kotlin `AudioTrack` sink) is what writes to it; until then it
 * reports honestly that no sink has ever been opened.
 */
internal object AudioSinkStats {

    @Volatile
    private var sampleRate: Int = 0

    @Volatile
    private var channels: Int = 0

    @Volatile
    private var opens: Int = 0

    @Volatile
    private var underruns: Int = 0

    fun opened(sampleRate: Int, channels: Int) {
        this.sampleRate = sampleRate
        this.channels = channels
        opens += 1
    }

    fun underrun() {
        underruns += 1
    }

    fun describe(): String =
        if (opens == 0) {
            "no sink opened yet"
        } else {
            "$sampleRate Hz, $channels ch, $opens open(s), $underruns underrun(s)"
        }
}
