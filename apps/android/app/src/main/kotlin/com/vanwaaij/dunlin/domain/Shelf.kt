package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/** A horizontal row on Home: a title and the albums in it. */
@Immutable
data class Shelf(
    val id: String,
    val title: String,
    val albums: List<Album>,
    /** True for shelves Dunlin recommends itself, which the AI filter empties (D4). */
    val isRecommendation: Boolean = false,
)

@Immutable
data class HomeFeed(
    val shelves: List<Shelf>,
)
