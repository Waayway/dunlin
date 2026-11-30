package com.vanwaaij.dunlin.images

import android.content.Context
import android.util.Log
import coil3.ImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.crossfade
import com.vanwaaij.dunlin.ui.motion.Motion
import java.io.File
import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okio.Path.Companion.toOkioPath

/**
 * Builds the app's one and only cover `ImageLoader`.
 *
 * Every number here is a decision, so they are all in one file:
 *
 * - **Memory cache: [MEMORY_FRACTION] of the app's heap.** Covers are what a scrolling list
 *   needs instantly, and a phone gives a 32-bit app ~96–256 MB; 15% is a few dozen 320 px
 *   covers, which is more than one screen and less than a share of the heap the Rust core
 *   and Compose both need.
 * - **Disk cache: `cacheDir/covers`, [DISK_CACHE_BYTES].** Decision D2 allows cover art and
 *   metadata on disk and allows *no* audio there. `cacheDir` and not `filesDir` because the
 *   system may delete it under pressure and nothing here is precious. The directory is
 *   `covers`, beside the Rust core's own `images` directory (`app_images::real_loader_in`)
 *   rather than inside it: two LRUs with two eviction policies over one directory would
 *   each delete the other's files.
 * - **Timeouts.** [CONNECT_TIMEOUT_S] to connect and [READ_TIMEOUT_S] to read, which are
 *   short: a cover that has not arrived in a few seconds is a cover the user has already
 *   scrolled past, and the fallback gradient is already on screen. `app-images` uses one
 *   8 s total timeout for the same reason.
 * - **One client.** Coil gets its own `OkHttpClient` (and therefore its own connection pool
 *   and its own dispatcher) rather than sharing the Rust core's `reqwest`, which lives on
 *   the other side of the FFI and cannot be shared. [CoverHostInterceptor] is on it, so
 *   nothing leaves this client for a host the allow-list does not name.
 * - **Crossfade [Motion.CROSSFADE_MS].** A named spec in `ui/motion/Motion.kt`, like every
 *   other duration in the app.
 *
 * Cancelling a request when a row scrolls away is Coil's own behaviour, not ours: the
 * `AsyncImage` painter is disposed with the composable and disposes its request.
 */
object CoverLoaders {

    /** Of the app's available heap. See the class comment. */
    const val MEMORY_FRACTION: Double = 0.15

    /** 128 MB, the brief's budget: a few hundred covers at 320–640 px. */
    const val DISK_CACHE_BYTES: Long = 128L * 1024 * 1024

    /** Where the covers go, under `Context.getCacheDir()`. */
    const val CACHE_DIR_NAME: String = "covers"

    const val CONNECT_TIMEOUT_S: Long = 6
    const val READ_TIMEOUT_S: Long = 8

    /**
     * The loader for a running app. Nothing in here touches the disk: Coil's `memoryCache`
     * and `diskCache` take initialisers and run them on first use, off the main thread,
     * which is what keeps `AppContainer`'s construction free of I/O.
     */
    fun build(context: Context): ImageLoader = ImageLoader.Builder(context)
        .memoryCache {
            MemoryCache.Builder().maxSizePercent(context, MEMORY_FRACTION).build()
        }
        .diskCache {
            DiskCache.Builder()
                .directory(File(context.cacheDir, CACHE_DIR_NAME).toOkioPath())
                .maxSizeBytes(DISK_CACHE_BYTES)
                .build()
        }
        .components {
            add(FixtureCoverFetcher.Factory())
            add(OkHttpNetworkFetcherFactory(callFactory = { client() }))
        }
        .crossfade(Motion.CROSSFADE_MS)
        .eventListener(CoverEventListener())
        .build()
        .also {
            Log.i(
                CoverEventListener.IMAGE_TAG,
                "cover loader: ${(MEMORY_FRACTION * 100).toInt()}% of heap in memory, " +
                    "${DISK_CACHE_BYTES / (1024 * 1024)} MB in $CACHE_DIR_NAME, " +
                    "https://${CoverHost.ALLOWED_HOST} only",
            )
        }

    /**
     * Coil's HTTP client. Built lazily by the fetcher factory, so no socket machinery is
     * created for a process that never shows a cover (Android Auto starting the service).
     */
    private fun client(): OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(CONNECT_TIMEOUT_S, TimeUnit.SECONDS)
        .readTimeout(READ_TIMEOUT_S, TimeUnit.SECONDS)
        .addInterceptor(CoverHostInterceptor())
        .build()
}
