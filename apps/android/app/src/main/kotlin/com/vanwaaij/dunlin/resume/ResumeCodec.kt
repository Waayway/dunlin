package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode

/**
 * The on-disk format of a [ResumeSession]: one line per field, one `t` line per track,
 * fields separated by `|`, with a version on the first line.
 *
 * Why a hand-written text format and not JSON or kotlinx-serialization: the app has no
 * serialisation dependency (phase 9b deliberately left it out), the format has to be
 * readable with `adb shell run-as cat` when the owner's car does not resume, and a
 * line-based format truncates safely — a half-written file loses tracks from the end
 * instead of becoming unparsable. [decode] never throws; anything it does not understand
 * reads as `null`, which the store turns into "nothing stored".
 *
 * Changing the format means bumping [VERSION] and keeping the old branch in [decode];
 * `ResumeCodecTest` holds a golden version-1 payload so that can never happen by accident.
 */
object ResumeCodec {

    const val VERSION = 1

    private const val HEADER = "dunlin-resume"
    private const val SEP = TextFields.SEP
    private const val TRACK_FIELDS = 9

    fun encode(session: ResumeSession): String = buildString {
        append(HEADER).append(' ').append(VERSION).append('\n')
        append("index ").append(session.currentIndex).append('\n')
        append("position ").append(session.positionMs).append('\n')
        append("shuffle ").append(session.shuffle.name).append('\n')
        append("repeat ").append(session.repeat.name).append('\n')
        append("played ").append(session.lastPlayedAtEpochMs).append('\n')
        append("context ")
            .append(session.context.kind.name).append(SEP)
            .append(escape(session.context.id)).append(SEP)
            .append(escape(session.context.label)).append('\n')
        session.queue.forEach { track ->
            append("t ")
                .append(escape(track.trackId)).append(SEP)
                .append(escape(track.title)).append(SEP)
                .append(escape(track.artist)).append(SEP)
                .append(escape(track.album)).append(SEP)
                .append(escape(track.artistId)).append(SEP)
                .append(escape(track.albumId)).append(SEP)
                .append(track.durationMs).append(SEP)
                .append(escape(track.artworkUri ?: "")).append(SEP)
                .append(if (track.fromUserQueue) '1' else '0').append('\n')
        }
    }

    /** Null for a corrupt, truncated, empty or newer-version payload. */
    fun decode(text: String): ResumeSession? {
        val lines = text.lineSequence().filter { it.isNotEmpty() }.toList()
        val header = lines.firstOrNull()?.split(' ') ?: return null
        if (header.size != 2 || header[0] != HEADER) return null
        if (header[1].toIntOrNull() != VERSION) return null

        var index: Int? = null
        var position: Long? = null
        var shuffle = ShuffleMode.Off
        var repeat = RepeatMode.Off
        var played = 0L
        var context = ResumeContext.None
        val queue = mutableListOf<ResumeTrack>()

        lines.drop(1).forEach { line ->
            val key = line.substringBefore(' ')
            val value = line.substringAfter(' ', "")
            when (key) {
                "index" -> index = value.toIntOrNull() ?: return null
                "position" -> position = value.toLongOrNull() ?: return null
                "shuffle" -> shuffle = shuffleOf(value) ?: return null
                "repeat" -> repeat = RepeatMode.entries.firstOrNull { it.name == value } ?: return null
                "played" -> played = value.toLongOrNull() ?: return null
                "context" -> context = decodeContext(value) ?: return null
                "t" -> queue += decodeTrack(value) ?: return null
                else -> Unit // an unknown key from a future minor change is ignored on purpose
            }
        }

        val currentIndex = index ?: return null
        val positionMs = position ?: return null
        if (queue.isEmpty()) return null
        if (currentIndex !in queue.indices) return null
        return ResumeSession(
            queue = queue.toList(),
            currentIndex = currentIndex,
            positionMs = positionMs,
            shuffle = shuffle,
            repeat = repeat,
            lastPlayedAtEpochMs = played,
            context = context,
        )
    }

    /**
     * The shuffle mode by name, old names included.
     *
     * Phase 9e renamed the [ShuffleMode] constants to the shared Rust core's
     * (`On`/`KeepAlbumRuns`/`KeepArtistRuns` became `Tracks`/`AlbumRuns`/`ArtistRuns`),
     * and this format persists the name. A file written by the install the owner already
     * has on his phone still holds an old name, so those three are still *read*; nothing
     * writes them any more. This is why the version did not have to be bumped: the shape
     * of the file is unchanged and every old payload still parses to the same meaning.
     */
    private fun shuffleOf(value: String): ShuffleMode? =
        ShuffleMode.entries.firstOrNull { it.name == value } ?: LEGACY_SHUFFLE_NAMES[value]

    private val LEGACY_SHUFFLE_NAMES = mapOf(
        "On" to ShuffleMode.Tracks,
        "KeepAlbumRuns" to ShuffleMode.AlbumRuns,
        "KeepArtistRuns" to ShuffleMode.ArtistRuns,
    )

    private fun decodeContext(value: String): ResumeContext? {
        val parts = value.split(SEP)
        if (parts.size != 3) return null
        val kind = ResumeContextKind.entries.firstOrNull { it.name == parts[0] } ?: return null
        return ResumeContext(kind = kind, id = unescape(parts[1]), label = unescape(parts[2]))
    }

    private fun decodeTrack(value: String): ResumeTrack? {
        val parts = value.split(SEP)
        if (parts.size != TRACK_FIELDS) return null
        val duration = parts[6].toLongOrNull() ?: return null
        val artwork = unescape(parts[7])
        return ResumeTrack(
            trackId = unescape(parts[0]),
            title = unescape(parts[1]),
            artist = unescape(parts[2]),
            album = unescape(parts[3]),
            artistId = unescape(parts[4]),
            albumId = unescape(parts[5]),
            durationMs = duration,
            artworkUri = artwork.ifEmpty { null },
            fromUserQueue = parts[8] == "1",
        )
    }

    /** A track title may hold any character, including the separator and a newline. */
    private fun escape(value: String) = TextFields.escape(value)

    private fun unescape(value: String) = TextFields.unescape(value)
}
