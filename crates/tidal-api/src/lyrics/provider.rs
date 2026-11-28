use std::sync::Arc;

use app_core::{BoxFuture, CoreError, Lyrics, LyricsProvider, TrackId};

use crate::client_handle::ClientHandle;

use super::cache::LyricsCache;
use super::response::map_lyrics;

/// `LyricsProvider` over TIDAL's `/tracks/{id}/lyrics` endpoint, sharing the session's
/// `ClientHandle` (so it uses the same token, refresh and retry-once policy as every
/// other call) and caching every answer for the session.
pub struct TidalLyrics {
    handle: Arc<ClientHandle>,
    cache: LyricsCache,
}

impl TidalLyrics {
    pub fn new(handle: Arc<ClientHandle>) -> Self {
        Self {
            handle,
            cache: LyricsCache::default(),
        }
    }

    async fn fetch(&self, id: TrackId) -> Result<Option<Lyrics>, CoreError> {
        if let Some(cached) = self.cache.get(&id) {
            return Ok(cached);
        }
        let wire = id.to_string();
        let lyrics = match self
            .handle
            .call(|client| {
                let wire = wire.clone();
                async move { client.get_track_lyrics(wire).await }
            })
            .await
        {
            Ok(response) => map_lyrics(&response),
            // A track without lyrics answers 404, which tidlers turns into its own
            // `NotFound` — not a failure to report, just "there are none".
            Err(CoreError::NotFound(_)) => None,
            Err(err) => return Err(err),
        };
        self.cache.put(id, lyrics.clone());
        Ok(lyrics)
    }
}

impl LyricsProvider for TidalLyrics {
    fn lyrics(&self, id: TrackId) -> BoxFuture<'_, Result<Option<Lyrics>, CoreError>> {
        Box::pin(self.fetch(id))
    }
}
