use std::sync::Arc;

use app_core::{Listen, PlayReporter};
use tidlers::client::models::events::{EventClient, PlaybackSession};

use crate::client_handle::ClientHandle;
use crate::mapping::quality::quality_to_wire;

/// `app_core::PlayReporter` over `tidlers`' play-event producer
/// (`TidalClient::report_playback_session`), reporting as the TIDAL Android client —
/// the client tidlers' default PKCE credentials belong to, and the report has to match
/// the client the access token was issued to (see
/// `docs/research/tidal-library-notes.md`). Fire-and-forget: `report` spawns the HTTP
/// call onto `runtime` and returns immediately; a failed report is only logged, never
/// surfaced to the UI, matching tidlers' own `PlaybackReporter`. Spawning directly onto a
/// `tokio::runtime::Handle` (rather than through `app_core::BackgroundRuntime`) is
/// deliberate: `BackgroundRuntime::run`'s returned future only actually schedules the
/// work once something polls it, which nothing would from this call site.
pub struct TidalPlayReporter {
    handle: Arc<ClientHandle>,
    runtime: tokio::runtime::Handle,
    app: EventClient,
}

impl TidalPlayReporter {
    pub fn new(handle: Arc<ClientHandle>, runtime: tokio::runtime::Handle) -> Self {
        Self {
            handle,
            runtime,
            app: EventClient::tidal_android(),
        }
    }
}

impl PlayReporter for TidalPlayReporter {
    fn report(&self, listen: Listen) {
        let handle = self.handle.clone();
        let app = self.app.clone();
        let session = to_playback_session(&listen);
        self.runtime.spawn(async move {
            let client = handle.snapshot();
            if let Err(err) = client.report_playback_session(&session, &app).await {
                tracing::warn!(
                    %err,
                    track_id = %session.track_id,
                    "failed to report playback session"
                );
            }
        });
    }
}

fn to_playback_session(listen: &Listen) -> PlaybackSession {
    PlaybackSession {
        playback_session_id: uuid::Uuid::new_v4().to_string(),
        track_id: listen.track.as_str().to_string(),
        quality: quality_to_wire(listen.quality).to_string(),
        source_type: listen.context.source_type().map(str::to_string),
        source_id: listen.context.source_id().map(str::to_string),
        start_timestamp_ms: listen.start_timestamp_ms,
        end_timestamp_ms: listen.end_timestamp_ms,
        start_position_s: listen.start_position.as_secs() as f64,
        end_position_s: listen.end_position.as_secs() as f64,
    }
}

#[cfg(test)]
mod tests {
    use app_core::{AlbumId, PlayContext, Quality, TrackDuration, TrackId};

    use super::*;

    fn listen() -> Listen {
        Listen {
            track: TrackId::new("12345"),
            quality: Quality::Lossless,
            context: PlayContext::Album(AlbumId::new("al1")),
            start_timestamp_ms: 1_700_000_000_000,
            end_timestamp_ms: 1_700_000_180_000,
            start_position: TrackDuration::ZERO,
            end_position: TrackDuration::from_secs(180),
        }
    }

    #[test]
    fn maps_track_quality_and_container_source() {
        let session = to_playback_session(&listen());
        assert_eq!(session.track_id, "12345");
        assert_eq!(session.quality, "LOSSLESS");
        assert_eq!(session.source_type, Some("ALBUM".to_string()));
        assert_eq!(session.source_id, Some("al1".to_string()));
        assert_eq!(session.start_timestamp_ms, 1_700_000_000_000);
        assert_eq!(session.end_timestamp_ms, 1_700_000_180_000);
        assert_eq!(session.start_position_s, 0.0);
        assert_eq!(session.end_position_s, 180.0);
    }

    #[test]
    fn a_track_only_listen_has_no_source() {
        let mut listen = listen();
        listen.context = PlayContext::None;
        let session = to_playback_session(&listen);
        assert_eq!(session.source_type, None);
        assert_eq!(session.source_id, None);
    }

    #[test]
    fn each_call_gets_a_fresh_session_id() {
        let (a, b) = (
            to_playback_session(&listen()),
            to_playback_session(&listen()),
        );
        assert_ne!(a.playback_session_id, b.playback_session_id);
    }
}
