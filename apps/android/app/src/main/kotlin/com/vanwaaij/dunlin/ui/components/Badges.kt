package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.LocalDesktopPalette

/**
 * The three pills, as the desktop draws them: **filled**, not outlined
 * (`crates/app-ui/src/components/badges.rs:16-58`). The desktop's `pill` is
 * `surface_active` behind `text_muted` text at `radius_small`, with `gap_small` of
 * horizontal padding, and the AI badge is the same pill in its own accent-tinted pair —
 * which is the point of it: it has to read as a different kind of label from the neutral
 * "E", not as a second copy of it.
 */

/** "AI": TIDAL tagged this recording as AI-generated (decision D4). */
@Composable
fun AiBadge(modifier: Modifier = Modifier) {
    val palette = LocalDesktopPalette.current
    Pill(
        text = "AI",
        background = palette.aiBadgeBg,
        foreground = palette.aiBadgeText,
        label = "AI-generated",
        modifier = modifier,
    )
}

/** "E", the explicit-content marker: the neutral pill. */
@Composable
fun ExplicitBadge(modifier: Modifier = Modifier) {
    NeutralPill(text = "E", label = "Explicit", modifier = modifier)
}

/**
 * The quality pill in a track row's fixed trailing column. The same neutral pill at every
 * tier, as on the desktop (`quality_badge`): the label says FLAC or HI-RES, and a second
 * colour saying the same thing would only compete with the AI badge beside it.
 */
@Composable
fun QualityPill(quality: Quality, modifier: Modifier = Modifier) {
    NeutralPill(
        text = quality.label,
        label = "Quality ${quality.label}",
        modifier = modifier,
    )
}

@Composable
private fun NeutralPill(text: String, label: String, modifier: Modifier = Modifier) {
    val palette = LocalDesktopPalette.current
    Pill(
        text = text,
        background = palette.surfaceActive,
        foreground = palette.textMuted,
        label = label,
        modifier = modifier,
    )
}

@Composable
private fun Pill(
    text: String,
    background: Color,
    foreground: Color,
    label: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = foreground,
        modifier = modifier
            .semantics { contentDescription = label }
            .background(background, RoundedCornerShape(Dimens.badgeCorner))
            // Horizontal is the desktop's `px(gap_small)`; vertical is this app's own,
            // because a 12 sp line box is tighter than the desktop's 16 px one.
            .padding(horizontal = Dimens.gapSmall, vertical = Dimens.gapTiny),
    )
}
