package com.vanwaaij.dunlin.domain

/** The sort keys the desktop sort menu offers (phase 7b), in the same order. */
enum class SortKey(val label: String) {
    PlaylistOrder("Playlist order"),

    /** History's own default (D-8): the core's own newest-first order. */
    RecentlyPlayed("Recently played"),
    Title("Title"),
    Artist("Artist"),
    Album("Album"),
    Duration("Duration"),
    DateAdded("Date added"),
    ReleaseDate("Release date"),
    Popularity("Popularity"),
}

enum class SortDirection { Ascending, Descending }

/** A sort choice, remembered per list like the desktop does. */
data class SortOrder(
    val key: SortKey = SortKey.PlaylistOrder,
    val direction: SortDirection = SortDirection.Ascending,
)
