use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use app_core::{
    BoxFuture, CoreError, Play, PlayHistory, RecentPlays, RecordedPlay, TopArtist, TopPeriod,
    TopTrack,
};
use rusqlite::Connection;

use crate::error::HistoryError;
use crate::{queries, schema};

/// The local play history, in a SQLite file under the app's data directory.
///
/// One connection behind a `Mutex`: every query is a handful of rows out of a table that
/// grows by one row per listened track, so there is nothing a pool would buy. The
/// `PlayHistory` methods are async to match the other services (and so the UI can load
/// from them through the same `Loadable` path), but the work itself is synchronous — it
/// runs wherever the caller's `BackgroundRuntime` puts it, never on gpui's thread.
pub struct SqliteHistory {
    connection: Mutex<Connection>,
}

impl SqliteHistory {
    /// Opens (creating if needed) the history at `path`.
    pub fn open(path: &Path) -> Result<Self, HistoryError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| HistoryError::NoDataDir)?;
        }
        Self::from_connection(Connection::open(path)?)
    }

    /// A history that exists only for this process — what `--fake` mode and the tests
    /// use, so neither touches the user's real one or the disk at all.
    pub fn in_memory() -> Result<Self, HistoryError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    /// `<data dir>/dunlin/history.sqlite3`, the same per-user data directory the cover
    /// cache and the scrobble queues already live in.
    pub fn in_app_data_dir(
        qualifier: &str,
        organization: &str,
        application: &str,
    ) -> Result<Self, HistoryError> {
        let dirs = directories::ProjectDirs::from(qualifier, organization, application)
            .ok_or(HistoryError::NoDataDir)?;
        Self::in_dir(dirs.data_dir())
    }

    /// `<dir>/history.sqlite3`, in a directory the caller already knows.
    ///
    /// What a phone uses: `directories::ProjectDirs` has no Android implementation worth
    /// having (there is no `XDG_DATA_HOME` and the path it would guess is outside the app
    /// sandbox), so Android passes `Context.getFilesDir()` straight in. The file name
    /// stays here rather than at the call site, so both platforms keep the same database
    /// name and `open` stays the "I know the exact path" escape hatch.
    ///
    /// SQLite also writes `history.sqlite3-wal` and `-shm` beside it (WAL is switched on
    /// in `from_connection`), so this wants a directory the app owns — on Android
    /// `filesDir`, never `cacheDir`, which the system may delete under memory pressure
    /// mid-write.
    pub fn in_dir(dir: &Path) -> Result<Self, HistoryError> {
        Self::open(&PathBuf::from(dir).join("history.sqlite3"))
    }

    fn from_connection(connection: Connection) -> Result<Self, HistoryError> {
        // WAL so a read never blocks the recorder's write, and vice versa. An in-memory
        // database has no journal to switch, which `pragma_update` reports as an error on
        // some builds — it is nothing to fail an open over either way.
        if let Err(err) = connection.pragma_update(None, "journal_mode", "WAL") {
            tracing::debug!(error = %err, "could not switch the play history to WAL");
        }
        schema::create(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        match self.connection.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Synchronous access for callers that are already off the UI thread — the recorder
    /// thread, and the fake-mode seeding.
    pub fn record_now(&self, play: &Play) -> Result<(), HistoryError> {
        queries::insert(&self.lock(), play).map_err(HistoryError::from)
    }
}

/// Every method is the synchronous query wrapped in a ready future: there is no await
/// point inside, so nothing is gained by making the SQL itself async, and the caller's
/// `BackgroundRuntime` already decides which thread this runs on.
impl PlayHistory for SqliteHistory {
    fn record(&self, play: Play) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.record_now(&play).map_err(CoreError::from) })
    }

    fn recent(&self, query: RecentPlays) -> BoxFuture<'_, Result<Vec<RecordedPlay>, CoreError>> {
        Box::pin(async move {
            queries::recent(&self.lock(), &query)
                .map_err(HistoryError::from)
                .map_err(CoreError::from)
        })
    }

    fn top_tracks(
        &self,
        period: TopPeriod,
        limit: u32,
    ) -> BoxFuture<'_, Result<Vec<TopTrack>, CoreError>> {
        Box::pin(async move {
            queries::top_tracks(&self.lock(), period, limit)
                .map_err(HistoryError::from)
                .map_err(CoreError::from)
        })
    }

    fn top_artists(
        &self,
        period: TopPeriod,
        limit: u32,
    ) -> BoxFuture<'_, Result<Vec<TopArtist>, CoreError>> {
        Box::pin(async move {
            queries::top_artists(&self.lock(), period, limit)
                .map_err(HistoryError::from)
                .map_err(CoreError::from)
        })
    }

    fn delete(&self, id: i64) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            queries::delete(&self.lock(), id)
                .map_err(HistoryError::from)
                .map_err(CoreError::from)
        })
    }

    fn clear(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            queries::clear(&self.lock())
                .map_err(HistoryError::from)
                .map_err(CoreError::from)
        })
    }
}
