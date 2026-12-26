package com.vanwaaij.dunlin.domain

/**
 * A `LazyColumn`/`LazyVerticalGrid` item key for a track row that stays unique even when
 * the same track appears twice in one list -- a playlist that repeats a song, or history
 * (D-7). The id alone gives Compose two equal keys, which it throws on.
 */
fun trackListKey(index: Int, track: Track): String = "$index-${track.id.value}"
