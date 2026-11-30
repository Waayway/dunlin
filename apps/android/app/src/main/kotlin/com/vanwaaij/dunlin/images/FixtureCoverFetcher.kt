package com.vanwaaij.dunlin.images

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import coil3.ImageLoader
import coil3.Uri
import coil3.asImage
import coil3.decode.DataSource
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import coil3.request.Options

/**
 * Draws the Kotlin fake backend's covers instead of fetching them.
 *
 * Registered on the one `ImageLoader`, so a `fixture://` URL from `FixtureCatalogue`
 * resolves to a generated gradient with the item's initial on it — the same picture the
 * placeholder drew before this phase — with no network, no disk cache entry and no failed
 * request in the counters. Without it the debug build would show a screen of failures
 * where it used to show a screen of gradients.
 *
 * The maths is in [FixtureCovers], which is JVM-tested; everything here is `Canvas`, which
 * is not.
 */
class FixtureCoverFetcher(private val url: String) : Fetcher {

    override suspend fun fetch(): FetchResult {
        val (top, bottom) = FixtureCovers.gradient(FixtureCovers.seedOf(url))
        val side = FixtureCovers.TILE_PX
        val bitmap = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawRect(
            0f,
            0f,
            side.toFloat(),
            side.toFloat(),
            Paint().apply {
                shader = LinearGradient(
                    0f,
                    0f,
                    side.toFloat(),
                    side.toFloat(),
                    top,
                    bottom,
                    Shader.TileMode.CLAMP,
                )
            },
        )
        FixtureCovers.initialIn(url).takeIf { it.isNotEmpty() }?.let { initial ->
            val paint = Paint().apply {
                color = LETTER_COLOUR
                textSize = side * LETTER_FRACTION
                textAlign = Paint.Align.CENTER
                isAntiAlias = true
            }
            // Centred on the glyph's own box, not on the baseline, so the letter sits in
            // the middle of the tile the way the placeholder's Text does.
            val middle = side / 2f - (paint.descent() + paint.ascent()) / 2f
            canvas.drawText(initial, side / 2f, middle, paint)
        }
        return ImageFetchResult(
            image = bitmap.asImage(),
            isSampled = false,
            dataSource = DataSource.MEMORY,
        )
    }

    /** Claims every `fixture://` URI and nothing else. */
    class Factory : Fetcher.Factory<Uri> {
        override fun create(data: Uri, options: Options, imageLoader: ImageLoader): Fetcher? {
            val url = data.toString()
            return if (FixtureCovers.handles(url)) FixtureCoverFetcher(url) else null
        }
    }

    private companion object {
        /** A light grey, the nearest fixed equivalent of the placeholder's onSurfaceVariant. */
        const val LETTER_COLOUR = 0xFFBDBDBD.toInt()
        const val LETTER_FRACTION = 0.42f
    }
}
