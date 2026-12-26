package com.vanwaaij.dunlin.ui.trackmenu

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.map
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.Track
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * D-21: the one track-overflow sheet in the app, opened from a long-press or the trailing
 * "more" button on any [com.vanwaaij.dunlin.ui.components.TrackRow]. A composition local
 * and not a parameter threaded through every track list, for the same reason as
 * [com.vanwaaij.dunlin.ui.LocalFavorites] — the row is many levels below the shell, which
 * is where the sheet itself is drawn (it needs the nav controller and the player).
 *
 * Holds only [target] and the [playlists] a "Add to playlist" step asked for; the actual
 * queue/navigation/playlist calls stay with whoever renders the sheet, because only that
 * caller has the `PlayerViewModel` and the `NavHostController` to make them with.
 */
@Stable
class TrackMenuController(private val backend: Backend, private val scope: CoroutineScope) {

    var target: Track? by mutableStateOf(null)
        private set

    var playlists: BackendResult<List<Playlist>> by mutableStateOf(BackendResult.Loading)
        private set

    fun open(track: Track) {
        target = track
        playlists = BackendResult.Loading
    }

    fun dismiss() {
        target = null
    }

    /** "Add to playlist…": asks the backend once the picker step is shown. */
    fun loadPlaylists() {
        scope.launch {
            playlists = backend.library().map { it.playlists }
        }
    }
}

val LocalTrackMenu = staticCompositionLocalOf<TrackMenuController> {
    error("No TrackMenuController provided")
}
