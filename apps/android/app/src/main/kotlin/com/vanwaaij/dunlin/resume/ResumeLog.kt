package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.car.CarLog
import java.io.File
import java.io.IOException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * The last [MAX] resume decisions, newest first, behind Settings > Android Auto and car >
 * "Why did/didn't it start?".
 *
 * It is persisted for the reason the screen exists: the interesting decision happens while
 * the owner is driving and the app is not on screen, and the process may well be gone by
 * the time he looks. One small file, rewritten atomically — the same approach as
 * [FileResumeStore], and equally unable to throw into the caller.
 */
class ResumeLog(
    private val file: File?,
    private val log: CarLog = CarLog.None,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {

    private val _entries = MutableStateFlow<List<ResumeLogEntry>>(emptyList())

    /** Newest first. */
    val entries: StateFlow<List<ResumeLogEntry>> = _entries.asStateFlow()

    private val lock = Mutex()

    suspend fun load() {
        val target = file ?: return
        val text = withContext(io) {
            try {
                if (target.isFile) target.readText() else null
            } catch (e: IOException) {
                log.log("resume log: cannot read ${target.name}: ${e.message}")
                null
            }
        } ?: return
        _entries.value = decode(text)
    }

    suspend fun record(entry: ResumeLogEntry) {
        val kept = (listOf(entry) + _entries.value).take(MAX)
        _entries.value = kept
        log.log("resume: ${entry.requestedBy} asked -> ${entry.verdict}: ${entry.reason}")
        val target = file ?: return
        withContext(io) {
            lock.withLock {
                val tmp = File(target.parentFile ?: target, target.name + ".tmp")
                try {
                    tmp.writeText(encode(kept))
                    if (!tmp.renameTo(target)) {
                        target.delete()
                        if (!tmp.renameTo(target)) tmp.delete()
                    }
                } catch (e: IOException) {
                    log.log("resume log: cannot write ${target.name}: ${e.message}")
                    tmp.delete()
                }
            }
        }
    }

    internal fun encode(entries: List<ResumeLogEntry>): String = buildString {
        append(HEADER).append(' ').append(VERSION).append('\n')
        entries.forEach { entry ->
            append(entry.atEpochMs).append(TextFields.SEP)
                .append(TextFields.escape(entry.requestedBy)).append(TextFields.SEP)
                .append(TextFields.escape(entry.verdict)).append(TextFields.SEP)
                .append(TextFields.escape(entry.reason)).append('\n')
        }
    }

    internal fun decode(text: String): List<ResumeLogEntry> {
        val lines = text.lineSequence().filter { it.isNotEmpty() }.toList()
        val header = lines.firstOrNull()?.split(' ') ?: return emptyList()
        if (header.size != 2 || header[0] != HEADER || header[1].toIntOrNull() != VERSION) return emptyList()
        return lines.drop(1).mapNotNull { line ->
            val parts = line.split(TextFields.SEP)
            val at = parts.getOrNull(0)?.toLongOrNull()
            if (parts.size != 4 || at == null) {
                null
            } else {
                ResumeLogEntry(
                    atEpochMs = at,
                    requestedBy = TextFields.unescape(parts[1]),
                    verdict = TextFields.unescape(parts[2]),
                    reason = TextFields.unescape(parts[3]),
                )
            }
        }.take(MAX)
    }

    companion object {
        /** The brief's twenty. */
        const val MAX = 20

        private const val HEADER = "dunlin-resume-log"
        private const val VERSION = 1
    }
}
