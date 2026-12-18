package com.vanwaaij.dunlin.playback

import android.os.Bundle
import androidx.media3.common.MediaItem
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionError
import androidx.media3.session.SessionResult
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.resume.ResumeController
import com.vanwaaij.dunlin.resume.ResumeDecision
import com.vanwaaij.dunlin.resume.ResumeSession
import com.vanwaaij.dunlin.ui.favorites.FavoriteHearts
import kotlinx.coroutines.CoroutineScope

/**
 * Everything a controller — Android Auto, the system's media controls, a Bluetooth media
 * button, Assistant, or the app's own UI — can ask of the session.
 *
 * The two methods that make the owner's car work:
 *
 * - [onGetLibraryRoot] answers an `isRecent` request (Media3's name for
 *   `BrowserRoot.EXTRA_RECENT`) with a root whose single child is the stored track, built
 *   from disk with no network, as "Media resumption" on
 *   developer.android.com/media/implement/surfaces/mobile requires;
 * - [onPlaybackResumption] hands back the stored queue, index and position so Media3 can
 *   restart the service and continue where the owner left off. It never throws and never
 *   starts playback by itself: when the policy says no, it returns an empty result and the
 *   session is restored PAUSED instead.
 */
@UnstableApi
class DunlinSessionCallback(
    private val browseTree: BrowseTree,
    private val resume: ResumeController,
    private val scope: CoroutineScope,
    private val onRestorePaused: (ResumeSession?) -> Unit,
    /** Takes the policy's reason, so the notification says *why* rather than just "no". */
    private val onNothingToResume: (String) -> Unit,
    private val onAndroidAutoConnected: (Boolean) -> Unit,
    /** The same holder every phone screen's heart reads — the heart button toggles the
     * one favourite state the app has, not a second copy of it. */
    private val favorites: FavoriteHearts,
    private val log: CarLog = CarLog.None,
) : MediaLibraryService.MediaLibrarySession.Callback {

    override fun onConnect(
        session: MediaSession,
        controller: MediaSession.ControllerInfo,
    ): MediaSession.ConnectionResult {
        if (session.isAutoCompanionController(controller) || session.isAutomotiveController(controller)) {
            log.log("session: Android Auto connected (${controller.packageName})")
            onAndroidAutoConnected(true)
        } else {
            log.log("session: ${controller.packageName} connected")
        }
        val sessionCommands = MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS.buildUpon()
            .add(SessionCommand(FavoriteCommand.ACTION, Bundle.EMPTY))
            .build()
        return MediaSession.ConnectionResult.AcceptedResultBuilder(session)
            .setAvailableSessionCommands(sessionCommands)
            .setAvailablePlayerCommands(PlayerCommands.ALL)
            .build()
    }

    /**
     * The heart. [DunlinPlayer.currentTrack] and not a stored id: the same source the
     * button's own icon is drawn from ([MediaButtonPreferencesPublisher]), so a command
     * sent for the track the controller is looking at never lands on a different one. Does
     * nothing visible and logs on an unrecognised command or nothing to act on, rather than
     * showing the controller an error for a button it should not have been able to press.
     */
    override fun onCustomCommand(
        session: MediaSession,
        controller: MediaSession.ControllerInfo,
        customCommand: SessionCommand,
        args: Bundle,
    ): ListenableFuture<SessionResult> {
        if (customCommand.customAction != FavoriteCommand.ACTION) {
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_ERROR_NOT_SUPPORTED))
        }
        val track = (session.player as? DunlinPlayer)?.currentTrack
        if (track == null) {
            log.log("session: favorite toggle requested with nothing playing, ignored")
        } else {
            favorites.toggle(track)
        }
        return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
    }

    override fun onDisconnected(session: MediaSession, controller: MediaSession.ControllerInfo) {
        if (session.isAutoCompanionController(controller) || session.isAutomotiveController(controller)) {
            onAndroidAutoConnected(false)
        }
    }

    override fun onGetLibraryRoot(
        session: MediaLibraryService.MediaLibrarySession,
        browser: MediaSession.ControllerInfo,
        params: MediaLibraryService.LibraryParams?,
    ): ListenableFuture<LibraryResult<MediaItem>> {
        // Must return quickly: no backend call, no store read on this path.
        val recent = params?.isRecent == true
        val node = if (recent) MediaNode.Recent else MediaNode.Root
        log.log("session: ${browser.packageName} asked for the ${if (recent) "recent" else "browse"} root")
        return Futures.immediateFuture(
            LibraryResult.ofItem(
                MediaItems.folder(node, if (recent) "Recent" else "Dunlin"),
                MediaLibraryService.LibraryParams.Builder().setRecent(recent).build(),
            ),
        )
    }

    override fun onGetChildren(
        session: MediaLibraryService.MediaLibrarySession,
        browser: MediaSession.ControllerInfo,
        parentId: String,
        page: Int,
        pageSize: Int,
        params: MediaLibraryService.LibraryParams?,
    ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = future {
        val node = MediaIds.decode(parentId)
        if (node == null) {
            LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
        } else {
            val children = browseTree.children(node)
            LibraryResult.ofItemList(ImmutableList.copyOf(children), params)
        }
    }

    override fun onGetItem(
        session: MediaLibraryService.MediaLibrarySession,
        browser: MediaSession.ControllerInfo,
        mediaId: String,
    ): ListenableFuture<LibraryResult<MediaItem>> = future {
        val node = MediaIds.decode(mediaId)
        val item = node?.let { browseTree.item(it) }
        if (item == null) LibraryResult.ofError(SessionError.ERROR_BAD_VALUE) else LibraryResult.ofItem(item, null)
    }

    override fun onSearch(
        session: MediaLibraryService.MediaLibrarySession,
        browser: MediaSession.ControllerInfo,
        query: String,
        params: MediaLibraryService.LibraryParams?,
    ): ListenableFuture<LibraryResult<Void>> = future {
        val count = browseTree.search(query).size
        session.notifySearchResultChanged(browser, query, count, params)
        LibraryResult.ofVoid()
    }

    override fun onGetSearchResult(
        session: MediaLibraryService.MediaLibrarySession,
        browser: MediaSession.ControllerInfo,
        query: String,
        page: Int,
        pageSize: Int,
        params: MediaLibraryService.LibraryParams?,
    ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = future {
        LibraryResult.ofItemList(ImmutableList.copyOf(browseTree.search(query)), params)
    }

    /**
     * A controller may send items that carry only a media id (Android Auto does). Resolve
     * them through the browse tree so the player and the notification get real metadata.
     */
    override fun onAddMediaItems(
        mediaSession: MediaSession,
        controller: MediaSession.ControllerInfo,
        mediaItems: List<MediaItem>,
    ): ListenableFuture<List<MediaItem>> = future {
        mediaItems.map { item ->
            if (item.localConfiguration != null || item.mediaMetadata.title != null) {
                item
            } else {
                MediaIds.decode(item.mediaId)?.let { browseTree.item(it) } ?: item
            }
        }
    }

    override fun onPlaybackResumption(
        mediaSession: MediaSession,
        controller: MediaSession.ControllerInfo,
        isForPlayback: Boolean,
    ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> = future {
        val plan = resume.plan(controller.packageName, forPlayback = isForPlayback)
        when (val decision = plan.decision) {
            is ResumeDecision.Play -> {
                // The modes go on before Media3 prepares and starts the returned playlist.
                mediaSession.player.shuffleModeEnabled = TransportMapping.shuffleTo(plan.shuffle)
                mediaSession.player.repeatMode = TransportMapping.repeatTo(plan.repeat)
                MediaSession.MediaItemsWithStartPosition(
                    plan.tracks.map { MediaItems.resumeTrack(it, MediaIds.encode(MediaNode.Track(it.trackId, null))) },
                    plan.startIndex,
                    plan.positionMs,
                )
            }

            is ResumeDecision.RestorePaused -> {
                onRestorePaused(plan.stored)
                if (decision.target == null) onNothingToResume(decision.reason)
                // An empty result is the documented way to say "nothing to start".
                MediaSession.MediaItemsWithStartPosition(emptyList(), 0, 0)
            }

            is ResumeDecision.Nothing -> MediaSession.MediaItemsWithStartPosition(emptyList(), 0, 0)
        }
    }

    /**
     * Media3 wants a `ListenableFuture`; the backend is suspending. The future completes
     * as soon as the work does — which the docs ask for ("complete the ListenableFuture as
     * quickly as possible to keep startup latency low").
     */
    private fun <T> future(block: suspend () -> T): ListenableFuture<T> = scope.suspendFuture(block)
}
