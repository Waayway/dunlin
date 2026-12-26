package com.vanwaaij.dunlin.audio

import android.media.AudioFormat

/**
 * What to tell `AudioTrack`'s format builder about channel layout.
 *
 * Mono and stereo get the positional masks every device recognizes (`CHANNEL_OUT_MONO`,
 * `CHANNEL_OUT_STEREO`). Past two channels there is no named `CHANNEL_OUT_*` constant this
 * app can pick blind — 5.1, 7.1 and friends all assume an exact speaker layout TIDAL's own
 * stream metadata does not promise — so those go through the channel-*index* mask instead,
 * where bit `i` means "channel `i` of the stream" and not a named speaker position.
 *
 * The bug this replaces: `(1 shl channels) - 1` passed to the *positional* APIs. For six
 * channels that is `0x3F`, which collides with `CHANNEL_OUT_DEFAULT` and other reserved
 * positional bits and makes `AudioTrack.setChannelMask`/`getMinBufferSize` fail with
 * `ERROR_BAD_VALUE`. The same bit pattern is exactly correct for an *index* mask — there is
 * no reserved bit 0 in that space — which is why [Index] keeps the formula and [Positional]
 * does not.
 */
internal sealed interface ChannelMask {
    val mask: Int

    data class Positional(override val mask: Int) : ChannelMask
    data class Index(override val mask: Int) : ChannelMask

    companion object {
        fun forChannelCount(channels: Int): ChannelMask = when (channels) {
            1 -> Positional(AudioFormat.CHANNEL_OUT_MONO)
            2 -> Positional(AudioFormat.CHANNEL_OUT_STEREO)
            else -> Index((1 shl channels) - 1)
        }
    }
}
