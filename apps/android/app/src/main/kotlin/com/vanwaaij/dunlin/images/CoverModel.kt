package com.vanwaaij.dunlin.images

/**
 * What `CoverArt` hands to the image loader, decided *before* Compose is involved.
 *
 * [Placeholder] is the gradient-and-initial that every screen had before this phase: it is
 * the answer for no URL, a URL this app will not fetch, and a fetch that failed. One type
 * for all three, so there is one answer to "why is this cover grey" and
 * `CoverModelsTest` can enumerate it.
 */
sealed interface CoverModel {

    /** Hand [model] to Coil. For a real cover that is a sized https URL. */
    data class Load(val model: String) : CoverModel

    /** Draw the gradient. [reason] is null when there was simply no URL. */
    data class Placeholder(val reason: String?) : CoverModel
}

/** Turns a cover URL plus what the surface wants into a [CoverModel]. Pure. */
object CoverModels {

    /**
     * The model for [url] at [size] of [kind], with [initial] carried along for a fixture
     * URL so the fake backend's generated gradient keeps its letter.
     *
     * A fixture URL gets the initial appended as a fragment (`fixture://playlist/3#B`)
     * rather than passed beside the model, because the fragment is part of Coil's cache
     * key: two playlists with the same fixture id and different letters must not share one
     * cached bitmap, and nothing else in the pipeline has to learn a new parameter.
     */
    fun of(
        url: String?,
        initial: String,
        size: CoverSize,
        kind: CoverKind,
    ): CoverModel {
        if (url.isNullOrBlank()) return CoverModel.Placeholder(null)
        return when (val verdict = CoverHost.verdict(url)) {
            CoverHost.Verdict.Allowed -> CoverModel.Load(CoverUrls.sized(url, size, kind))
            CoverHost.Verdict.Fixture -> CoverModel.Load(withInitial(url, initial))
            is CoverHost.Verdict.Rejected -> CoverModel.Placeholder(verdict.reason)
        }
    }

    /** `fixture://playlist/3` + `"B"` -> `fixture://playlist/3#B`; no letter, no fragment. */
    fun withInitial(url: String, initial: String): String =
        if (initial.isEmpty()) url else "$url#$initial"

    /** The letter a title falls back to, the same rule the gradient placeholder uses. */
    fun initialOf(title: String): String = title.take(1).uppercase()
}
