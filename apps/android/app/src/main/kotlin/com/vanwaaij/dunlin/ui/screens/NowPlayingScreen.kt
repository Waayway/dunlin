@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package com.vanwaaij.dunlin.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.images.CoverSize
import com.vanwaaij.dunlin.ui.components.CoverArt
import com.vanwaaij.dunlin.ui.components.PlayerActions
import com.vanwaaij.dunlin.ui.components.PlayerControls
import com.vanwaaij.dunlin.ui.components.Timeline
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.nav.WidthClass
import com.vanwaaij.dunlin.ui.player.PlaybackPosition
import com.vanwaaij.dunlin.ui.player.QueueState
import com.vanwaaij.dunlin.ui.player.TransportState
import com.vanwaaij.dunlin.ui.theme.Dimens

private enum class NowPlayingTab(val label: String) { Lyrics("Lyrics"), Queue("Queue") }

/**
 * Now Playing, fullscreen. Large cover, title/artist/album, transport, and a Lyrics/Queue
 * tab row: side by side with the cover on expanded width, stacked underneath on compact.
 *
 * It takes three narrow slices instead of the player snapshot. The position is only handed
 * on as a lambda — to the seek bar and to the lyrics pane — so a tick does not recompose
 * the cover, the titles or the queue list.
 */
@Composable
fun NowPlayingScreen(
    transport: TransportState,
    position: () -> PlaybackPosition,
    queue: QueueState,
    lyrics: BackendResult<Lyrics>,
    widthClass: WidthClass,
    actions: PlayerActions,
    onRetryLyrics: () -> Unit,
    onPlayQueueItem: (QueueItem) -> Unit,
    onRemoveQueueItem: (QueueItem) -> Unit,
    onClearUserQueue: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val track = transport.current
    if (track == null) {
        Column(
            modifier = modifier.fillMaxSize().padding(Dimens.gapLarge),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Text("Nothing is playing", style = MaterialTheme.typography.titleMedium)
        }
        return
    }

    var tab by remember { mutableStateOf(NowPlayingTab.Lyrics) }

    // The cover sits back a little while playback is paused and comes up again on play —
    // the record stopping and starting. Read inside `graphicsLayer`, so the spring moves
    // one layer and recomposes nothing: not the titles under it, not the lyrics pane.
    val reduce = LocalReduceMotion.current
    val coverScale = remember { Animatable(if (transport.isPlaying) 1f else Motion.Scale.PAUSED_COVER) }
    LaunchedEffect(transport.isPlaying, reduce) {
        val target = if (transport.isPlaying) 1f else Motion.Scale.PAUSED_COVER
        if (reduce) coverScale.snapTo(target) else coverScale.animateTo(target, Motion.Spring.settle)
    }

    val player: @Composable (Modifier) -> Unit = { paneModifier ->
        Column(
            modifier = paneModifier.padding(Dimens.gutter),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            CoverArt(
                url = track.coverUrl,
                id = track.albumId.value,
                title = track.albumTitle,
                modifier = Modifier
                    .sizeIn(maxWidth = Dimens.nowPlayingMaxArt, maxHeight = Dimens.nowPlayingMaxArt)
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .graphicsLayer {
                        val value = coverScale.value
                        scaleX = value
                        scaleY = value
                    },
                shape = MaterialTheme.shapes.large,
                size = CoverSize.Full,
            )
            Text(
                text = track.title,
                style = MaterialTheme.typography.headlineMedium,
                textAlign = TextAlign.Center,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(top = Dimens.gap),
            )
            Text(
                text = track.artistName,
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            Text(
                text = track.albumTitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            Timeline(
                position = position,
                onSeek = actions.onSeek,
                modifier = Modifier.padding(top = Dimens.gap),
            )
            PlayerControls(transport = transport, actions = actions)
        }
    }

    val panes: @Composable (Modifier) -> Unit = { paneModifier ->
        Column(paneModifier) {
            TabRow(selectedTabIndex = tab.ordinal) {
                NowPlayingTab.entries.forEach { entry ->
                    Tab(
                        selected = entry == tab,
                        onClick = { tab = entry },
                        text = { Text(entry.label) },
                    )
                }
            }
            when (tab) {
                NowPlayingTab.Lyrics -> LyricsPane(
                    lyrics = lyrics,
                    positionMs = { position().positionMs },
                    onRetry = onRetryLyrics,
                    modifier = Modifier.weight(1f),
                )

                NowPlayingTab.Queue -> QueueScreen(
                    queue = queue,
                    onPlayNow = onPlayQueueItem,
                    onRemove = onRemoveQueueItem,
                    onClearUserQueue = onClearUserQueue,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }

    if (widthClass.usesTwoPanes) {
        Row(modifier.fillMaxSize()) {
            player(Modifier.weight(1f).fillMaxHeight())
            Box(Modifier.weight(1f).fillMaxHeight()) { panes(Modifier.fillMaxSize()) }
        }
    } else {
        Column(modifier.fillMaxSize()) {
            player(Modifier.fillMaxWidth())
            panes(Modifier.fillMaxWidth().weight(1f))
        }
    }
}
