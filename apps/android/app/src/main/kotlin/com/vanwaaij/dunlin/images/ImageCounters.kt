package com.vanwaaij.dunlin.images

import java.util.concurrent.atomic.AtomicLong

/**
 * How the cover loader is doing, as six numbers and one sentence. Shown by
 * Settings > Developer > Diagnostics and copied with it.
 *
 * Process-wide, like `audio/AudioSinkReport`, and for the same reason: the counting happens
 * inside one `ImageLoader`'s event listener, which no screen has a handle on, and the owner
 * reads the numbers after something went wrong rather than while watching a screen.
 *
 * `AtomicLong` rather than a lock: every one of these is incremented from Coil's own
 * threads while Diagnostics reads them from the main one, and an off-by-one in a counter is
 * not worth a lock on an image load.
 */
object ImageCounters {

    private val ok = AtomicLong()
    private val failed = AtomicLong()
    private val fromMemory = AtomicLong()
    private val fromDisk = AtomicLong()
    private val fromNetwork = AtomicLong()
    private val rejected = AtomicLong()

    @Volatile
    private var lastFailure: String? = null

    /** A load that produced a bitmap, and where it came from. */
    fun succeeded(source: ImageSourceKind) {
        ok.incrementAndGet()
        when (source) {
            ImageSourceKind.Memory -> fromMemory
            ImageSourceKind.Disk -> fromDisk
            ImageSourceKind.Network -> fromNetwork
        }.incrementAndGet()
    }

    /** A load that did not. [cause] is the full chain; see [ImageFailures.causeChain]. */
    fun failed(cause: String) {
        failed.incrementAndGet()
        lastFailure = cause
    }

    /** A URL the allow-list turned away before any request was made. */
    fun rejected(reason: String) {
        rejected.incrementAndGet()
        lastFailure = reason
    }

    /** One line for Diagnostics. Carries no URL, no title and no id — only counts. */
    fun describe(): String {
        val total = ok.get()
        if (total == 0L && failed.get() == 0L && rejected.get() == 0L) return "no covers loaded yet"
        return buildString {
            append("$total ok (${fromMemory.get()} memory, ${fromDisk.get()} disk, ")
            append("${fromNetwork.get()} network), ${failed.get()} failed")
            if (rejected.get() > 0) append(", ${rejected.get()} rejected by the allow-list")
            lastFailure?.let { append("; last: $it") }
        }
    }

    /** For tests: every counter back to zero. */
    fun reset() {
        ok.set(0)
        failed.set(0)
        fromMemory.set(0)
        fromDisk.set(0)
        fromNetwork.set(0)
        rejected.set(0)
        lastFailure = null
    }
}

/** Where a loaded bitmap came from, in the three terms a reader of Diagnostics needs. */
enum class ImageSourceKind { Memory, Disk, Network }
