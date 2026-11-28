use rusqlite::Connection;

/// Creates the `plays` table and its indexes if they are not there yet.
///
/// One statement set, run on every open, rather than a version-stamped migration chain:
/// there is exactly one schema so far, and `IF NOT EXISTS` is the whole of what a
/// migration would do. The moment a column has to change, this is where the `user_version`
/// check goes.
///
/// `context_type`/`context_id` keep [`app_core::PlayContext`] as the two columns TIDAL's
/// own model already splits it into (see `PlayContext::source_type`/`source_id`), plus
/// the two non-container kinds (`SEARCH`, `FAVORITES`) which have no id — so a row is
/// readable in a SQL client without a decoder.
pub fn create(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS plays (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id      TEXT    NOT NULL,
            title         TEXT    NOT NULL,
            artist_id     TEXT    NOT NULL,
            artist_name   TEXT    NOT NULL,
            album_id      TEXT    NOT NULL,
            album_title   TEXT    NOT NULL,
            cover_id      TEXT,
            duration_secs INTEGER NOT NULL,
            quality       TEXT    NOT NULL,
            played_at     INTEGER NOT NULL,
            listened_secs INTEGER NOT NULL,
            context_type  TEXT,
            context_id    TEXT
         );
         CREATE INDEX IF NOT EXISTS plays_played_at ON plays (played_at DESC);
         CREATE INDEX IF NOT EXISTS plays_track ON plays (track_id);
         CREATE INDEX IF NOT EXISTS plays_artist ON plays (artist_id);",
    )
}
