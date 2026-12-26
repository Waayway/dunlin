package com.vanwaaij.dunlin.ui

import com.vanwaaij.dunlin.ui.nav.Routes
import org.junit.Assert.assertEquals
import org.junit.Test

/** D-24: every drill-down needs a real title, not the app's own name. */
class DunlinAppTitleTest {

    @Test
    fun `equalizer and car settings have their own titles, not the app's name`() {
        assertEquals("Equalizer", titleFor(Routes.EQUALIZER))
        assertEquals("Android Auto and car", titleFor(Routes.CAR_SETTINGS))
    }

    @Test
    fun `album, artist and playlist keep their section title`() {
        assertEquals("Album", titleFor(Routes.album("a1")))
        assertEquals("Artist", titleFor(Routes.artist("ar1")))
        assertEquals("Playlist", titleFor(Routes.playlist("p1")))
    }

    @Test
    fun `every top-level destination is titled by its own label`() {
        assertEquals("Home", titleFor(Routes.HOME))
        assertEquals("History", titleFor(Routes.HISTORY))
    }
}
