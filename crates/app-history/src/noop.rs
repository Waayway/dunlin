use app_core::{
    BoxFuture, CoreError, Play, PlayHistory, RecentPlays, RecordedPlay, TopArtist, TopPeriod,
    TopTrack,
};

/// A play history that remembers nothing and has nothing to show — the counterpart of
/// the fakes' `NoopPlayReporter`, for anything that needs the service to exist without
/// a store behind it (and the fallback `app_fakes::fake_history` uses if SQLite will
/// not open).
pub struct NoopPlayHistory;

impl PlayHistory for NoopPlayHistory {
    fn record(&self, _play: Play) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async { Ok(()) })
    }

    fn recent(&self, _query: RecentPlays) -> BoxFuture<'_, Result<Vec<RecordedPlay>, CoreError>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn top_tracks(
        &self,
        _period: TopPeriod,
        _limit: u32,
    ) -> BoxFuture<'_, Result<Vec<TopTrack>, CoreError>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn top_artists(
        &self,
        _period: TopPeriod,
        _limit: u32,
    ) -> BoxFuture<'_, Result<Vec<TopArtist>, CoreError>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn delete(&self, _id: i64) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async { Ok(()) })
    }

    fn clear(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async { Ok(()) })
    }
}
