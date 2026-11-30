package com.vanwaaij.dunlin.ui.nav

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.LibraryMusic
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.ui.graphics.vector.ImageVector

/**
 * The destinations that appear in the bottom bar (compact) and the navigation rail
 * (medium/expanded). Queue and Now Playing are not here: they are reached from the player,
 * like on the desktop.
 */
enum class TopLevelDestination(
    val route: String,
    val label: String,
    val icon: ImageVector,
) {
    Home(Routes.HOME, "Home", Icons.Filled.Home),
    Search(Routes.SEARCH, "Search", Icons.Filled.Search),
    Collection(Routes.COLLECTION, "Collection", Icons.Filled.LibraryMusic),
    History(Routes.HISTORY, "History", Icons.Filled.History),
    Settings(Routes.SETTINGS, "Settings", Icons.Filled.Settings),
}
