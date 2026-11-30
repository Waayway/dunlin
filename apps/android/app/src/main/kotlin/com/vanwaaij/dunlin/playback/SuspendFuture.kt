package com.vanwaaij.dunlin.playback

import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.MoreExecutors
import com.google.common.util.concurrent.SettableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * The bridge from a suspending function to the `ListenableFuture` every Media3 callback
 * returns. Hand-written rather than pulling in `kotlinx-coroutines-guava`: it is nine
 * lines, and a dependency whose only use is this function is a dependency to keep updated
 * forever.
 *
 * A failure completes the future exceptionally (Media3 turns that into a session error
 * rather than a crash), and cancelling the future cancels the coroutine, so a controller
 * that disconnects mid-request does not leave work running.
 */
internal fun <T> CoroutineScope.suspendFuture(block: suspend () -> T): ListenableFuture<T> {
    val future = SettableFuture.create<T>()
    val job = launch {
        try {
            future.set(block())
        } catch (e: Exception) {
            future.setException(e)
        }
    }
    future.addListener(
        { if (future.isCancelled) job.cancel() },
        MoreExecutors.directExecutor(),
    )
    return future
}
