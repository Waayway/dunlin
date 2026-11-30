package com.vanwaaij.dunlin.domain

/**
 * TIDAL ids are numeric for tracks/albums/artists and a uuid for playlists. The Rust core
 * carries them as strings, so the Android domain does too: no parsing, no loss.
 */
@JvmInline
value class TrackId(val value: String)

@JvmInline
value class AlbumId(val value: String)

@JvmInline
value class ArtistId(val value: String)

@JvmInline
value class PlaylistId(val value: String)
