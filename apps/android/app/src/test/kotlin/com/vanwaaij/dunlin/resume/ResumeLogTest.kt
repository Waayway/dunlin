package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The decision log and the two sentences the settings screen shows. */
class ResumeLogTest {

    @get:Rule
    val folder = TemporaryFolder()

    private fun entry(at: Long, by: String = "com.google.android.projection.gearhead") =
        ResumeLogEntry(at, by, "played", "resuming \"Blue Hour\" at 1:23")

    @Test
    fun `survives process death`() = runTest {
        val file = File(folder.root, "resume-log")
        val first = ResumeLog(file, io = Dispatchers.Unconfined)
        first.record(entry(1_000))
        first.record(entry(2_000))
        val reloaded = ResumeLog(file, io = Dispatchers.Unconfined)
        reloaded.load()
        assertEquals(2, reloaded.entries.value.size)
        assertEquals(2_000L, reloaded.entries.value.first().atEpochMs)
    }

    @Test
    fun `keeps twenty, newest first`() = runTest {
        val log = ResumeLog(File(folder.root, "resume-log"), io = Dispatchers.Unconfined)
        repeat(30) { log.record(entry(it.toLong())) }
        assertEquals(ResumeLog.MAX, log.entries.value.size)
        assertEquals(29L, log.entries.value.first().atEpochMs)
    }

    @Test
    fun `a corrupt log file reads as empty rather than throwing`() = runTest {
        val file = File(folder.root, "resume-log")
        file.writeText("not a log at all")
        val log = ResumeLog(file, io = Dispatchers.Unconfined)
        log.load()
        assertEquals(emptyList<ResumeLogEntry>(), log.entries.value)
    }

    @Test
    fun `a reason holding the separator round trips`() = runTest {
        val file = File(folder.root, "resume-log")
        val log = ResumeLog(file, io = Dispatchers.Unconfined)
        log.record(ResumeLogEntry(1, "caller", "played", "a|b\nc"))
        val reloaded = ResumeLog(file, io = Dispatchers.Unconfined)
        reloaded.load()
        assertEquals("a|b\nc", reloaded.entries.value.first().reason)
    }

    @Test
    fun `the log line names the caller in words the owner recognises`() {
        assertTrue(ResumeLogLines.headline(entry(0)).contains("Android Auto"))
        assertEquals("System media controls", ResumeLogLines.who("com.android.systemui"))
        assertEquals("Bluetooth media button", ResumeLogLines.who("com.android.bluetooth"))
        assertEquals("Test resume now", ResumeLogLines.who(ResumeLogEntry.SELF))
        assertEquals("com.example.unknown", ResumeLogLines.who("com.example.unknown"))
    }

    @Test
    fun `the will-resume line says what and when`() {
        val session = ResumeSession(
            queue = listOf(
                ResumeTrack("t1", "Blue Hour", "Tern", "Blue Hour", "ar1", "al1", 214_000, null, false),
            ),
            currentIndex = 0,
            positionMs = 83_000,
            shuffle = ShuffleMode.Off,
            repeat = RepeatMode.Off,
            lastPlayedAtEpochMs = 0,
            context = ResumeContext.None,
        )
        assertEquals(
            "Will resume: Blue Hour — Tern at 1:23, saved 14 min ago",
            ResumeSummary.describe(session, ageMs = 14 * 60_000),
        )
        assertEquals(ResumeSummary.NOTHING, ResumeSummary.describe(null, 0))
        // Signed out overrides a stored session: the queue on disk cannot be played
        // without an account, so promising a resume would be a lie.
        assertEquals(
            ResumePolicy.NOT_SIGNED_IN,
            ResumeSummary.describe(session, ageMs = 14 * 60_000, signedIn = false),
        )
        assertEquals(ResumePolicy.NOT_SIGNED_IN, ResumeSummary.describe(null, 0, signedIn = false))
    }

    @Test
    fun `the age reads naturally at every scale`() {
        assertEquals("less than a minute", ResumeSummary.age(5_000))
        assertEquals("14 min", ResumeSummary.age(14 * 60_000))
        assertEquals("3 h", ResumeSummary.age(3 * 3_600_000))
        assertEquals("2 days", ResumeSummary.age(48 * 3_600_000))
    }
}
