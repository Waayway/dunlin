package com.vanwaaij.dunlin.resume

/**
 * The position-only file: the write that runs every five seconds while playing. It is a
 * separate file from the session so the heavy queue snapshot is not rewritten (and
 * re-fsynced) twelve times a minute.
 *
 * `dunlin-position 1` then `<positionMs> <atEpochMs>`.
 */
object PositionCodec {

    const val VERSION = 1

    private const val HEADER = "dunlin-position"

    data class Position(val positionMs: Long, val atEpochMs: Long)

    fun encode(position: Position): String =
        "$HEADER $VERSION\n${position.positionMs} ${position.atEpochMs}\n"

    fun decode(text: String): Position? {
        val lines = text.lineSequence().filter { it.isNotEmpty() }.toList()
        if (lines.size < 2) return null
        val header = lines[0].split(' ')
        if (header.size != 2 || header[0] != HEADER) return null
        if (header[1].toIntOrNull() != VERSION) return null
        val parts = lines[1].split(' ')
        if (parts.size != 2) return null
        val positionMs = parts[0].toLongOrNull() ?: return null
        val atEpochMs = parts[1].toLongOrNull() ?: return null
        if (positionMs < 0 || atEpochMs < 0) return null
        return Position(positionMs, atEpochMs)
    }
}
