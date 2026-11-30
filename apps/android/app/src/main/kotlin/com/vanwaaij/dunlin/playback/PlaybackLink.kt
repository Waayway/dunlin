package com.vanwaaij.dunlin.playback

import com.vanwaaij.dunlin.domain.PlayerState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * The app-scoped owner of [PlaybackSessionLink]: one per process, created with
 * `AppContainer`, watching `Backend.playerState` for as long as the process lives.
 *
 * **Not a composable and not a ViewModel.** The thing it owns — a service and a controller
 * — has to outlive every screen: the whole point is that playback survives the Activity
 * being stopped, and a holder tied to a composition would release the controller at the
 * moment it is most needed. It also has to exist in a process that Android Auto started
 * with no Activity at all.
 *
 * `distinctUntilChanged` over [SessionNeed] and not over the whole state: the core pushes a
 * snapshot several times a second while playing, and all of them say `Playing`.
 */
class PlaybackLink(
    private val connector: SessionConnector,
    private val scope: CoroutineScope,
    private val playerState: Flow<PlayerState>,
) {

    private val link = PlaybackSessionLink(connector) { ServiceLog.info(it) }

    /** Starts watching. Called once, from `AppContainer`'s init. */
    fun start() {
        scope.launch {
            playerState
                .map(ServiceDecisions::needFor)
                .distinctUntilChanged()
                .collect { need ->
                    PlaybackReport.need = need
                    link.onNeed(need)
                    PlaybackReport.controller = link.describe()
                }
        }
    }

    /** The Diagnostics line for the controller. */
    fun describeController(): String = link.describe()

    /** For tests and teardown. */
    fun shutdown() = link.shutdown()
}
