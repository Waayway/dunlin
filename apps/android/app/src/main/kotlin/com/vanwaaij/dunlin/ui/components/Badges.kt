package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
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
import com.vanwaaij.dunlin.ui.theme.LocalDunlinColors

/** "AI": TIDAL tagged this recording as AI-generated (decision D4). */
@Composable
fun AiBadge(modifier: Modifier = Modifier) {
    OutlineBadge(
        text = "AI",
        color = LocalDunlinColors.current.aiBadge,
        label = "AI-generated",
        modifier = modifier,
    )
}

/** "E", the explicit-content marker. */
@Composable
fun ExplicitBadge(modifier: Modifier = Modifier) {
    OutlineBadge(
        text = "E",
        color = LocalDunlinColors.current.explicitBadge,
        label = "Explicit",
        modifier = modifier,
    )
}

/**
 * The quality pill in a track row's fixed trailing column. Lossless and hi-res are tinted;
 * the lower tiers stay muted so a list of mixed quality reads at a glance.
 */
@Composable
fun QualityPill(quality: Quality, modifier: Modifier = Modifier) {
    OutlineBadge(
        text = quality.label,
        color = if (quality.isHiFi) {
            LocalDunlinColors.current.qualityHiRes
        } else {
            MaterialTheme.colorScheme.onSurfaceVariant
        },
        label = "Quality ${quality.label}",
        modifier = modifier,
    )
}

@Composable
private fun OutlineBadge(
    text: String,
    color: Color,
    label: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = color,
        modifier = modifier
            .semantics { contentDescription = label }
            .border(BorderStroke(Dimens.hairline, color), RoundedCornerShape(Dimens.badgeCorner))
            .padding(horizontal = Dimens.gapTiny, vertical = Dimens.hairline),
    )
}
