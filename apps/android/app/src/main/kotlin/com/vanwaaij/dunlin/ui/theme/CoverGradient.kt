package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color

/**
 * The cover placeholder, the desktop's own: a two-stop diagonal gradient whose two hues
 * come from a hash of the item's id, so the same album is the same colour every time and a
 * list of them is still told apart at a glance.
 *
 * A port of `gradient_cover` in `crates/app-ui/src/components/cover.rs:15-26`, arithmetic
 * for arithmetic — the same `acc * 31 + byte` fold over the seed's UTF-8 bytes in wrapping
 * 32-bit arithmetic, the same `% 360` and `/ 7 % 360` hues, the same saturation and
 * lightness pairs, the same 135° (top-left to bottom-right) direction.
 *
 * It is the one thing in this app that is deliberately *not* token-derived: the desktop's
 * placeholder is full-saturation colour, not a tint of the palette, and matching it means
 * matching that. The initial drawn on top is [coverInitial], the dark palette's `text` in
 * both themes, because the gradient underneath it is the same in both.
 */
fun coverGradient(seed: String): Brush {
    val (hueA, hueB) = coverHues(seed)
    return Brush.linearGradient(
        colors = listOf(Color.hsl(hueA, 0.55f, 0.38f), Color.hsl(hueB, 0.60f, 0.55f)),
        start = Offset.Zero,
        end = Offset.Infinite,
    )
}

/**
 * The two hues, in degrees, that [coverGradient] runs between. Split out from the `Brush`
 * because a `Brush` does not hand its colours back, and the arithmetic is the part of this
 * that has to match the desktop exactly — `CoverGradientTest` checks it against hues worked
 * out from the Rust by hand.
 */
internal fun coverHues(seed: String): Pair<Float, Float> {
    var hash = 0u
    for (byte in seed.toByteArray(Charsets.UTF_8)) {
        hash = hash * 31u + (byte.toInt() and 0xFF).toUInt()
    }
    return (hash % 360u).toFloat() to ((hash / 7u) % 360u).toFloat()
}

/**
 * The letter a placeholder carries while the art is still arriving. The desktop draws no
 * letter (its gradient stands alone, with a `♪` on `surface` only where it has no seed at
 * all), so this is a phone addition: in a list of forty rows, a letter is how you find the
 * one you were looking at. White-ish in both themes, since the gradient it sits on is.
 */
val coverInitial: Color = DesktopTokens.Dark.text
