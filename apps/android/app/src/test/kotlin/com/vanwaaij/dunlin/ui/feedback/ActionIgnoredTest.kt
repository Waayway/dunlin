package com.vanwaaij.dunlin.ui.feedback

import com.vanwaaij.dunlin.ui.theme.DesktopSource
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * **A `Backend` command whose result is dropped is a failure the user never sees.** That is
 * the bug phase 9k fixed in six places, and this is the test that stops the seventh.
 *
 * The rule: a file under `ui/` or `di/` that calls one of the backend's *commands* (the
 * calls that change something, as opposed to the reads that end up in a `BackendResult`
 * the screen renders) must also contain `reportFailure(` — [reportFailure] being the one
 * sanctioned way to finish one. A new ViewModel that writes `backend.setFavorite(id, true)`
 * and then reloads the page fails here, by name, with the line to read.
 *
 * It is a text scan, like `NoRawColoursTest`, and for the same reason: a custom lint check
 * means a second Gradle module for one rule, while a scan costs nothing and fails in the
 * run the owner already watches. The cost is that it can be fooled (a command called
 * through an alias, a result passed to a helper in another file); what it cannot be fooled
 * by is the thing that actually happened five times in this codebase — a `launch { }` with
 * an unused result in it.
 */
class ActionIgnoredTest {

    /** The calls that change something on TIDAL's side or in the core. */
    private val commands = listOf(
        "setFavorite", "play", "resume", "pause", "seek", "next", "previous",
        "enqueue", "enqueueNext", "addTracksToPlaylist",
        "removeFromQueue", "jumpTo", "clearUserQueue", "setShuffle", "setRepeat", "setVolumePosition",
        "setSleepTimer", "setAllowAiTracks", "logout",
        // Phase 18: the equalizer's three writes. `setActiveOutput` is deliberately not
        // here — it answers with Unit, not a BackendResult, because it is a live hint a
        // route callback pushes rather than an action a user started.
        "setTargetEqualizer", "createOutputProfile", "removeOutputProfile",
    )

    private val callsACommand = Regex(
        """backend\.(${commands.joinToString("|")})\(""",
    )

    /**
     * The files that answer a result another documented way. Each entry is a promise that
     * has to be re-read when the file changes, which is why there are two and not ten.
     */
    private val exempt = mapOf(
        "LoginViewModel.kt" to
            "every call is matched on and becomes LoginUiState.Failed with a Try again button",
    )

    @Test
    fun `no screen, view model or container drops a backend command's result`() {
        val sources = scanned()
        assumeTrue(sources.isNotEmpty())
        val offenders = sources
            .filter { callsACommand.containsMatchIn(it.readText()) }
            .filterNot { it.name in exempt }
            .filterNot { it.readText().contains("reportFailure(") }
            .map { it.name }
            .toSortedSet()
        assertEquals(
            "a backend command's BackendResult is dropped here: finish it with " +
                "reportFailure(feedback, UserAction.…) so a refusal reaches the user",
            emptySet<String>(),
            offenders,
        )
    }

    @Test
    fun `the scan is actually looking at the files that call commands`() {
        val sources = scanned()
        assumeTrue(sources.isNotEmpty())
        // The complement: if this were zero the test above would be green for free.
        val callers = sources.filter { callsACommand.containsMatchIn(it.readText()) }.map { it.name }
        assertTrue("the scan found no command callers at all", callers.size >= 3)
        assertTrue("PlayerViewModel.kt is the main one", "PlayerViewModel.kt" in callers)
        assertTrue("the favourite holder is the other", "FavoriteState.kt" in callers)
    }

    /** Every Kotlin file under `ui/` and `di/` in the main source set. */
    private fun scanned(): List<File> = listOf("ui", "di")
        .mapNotNull { sources(it) }
        .flatMap { dir -> dir.walkTopDown().filter { it.isFile && it.extension == "kt" } }

    private fun sources(packageName: String): File? {
        val relative = "src/main/kotlin/com/vanwaaij/dunlin/$packageName"
        val local = File(System.getProperty("user.dir") ?: ".", relative)
        if (local.isDirectory) return local
        return DesktopSource.file("apps/android/app/$relative")?.takeIf { it.isDirectory }
    }
}
