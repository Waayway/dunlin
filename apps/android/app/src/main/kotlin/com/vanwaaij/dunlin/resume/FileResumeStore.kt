package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.car.CarLog
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * [ResumeStore] over two files in a directory the caller owns (the app's internal
 * storage, so it survives process death, force-stop and reboot and is wiped only by
 * "Clear data").
 *
 * Every write is atomic — a temp file, `fsync`, then `rename` — because the write that
 * matters most is the one happening when the system kills the process or the user turns
 * the car off. A rename either happened or did not; a partially written file cannot
 * appear in its place.
 *
 * Nothing here throws: an [IOException] is logged and swallowed (a failed resume write
 * must never take playback down with it), and a corrupt read is "nothing stored".
 */
class FileResumeStore(
    private val dir: File,
    private val log: CarLog = CarLog.None,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ResumeStore {

    private val sessionFile = File(dir, SESSION_FILE)
    private val positionFile = File(dir, POSITION_FILE)

    /** Serialises writes so a position write cannot interleave with a queue snapshot. */
    private val lock = Mutex()

    override suspend fun read(): ResumeSession? = withContext(io) {
        val raw = readText(sessionFile) ?: return@withContext null
        val session = ResumeCodec.decode(raw)
        if (session == null) {
            log.log("resume store: ${sessionFile.name} is unreadable (${raw.length} bytes); nothing to resume")
            return@withContext null
        }
        val position = readText(positionFile)?.let { PositionCodec.decode(it) }
        if (position == null || position.atEpochMs < session.lastPlayedAtEpochMs) {
            session
        } else {
            // The five-second position file is the newer truth; the queue in the session
            // file is still the right queue.
            session.copy(positionMs = position.positionMs, lastPlayedAtEpochMs = position.atEpochMs)
        }
    }

    override suspend fun write(session: ResumeSession) {
        withContext(io) {
            lock.withLock {
                writeAtomically(sessionFile, ResumeCodec.encode(session))
                // The session carries its own position, so the stale position file must go.
                writeAtomically(
                    positionFile,
                    PositionCodec.encode(
                        PositionCodec.Position(session.positionMs, session.lastPlayedAtEpochMs),
                    ),
                )
            }
        }
    }

    override suspend fun writePosition(positionMs: Long, atEpochMs: Long) {
        withContext(io) {
            lock.withLock {
                writeAtomically(positionFile, PositionCodec.encode(PositionCodec.Position(positionMs, atEpochMs)))
            }
        }
    }

    override suspend fun clear() {
        withContext(io) {
            lock.withLock {
                sessionFile.delete()
                positionFile.delete()
                log.log("resume store: cleared on request")
            }
        }
    }

    private fun readText(file: File): String? = try {
        if (file.isFile) file.readText() else null
    } catch (e: IOException) {
        log.log("resume store: cannot read ${file.name}: ${e.message}")
        null
    }

    private fun writeAtomically(target: File, text: String) {
        val tmp = File(dir, target.name + TMP_SUFFIX)
        try {
            if (!dir.isDirectory && !dir.mkdirs()) {
                log.log("resume store: cannot create $dir")
                return
            }
            FileOutputStream(tmp).use { out ->
                out.write(text.toByteArray(Charsets.UTF_8))
                out.flush()
                // Without this the rename can land before the bytes do, and a power cut
                // leaves an empty file where the queue was.
                out.fd.sync()
            }
            if (!tmp.renameTo(target)) {
                // Some filesystems refuse to rename onto an existing file.
                target.delete()
                if (!tmp.renameTo(target)) {
                    log.log("resume store: cannot rename ${tmp.name} to ${target.name}")
                    tmp.delete()
                }
            }
        } catch (e: IOException) {
            log.log("resume store: cannot write ${target.name}: ${e.message}")
            tmp.delete()
        }
    }

    private companion object {
        const val SESSION_FILE = "resume-session"
        const val POSITION_FILE = "resume-position"
        const val TMP_SUFFIX = ".tmp"
    }
}
