package com.vanwaaij.dunlin.images

import android.util.Log
import coil3.EventListener
import coil3.decode.DataSource
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.SuccessResult

/**
 * The one place a cover load is counted and a failure is written down.
 *
 * On the loader rather than on the composable, so that *every* request is counted —
 * including the notification's bitmap loader, which has no composable at all — and so the
 * counters cannot drift from what the pipeline actually did.
 *
 * A failure is logged with its whole cause chain ([ImageFailures]) under the tag
 * [IMAGE_TAG]: the top exception of a refused cover is almost always `IOException` and the
 * answer is two causes down.
 */
class CoverEventListener : EventListener() {

    override fun onSuccess(request: ImageRequest, result: SuccessResult) {
        ImageCounters.succeeded(kindOf(result.dataSource))
    }

    override fun onError(request: ImageRequest, result: ErrorResult) {
        val cause = ImageFailures.causeChain(result.throwable)
        ImageCounters.failed(cause)
        Log.w(IMAGE_TAG, "cover failed: ${request.data} <- $cause")
    }

    private fun kindOf(source: DataSource): ImageSourceKind = when (source) {
        DataSource.MEMORY, DataSource.MEMORY_CACHE -> ImageSourceKind.Memory
        DataSource.DISK -> ImageSourceKind.Disk
        DataSource.NETWORK -> ImageSourceKind.Network
    }

    companion object {
        /** The logcat tag for everything about images; see the README's logcat line. */
        const val IMAGE_TAG: String = "DunlinImage"
    }
}
