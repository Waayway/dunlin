package com.vanwaaij.dunlin.ui.preview

import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.fake.FixtureCatalogue
import com.vanwaaij.dunlin.di.Settings
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.HomeItem
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.Shelf
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.ui.components.MiniPlayer
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.screens.HistoryScreen
import com.vanwaaij.dunlin.ui.screens.HomeScreen
import com.vanwaaij.dunlin.ui.screens.QueueScreen
import com.vanwaaij.dunlin.ui.screens.SettingsScreen
import com.vanwaaij.dunlin.ui.player.PlaybackPosition
import com.vanwaaij.dunlin.ui.player.QueueState
import com.vanwaaij.dunlin.ui.player.TransportState
import com.vanwaaij.dunlin.ui.screens.TrackListEvents
import com.vanwaaij.dunlin.ui.theme.DunlinTheme
import com.vanwaaij.dunlin.ui.theme.ThemeChoice

/**
 * Previews over the fixture catalogue, for Android Studio's preview pane and for
 * `@PreviewTest`-style tooling later. They are in the debug source set so they never ship.
 *
 * They are NOT a substitute for seeing the app: rendering a preview needs Android Studio or
 * an emulator, neither of which runs on the build host. The owner's phone is the test device.
 */
private val catalogue = FixtureCatalogue(seed = 20_261_130L)

private val noEvents = TrackListEvents(
    onPlayAll = {},
    onShuffleAll = {},
    onPlayTrack = {},
    onBlockedTrack = {},
    onOpenSort = {},
    onRetry = {},
)

private fun previewPlayerState() = PlayerState(
    status = PlaybackStatus.Playing,
    current = catalogue.allTracks.first(),
    positionMs = 42_000,
    sleepTimer = SleepTimer.After(30),
    contextLabel = catalogue.albums.first().title,
    contextQueue = catalogue.allTracks.drop(1).take(5).mapIndexed { index, track ->
        QueueItem(entryId = "ctx-$index", track = track)
    },
)

private fun previewShelf() =
    Shelf("recent", "Recently played", catalogue.albums.take(6).map(HomeItem::AlbumItem))

private val previewTransport = TransportState.of(previewPlayerState())
private val previewQueue = QueueState.of(previewPlayerState())
private val previewPosition = PlaybackPosition.of(previewPlayerState())

@Preview(name = "Home dark", showBackground = true)
@Composable
private fun HomeDarkPreview() {
    DunlinTheme(ThemeChoice.Dark) {
        HomeScreen(
            state = BackendResult.Ok(
                HomeFeed(listOf(previewShelf())),
            ),
            onAlbumClick = {},
            onPlaylistClick = {},
            onArtistClick = {},
            onRetry = {},
            isRefreshing = false,
            onRefresh = {},
        )
    }
}

@Preview(name = "Home light", showBackground = true)
@Composable
private fun HomeLightPreview() {
    DunlinTheme(ThemeChoice.Light) {
        HomeScreen(
            state = BackendResult.Ok(
                HomeFeed(listOf(previewShelf())),
            ),
            onAlbumClick = {},
            onPlaylistClick = {},
            onArtistClick = {},
            onRetry = {},
            isRefreshing = false,
            onRefresh = {},
        )
    }
}

@Preview(name = "Track row: AI blocked", showBackground = true)
@Composable
private fun BlockedTrackRowPreview() {
    DunlinTheme(ThemeChoice.Dark) {
        TrackRow(
            track = catalogue.allTracks.first { it.isAiGenerated },
            blocked = true,
            onClick = {},
        )
    }
}

@Preview(name = "Mini player", showBackground = true)
@Composable
private fun MiniPlayerPreview() {
    DunlinTheme(ThemeChoice.Dark) {
        MiniPlayer(
            transport = previewTransport,
            progress = { previewPosition.fraction },
            onOpen = {},
            onPlayPause = {},
            onNext = {},
        )
    }
}

@Preview(name = "Queue", showBackground = true)
@Composable
private fun QueuePreview() {
    DunlinTheme(ThemeChoice.Dark) {
        QueueScreen(
            queue = previewQueue,
            onPlayNow = {},
            onRemove = {},
            onClearUserQueue = {},
        )
    }
}

@Preview(name = "History", showBackground = true)
@Composable
private fun HistoryPreview() {
    DunlinTheme(ThemeChoice.Dark) {
        val entries = catalogue.history()
        HistoryScreen(
            state = BackendResult.Ok(entries),
            entries = entries,
            sort = SortOrder(),
            allowAi = false,
            currentTrackId = null,
            playedAgo = { "2 hours ago" },
            events = noEvents,
            isRefreshing = false,
            onRefresh = {},
        )
    }
}

@Preview(name = "Settings", showBackground = true)
@Composable
private fun SettingsPreview() {
    DunlinTheme(ThemeChoice.Dark) {
        SettingsScreen(
            settings = Settings(),
            onAllowAiChange = {},
            onQualityChange = {},
            onBufferAheadChange = {},
            onAutoplayChange = {},
            onAudioCacheEnabledChange = {},
            onAudioCacheLimitChange = {},
            onClearAudioCache = {},
            onCrossfadeSecsChange = {},
            onSpeedChange = {},
            onThemeChange = {},
            onOpenCarSettings = {},
            onOpenEqualizer = {},
        )
    }
}

@Preview(name = "Loading and error states", showBackground = true)
@Composable
private fun StatesPreview() {
    DunlinTheme(ThemeChoice.Dark) {
        HomeScreen(
            state = BackendResult.Failed("No connection"),
            onAlbumClick = {},
            onPlaylistClick = {},
            onArtistClick = {},
            onRetry = {},
            isRefreshing = false,
            onRefresh = {},
        )
    }
}
