use app_core::{
    AlbumId, ArtistId, ImageId, Play, RecentPlays, RecordedPlay, TopArtist, TopPeriod, TopTrack,
    TrackDuration, TrackId,
};
use rusqlite::{Connection, Row, params};

use crate::context_column::{from_columns, to_columns};
use crate::qualities::{from_column as from_quality_column, to_column as to_quality_column};

/// The columns a `RecordedPlay` is built from, in the order [`read_play`] expects them.
const PLAY_COLUMNS: &str = "id, track_id, title, artist_id, artist_name, album_id, album_title, \
                            cover_id, duration_secs, quality, played_at, listened_secs, \
                            context_type, context_id";

pub fn insert(connection: &Connection, play: &Play) -> rusqlite::Result<()> {
    let (context_type, context_id) = to_columns(&play.context);
    connection.execute(
        "INSERT INTO plays (track_id, title, artist_id, artist_name, album_id, album_title,
                            cover_id, duration_secs, quality, played_at, listened_secs,
                            context_type, context_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            play.track.as_str(),
            play.title,
            play.artist_id.as_str(),
            play.artist_name,
            play.album_id.as_str(),
            play.album_title,
            play.cover.as_ref().map(ImageId::as_str),
            play.duration.as_secs() as i64,
            to_quality_column(play.quality),
            play.played_at as i64,
            play.listened_secs as i64,
            context_type,
            context_id,
        ],
    )?;
    Ok(())
}

/// Newest first, `id` breaking a tie so two plays recorded in the same second keep a
/// stable order across pages (without it, paging could show or skip a row).
pub fn recent(connection: &Connection, query: &RecentPlays) -> rusqlite::Result<Vec<RecordedPlay>> {
    let pattern = like_pattern(&query.filter);
    let mut statement = connection.prepare(&format!(
        "SELECT {PLAY_COLUMNS} FROM plays
         WHERE lower(title) LIKE ?1 ESCAPE '\\'
            OR lower(artist_name) LIKE ?1 ESCAPE '\\'
            OR lower(album_title) LIKE ?1 ESCAPE '\\'
         ORDER BY played_at DESC, id DESC
         LIMIT ?2 OFFSET ?3"
    ))?;
    let rows = statement.query_map(
        params![pattern, query.limit as i64, query.offset as i64],
        read_play,
    )?;
    rows.collect()
}

/// The upper bound as SQL sees it: an open-ended period becomes "before the end of
/// time", so both queries can use one half-open `>= ?1 AND < ?2` and neither needs a
/// second prepared statement.
fn bounds(period: TopPeriod) -> (i64, i64) {
    (
        period.since_unix as i64,
        period
            .until_unix
            .map_or(i64::MAX, |until| until.min(i64::MAX as u64) as i64),
    )
}

pub fn top_tracks(
    connection: &Connection,
    period: TopPeriod,
    limit: u32,
) -> rusqlite::Result<Vec<TopTrack>> {
    let (since, until) = bounds(period);
    let mut statement = connection.prepare(
        "SELECT track_id, title, artist_id, artist_name, album_id, album_title, cover_id,
                COUNT(*) AS plays, MAX(played_at) AS last_played
         FROM plays
         WHERE played_at >= ?1 AND played_at < ?2
         GROUP BY track_id
         ORDER BY plays DESC, last_played DESC
         LIMIT ?3",
    )?;
    let rows = statement.query_map(params![since, until, limit as i64], |row| {
        Ok(TopTrack {
            track: TrackId::new(row.get::<_, String>(0)?),
            title: row.get(1)?,
            artist_id: ArtistId::new(row.get::<_, String>(2)?),
            artist_name: row.get(3)?,
            album_id: AlbumId::new(row.get::<_, String>(4)?),
            album_title: row.get(5)?,
            cover: row.get::<_, Option<String>>(6)?.map(ImageId::new),
            plays: row.get::<_, i64>(7)?.max(0) as u32,
        })
    })?;
    rows.collect()
}

pub fn top_artists(
    connection: &Connection,
    period: TopPeriod,
    limit: u32,
) -> rusqlite::Result<Vec<TopArtist>> {
    let (since, until) = bounds(period);
    let mut statement = connection.prepare(
        "SELECT artist_id, artist_name, COUNT(*) AS plays, MAX(played_at) AS last_played
         FROM plays
         WHERE played_at >= ?1 AND played_at < ?2
         GROUP BY artist_id
         ORDER BY plays DESC, last_played DESC
         LIMIT ?3",
    )?;
    let rows = statement.query_map(params![since, until, limit as i64], |row| {
        Ok(TopArtist {
            artist: ArtistId::new(row.get::<_, String>(0)?),
            name: row.get(1)?,
            plays: row.get::<_, i64>(2)?.max(0) as u32,
        })
    })?;
    rows.collect()
}

pub fn delete(connection: &Connection, id: i64) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM plays WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn clear(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM plays", [])?;
    Ok(())
}

/// A case-insensitive `LIKE` pattern. An empty filter becomes `%%`, which matches every
/// row — all three searched columns are `NOT NULL`, so there is no "but NULL never
/// matches LIKE" hole to fall through. `\` escapes the SQL wildcards so a filter
/// containing `%` or `_` searches for those characters instead of matching anything.
fn like_pattern(filter: &str) -> String {
    let escaped = filter
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn read_play(row: &Row<'_>) -> rusqlite::Result<RecordedPlay> {
    Ok(RecordedPlay {
        id: row.get(0)?,
        play: Play {
            track: TrackId::new(row.get::<_, String>(1)?),
            title: row.get(2)?,
            artist_id: ArtistId::new(row.get::<_, String>(3)?),
            artist_name: row.get(4)?,
            album_id: AlbumId::new(row.get::<_, String>(5)?),
            album_title: row.get(6)?,
            cover: row.get::<_, Option<String>>(7)?.map(ImageId::new),
            duration: TrackDuration::from_secs(row.get::<_, i64>(8)?.max(0) as u64),
            quality: from_quality_column(&row.get::<_, String>(9)?),
            played_at: row.get::<_, i64>(10)?.max(0) as u64,
            listened_secs: row.get::<_, i64>(11)?.max(0) as u64,
            context: from_columns(row.get(12)?, row.get(13)?),
        },
    })
}
