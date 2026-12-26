package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.trackListKey
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.staggeredEntrance
import kotlinx.coroutines.delay

/**
 * The virtualised track list used by every list screen. A [LazyColumn] by default, so a
 * 60-track playlist only composes the rows on screen, and the fixed trailing columns of
 * [TrackRow] keep hearts, quality pills and durations aligned down the list.
 *
 * [allowAi] decides whether an AI-tagged row is playable; the row is dimmed and the tap
 * reports [AiFilter.BLOCKED_MESSAGE] instead (decision D4). The caller has already removed
 * whatever the filter hides, so this never silently drops a row.
 *
 * Two bits of motion (phase 9c), and the second is the one worth reading twice:
 *
 * - `Modifier.animateItem()`, so a track added to or removed from the list slides instead
 *   of teleporting. It is the lazy layout's own animation and costs nothing while nothing
 *   moves.
 * - A stagger on the first screenful, **once**. `entering` is true for exactly as long as
 *   the stagger lasts and is then false for the life of the list, so scrolling back to the
 *   top does not set it off again. That single flag flip is the only recomposition this
 *   adds to a list.
 */
@Composable
fun TrackList(
    tracks: List<Track>,
    currentTrackId: TrackId?,
    allowAi: Boolean,
    onPlay: (Track) -> Unit,
    onBlocked: (Track) -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
    header: (@Composable () -> Unit)? = null,
    onOpenMenu: ((Track) -> Unit)? = null,
) {
    var entering by remember { mutableStateOf(true) }
    LaunchedEffect(Unit) {
        delay(Motion.Stagger.TOTAL_MS.toLong())
        entering = false
    }
    LazyColumn(modifier = modifier.fillMaxSize(), contentPadding = contentPadding) {
        if (header != null) {
            item(key = "header") { header() }
        }
        itemsIndexed(
            items = tracks,
            key = ::trackListKey,
            contentType = { _, _ -> "track" },
        ) { index, track ->
            val blocked = AiFilter.isBlocked(track, allowAi)
            TrackRow(
                track = track,
                isCurrent = track.id == currentTrackId,
                blocked = blocked,
                onClick = { if (blocked) onBlocked(track) else onPlay(track) },
                modifier = Modifier
                    .animateItem()
                    .staggeredEntrance(index = index, enabled = entering),
                onOpenMenu = onOpenMenu?.let { { it(track) } },
            )
        }
    }
}
