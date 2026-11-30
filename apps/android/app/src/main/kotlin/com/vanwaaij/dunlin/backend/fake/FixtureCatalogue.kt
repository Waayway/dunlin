package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.domain.Album
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.Artist
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import kotlin.random.Random

/**
 * The invented catalogue the fake backend serves. Every artist, album and title here is
 * made up: no real artist, no real TIDAL content, no cover URLs that resolve (covers are
 * drawn as placeholders).
 *
 * Built from a seed, so two runs with the same seed give byte-identical data; that is what
 * makes the ViewModel tests and the owner's manual walkthrough repeatable.
 */
class FixtureCatalogue(seed: Long) {

    private val random = Random(seed)

    val artists: List<Artist> = ARTIST_NAMES.mapIndexed { index, name ->
        Artist(
            id = ArtistId("ar${index + 1}"),
            name = name,
            followers = 1_000 + random.nextInt(900_000),
        )
    }

    val albums: List<Album>
    val tracksByAlbum: LinkedHashMap<String, List<Track>>

    init {
        val builtAlbums = mutableListOf<Album>()
        val byAlbum = LinkedHashMap<String, List<Track>>()
        var trackCounter = 0
        ALBUM_TITLES.forEachIndexed { index, title ->
            val artist = artists[index % artists.size]
            val albumId = AlbumId("al${index + 1}")
            val quality = QUALITIES[index % QUALITIES.size]
            val year = 2014 + (index % 12)
            val trackTitles = TRACK_TITLE_POOL
                .drop((index * 3) % (TRACK_TITLE_POOL.size - 8))
                .take(6 + index % 4)
            val tracks = trackTitles.mapIndexed { position, trackTitle ->
                trackCounter += 1
                // Every third album carries one AI-tagged track, and "Synthetic Dawn" is
                // all-AI: that album is what makes the D4 filter visible on Home.
                val ai = title == AI_ALBUM_TITLE || (index % 3 == 0 && position == 1)
                Track(
                    id = TrackId("t$trackCounter"),
                    title = trackTitle,
                    artistName = artist.name,
                    artistId = artist.id,
                    albumTitle = title,
                    albumId = albumId,
                    durationMs = (138_000 + random.nextInt(180) * 1_000).toLong(),
                    quality = quality,
                    trackNumber = position + 1,
                    popularity = random.nextInt(100),
                    isExplicit = index % 5 == 2 && position % 3 == 0,
                    isAiGenerated = ai,
                    isFavorite = position == 0 && index % 2 == 0,
                    releaseEpochDay = (year - 1970) * 365L,
                    addedAtEpochDay = null,
                )
            }
            builtAlbums += Album(
                id = albumId,
                title = title,
                artistName = artist.name,
                artistId = artist.id,
                year = year,
                trackCount = tracks.size,
                quality = quality,
                isExplicit = tracks.any { it.isExplicit },
            )
            byAlbum[albumId.value] = tracks
        }
        albums = builtAlbums
        tracksByAlbum = byAlbum
    }

    val allTracks: List<Track> = tracksByAlbum.values.flatten()

    val playlists: List<Playlist> = PLAYLIST_TITLES.mapIndexed { index, title ->
        val tracks = playlistTracks(index)
        Playlist(
            id = PlaylistId("pl${index + 1}"),
            title = title,
            creatorName = if (index == 0) "You" else "Dunlin",
            trackCount = tracks.size,
            durationMs = tracks.sumOf { it.durationMs },
            // No cover on the second playlist on purpose: it exercises the 2x2 mosaic.
            coverUrl = if (index == 1) null else "fixture://playlist/${index + 1}",
            mosaicCoverUrls = tracks.take(4).map { "fixture://album/${it.albumId.value}" },
        )
    }

    /**
     * A playlist is a cross-section of the catalogue with an "added" date, so the
     * "Date added" sort key has something to sort by. 60 tracks, enough that the
     * LazyColumn really is virtualising.
     */
    fun playlistTracks(index: Int): List<Track> {
        val rotated = allTracks.drop(index * 7) + allTracks.take(index * 7)
        return rotated.take(60).mapIndexed { position, track ->
            track.copy(addedAtEpochDay = 20_000L + ((position * 13 + index * 5) % 400))
        }
    }

    fun history(): List<HistoryEntry> = allTracks
        .filterNot { it.isAiGenerated }
        .take(24)
        .mapIndexed { index, track ->
            HistoryEntry(track = track, playedAtEpochSecond = 1_764_000_000L - index * 1_800L)
        }

    fun topTracksOf(artistId: ArtistId): List<Track> =
        allTracks.filter { it.artistId == artistId }.sortedByDescending { it.popularity }.take(10)

    fun albumsOf(artistId: ArtistId): List<Album> = albums.filter { it.artistId == artistId }

    private companion object {
        const val AI_ALBUM_TITLE = "Synthetic Dawn"

        val ARTIST_NAMES = listOf(
            "Harbour Lanterns",
            "Maas Veldt",
            "Polder Quartet",
            "Nika Solberg",
            "The Wadden Tide",
            "Oost Signal",
            "Juniper Mast",
            "Calder & Finch",
        )

        val ALBUM_TITLES = listOf(
            "Low Water",
            "Saltmarsh",
            "Synthetic Dawn",
            "Nightferry",
            "Dune Grass",
            "Sixteen Winters",
            "Beacon Hours",
            "Mudflat Songs",
            "Second Harbour",
            "Quiet Machines",
            "Northerly",
            "Ebb",
        )

        val TRACK_TITLE_POOL = listOf(
            "Shoreline Static",
            "Pale Morning",
            "Wader",
            "Half a Tide",
            "Glass Harbour",
            "Breakwater",
            "Sand Eel",
            "Winter Plumage",
            "Longshore Drift",
            "Spindrift",
            "Dyke Road",
            "Ferry Lights",
            "Estuary",
            "Slack Water",
            "Oystercatcher",
            "Bar and Channel",
            "Neap",
            "Spring Tide",
        )

        val PLAYLIST_TITLES = listOf(
            "Late Shift",
            "No Cover Art",
            "Long Drive North",
        )

        val QUALITIES = listOf(Quality.Lossless, Quality.HiRes, Quality.High, Quality.Lossless)
    }
}
