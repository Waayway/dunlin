package com.vanwaaij.dunlin.ui.favorites

import androidx.compose.runtime.Stable
import com.vanwaaij.dunlin.domain.Track
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * What a heart needs: what to draw, and what a tap does. [FavoriteState] is the one
 * implementation the app runs; this interface exists so a `@Preview` and an instrumented
 * test can draw a row without a backend.
 *
 * `@Stable` and a [StateFlow] rather than a plain value: the shell provides one instance
 * for the whole process ([com.vanwaaij.dunlin.ui.LocalFavorites]) and the flow is read in
 * the heart itself, so a tap recomposes the hearts and not the shell around them.
 */
@Stable
interface FavoriteHearts {

    val view: StateFlow<FavoriteView>

    fun toggle(track: Track)

    companion object {
        /**
         * Draws from the track's own snapshot and does nothing on a tap.
         *
         * The **only** sanctioned users are `@Preview` and the instrumented tests, which
         * have no backend to talk to; the shell always provides the real holder. A silent
         * no-op heart on a real screen is the bug phase 9k removed — which is why the app
         * cannot get one by forgetting to pass a lambda any more: there is no lambda.
         */
        val None: FavoriteHearts = object : FavoriteHearts {
            override val view: StateFlow<FavoriteView> =
                MutableStateFlow(FavoriteView(isLoaded = true))

            override fun toggle(track: Track) = Unit
        }
    }
}
