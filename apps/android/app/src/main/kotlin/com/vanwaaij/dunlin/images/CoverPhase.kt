package com.vanwaaij.dunlin.images

/**
 * Where one cover is, as far as the composable is concerned. Coil's own
 * `AsyncImagePainter.State` is mapped onto this in three lines inside `CoverArt`, so the
 * question "when is the gradient visible?" is answered by a pure function with a test
 * rather than by reading a composable.
 */
enum class CoverPhase {
    /** No URL, or one this app will not fetch. */
    None,

    /** A request is in flight. */
    Loading,

    /** The bitmap is on screen. */
    Shown,

    /** The request finished and there is no bitmap. */
    Failed,
}

object CoverPhases {

    /**
     * Whether the gradient-and-initial fallback is drawn under/instead of the image.
     *
     * It is drawn in every phase but [CoverPhase.Shown] — including while loading, which
     * is the whole reason there is no layout jump: the fallback fills the same box at the
     * same size from the first frame, and the image crossfades in on top of it.
     */
    fun showsFallback(phase: CoverPhase): Boolean = phase != CoverPhase.Shown

    /** Whether the initial letter is drawn. Never over a loaded image. */
    fun showsInitial(phase: CoverPhase, showInitial: Boolean): Boolean =
        showInitial && showsFallback(phase)
}
