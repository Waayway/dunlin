package com.vanwaaij.dunlin.images

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.media3.common.util.BitmapLoader
import androidx.media3.common.util.UnstableApi
import coil3.ImageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.toBitmap
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * The artwork the notification, the lock screen and Android Auto show, loaded through the
 * app's one Coil `ImageLoader`.
 *
 * Media3 would otherwise use its own `DataSourceBitmapLoader`, which works — it is on the
 * runtime classpath via `media3-datasource` — but would be a *second* cache: the same
 * cover fetched twice and stored twice, once by the screen and once by the notification.
 * One loader means the notification's bitmap is usually already in memory from the mini
 * player, which is also why it appears instantly rather than a second after the track
 * changes.
 *
 * Never on the main thread: every method hands the work to [scope] (the service's scope,
 * `Dispatchers.Main.immediate`) and the loading itself happens on Coil's own dispatchers.
 * A failure completes the future with the exception, which is what Media3 expects and what
 * makes it fall back to [placeholder].
 *
 * `BitmapLoader` is an `@UnstableApi` Media3 interface; so is the one use of it.
 */
@UnstableApi
class CoilBitmapLoader(
    private val loader: ImageLoader,
    private val scope: CoroutineScope,
    private val context: android.content.Context,
    /** Drawn when a track has no artwork at all; null means "let Media3 show nothing". */
    private val placeholder: () -> Bitmap? = { null },
) : BitmapLoader {

    override fun supportsMimeType(mimeType: String): Boolean = mimeType.startsWith("image/")

    /** Embedded artwork (a tag in a file). Coil is not involved; this is a plain decode. */
    override fun decodeBitmap(data: ByteArray): ListenableFuture<Bitmap> = future {
        BitmapFactory.decodeByteArray(data, 0, data.size)
            ?: error("the embedded artwork could not be decoded (${data.size} bytes)")
    }

    override fun loadBitmap(uri: Uri): ListenableFuture<Bitmap> = future {
        // Sized here and not by the caller: `MediaItems` carries the core's 640 px URL,
        // which is the size a notification and a car screen want, and asking for a
        // different one per surface would mean a second cache entry per cover.
        val model = CoverUrls.sized(uri.toString(), CoverSize.Header, CoverKind.Standard)
        when (val result = loader.execute(ImageRequest.Builder(context).data(model).build())) {
            is SuccessResult -> result.image.toBitmap()
            else -> placeholder() ?: error("no artwork for $uri")
        }
    }

    /**
     * A `SettableFuture` driven by a coroutine, which is the one place these two worlds
     * meet. Cancelling the future cancels the job, so a track change while a cover is in
     * flight does not leave a request running for a notification nobody will see.
     */
    private fun future(block: suspend () -> Bitmap): ListenableFuture<Bitmap> {
        val future = SettableFuture.create<Bitmap>()
        val job: Job = scope.launch {
            try {
                future.set(block())
            } catch (error: Throwable) {
                ImageCounters.failed(ImageFailures.causeChain(error))
                future.setException(error)
            }
        }
        future.addListener({ if (future.isCancelled) job.cancel() }, Runnable::run)
        return future
    }
}
