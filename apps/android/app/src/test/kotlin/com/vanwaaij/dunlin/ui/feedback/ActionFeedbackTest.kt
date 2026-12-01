package com.vanwaaij.dunlin.ui.feedback

import com.vanwaaij.dunlin.backend.BackendResult
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.take
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The queue, the de-duplication, the log and the retry rule, as one unit. */
@OptIn(ExperimentalCoroutinesApi::class)
class ActionFeedbackTest {

    private val lines = mutableListOf<String>()
    private var now = 0L
    private val feedback = ActionFeedback(log = { lines += it }, clock = { now })

    @Test
    fun `a failed result reports and a successful one says nothing`() = runTest {
        val failed: BackendResult<Unit> = BackendResult.Failed("HTTP 403 Forbidden: nope")
        assertFalse(failed.reportFailure(feedback, UserAction.LikeTrack, subject = "Low Tide"))
        assertTrue(BackendResult.Ok(Unit).reportFailure(feedback, UserAction.LikeTrack))

        val notice = feedback.notices.take(1).toList().single()
        assertEquals("Couldn't like \"Low Tide\": HTTP 403 Forbidden: nope", notice.message)
        assertEquals(1, lines.size)
    }

    @Test
    fun `loading is neither a failure nor a success`() = runTest {
        assertFalse(BackendResult.Loading.reportFailure(feedback, UserAction.Play))
        assertTrue(lines.isEmpty())
    }

    @Test
    fun `the same message twice inside the window is one card but two log lines`() = runTest {
        repeat(3) { feedback.failed(UserAction.LikeTrack, "HTTP 500", subject = "Low Tide") }
        now += ActionDedup.WINDOW_MS
        feedback.failed(UserAction.LikeTrack, "HTTP 500", subject = "Low Tide")

        val notices = feedback.notices.take(2).toList()
        assertEquals(2, notices.size)
        // Every attempt is in the log, which is what the owner is asked to send back.
        assertEquals(4, lines.size)
    }

    @Test
    fun `retry is offered for a like and refused for a queue add`() = runTest {
        feedback.failed(UserAction.LikeTrack, "HTTP 500", subject = "A", retry = {})
        feedback.failed(UserAction.Enqueue, "HTTP 500", retry = {})
        val notices = feedback.notices.take(2).toList()
        assertNotNull(notices[0].retry)
        assertNull("a second add would append twice", notices[1].retry)
    }

    @Test
    fun `a retry that was never offered stays absent`() = runTest {
        feedback.failed(UserAction.LikeTrack, "HTTP 500", subject = "A")
        assertNull(feedback.notices.take(1).toList().single().retry)
    }

    @Test
    fun `the log line carries the track id and the untruncated cause`() {
        val reason = "HTTP 500 " + "b".repeat(400)
        feedback.failed(UserAction.LikeTrack, reason, subject = "A", subjectId = "12345")
        val line = lines.single()
        assertTrue(line.startsWith("LikeTrack refused (track 12345): HTTP 500 bbb"))
        assertEquals(reason.length + "LikeTrack refused (track 12345): ".length, line.length)
    }
}
