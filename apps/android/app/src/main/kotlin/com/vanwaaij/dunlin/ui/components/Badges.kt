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
import com.vanwaaij.dunlin.ui.theme.LocalDesktopPalette

/** "AI": TIDAL tagged this recording as AI-generated (decision D4). */
@Composable
fun AiBadge(modifier: Modifier = Modifier) {
    OutlineBadge(
        text = "AI",
        color = LocalDesktopPalette.current.aiBadgeText,
        label = "AI-generated",
        modifier = modifier,
    )
}

/** "E", the explicit-content marker. */
@Composable
fun ExplicitBadge(modifier: Modifier = Modifier) {
    OutlineBadge(
        text = "E",
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        label = "Explicit",
        modifier = modifier,
    )
}

/** The quality pill in a track row's fixed trailing column. */
@Composable
fun QualityPill(quality: Quality, modifier: Modifier = Modifier) {
    OutlineBadge(
        text = quality.label,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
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
