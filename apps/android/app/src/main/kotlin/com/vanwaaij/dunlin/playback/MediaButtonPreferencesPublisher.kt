package com.vanwaaij.dunlin.playback

import androidx.media3.common.util.UnstableApi
import androidx.media3.session.CommandButton
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.ui.favorites.FavoriteHearts
import com.vanwaaij.dunlin.ui.favorites.HeartState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

/**
 * Keeps the session's media button preferences in step with [Backend.playerState] and the
 * same [FavoriteHearts] the phone UI reads — the one instance the whole app shares
 * (`AppContainer.favorites`) — so a change from any side (a tap in the car, a tap on the
 * phone, a resume plan setting the modes before playback starts) reaches the car too.
 */
@UnstableApi
class MediaButtonPreferencesPublisher(
    private val backend: Backend,
    private val favorites: FavoriteHearts,
    private val scope: CoroutineScope,
    private val onButtonsChanged: (List<CommandButton>) -> Unit,
) {

    private var job: Job? = null

    fun start() {
        if (job != null) return
        job = scope.launch {
            val buttons = combine(backend.playerState, favorites.view) { state, favoriteView ->
                MediaButtonPreferences.of(
                    shuffle = state.shuffle,
                    repeat = state.repeat,
                    favorite = state.current?.let(favoriteView::heart) ?: HeartState.Unknown,
                    hasCurrentTrack = state.current != null,
                )
            }
            // Both sources tick far more often than shuffle, repeat or the heart actually
            // change (every position update, every optimistic heart write); without this
            // the session would republish the same buttons on every one.
            buttons.distinctUntilChanged().collect(onButtonsChanged)
        }
    }

    fun stop() {
        job?.cancel()
        job = null
    }
}
