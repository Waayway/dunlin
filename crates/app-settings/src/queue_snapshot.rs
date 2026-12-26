use app_core::{
    AlbumId, ArtistId, ImageId, PlayContext, PlaylistId, Quality, Track, TrackDuration, TrackId,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One queue entry, flattened to exactly what a row needs on screen plus the id a
/// stream is resolved from later.
///
/// Deliberately not `serde` on `app_core::Track` itself: the snapshot is a wire format
/// this crate owns and must keep reading after `Track` grows a field, and making `Track`
/// serialisable would tie the catalog's in-memory type to a file format. Mapping
/// explicitly also keeps `app-core` free of the "is this field persisted?" question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotTrack {
    pub id: String,
    pub title: String,
    pub artist_id: String,
    pub artist_name: String,
    pub album_id: String,
    pub album_title: String,
    #[serde(default)]
    pub track_number: u32,
    #[serde(default)]
    pub disc_number: u32,
    pub duration_secs: u64,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub ai: bool,
    #[serde(default)]
    pub cover: Option<String>,
}

/// The quality a restored row claims before anything has been resolved. The catalog's
/// own claim is not persisted on purpose: the badge is corrected the moment the engine
/// reports the real format, and showing `HI-RES` for a track this session has never
/// fetched would be a lie on screen.
const RESTORED_QUALITY: Quality = Quality::High;

impl SnapshotTrack {
    pub fn from_track(track: &Track) -> Self {
        Self {
            id: track.id.as_str().to_string(),
            title: track.title.clone(),
            artist_id: track.artist_id.as_str().to_string(),
            artist_name: track.artist_name.clone(),
            album_id: track.album_id.as_str().to_string(),
            album_title: track.album_title.clone(),
            track_number: track.track_number,
            disc_number: track.disc_number,
            duration_secs: track.duration.as_secs(),
            explicit: track.explicit,
            ai: track.ai,
            cover: track.cover.as_ref().map(|id| id.as_str().to_string()),
        }
    }

    pub fn to_track(&self) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(&self.id),
            title: self.title.clone(),
            artist_id: ArtistId::new(&self.artist_id),
            artist_name: self.artist_name.clone(),
            album_id: AlbumId::new(&self.album_id),
            album_title: self.album_title.clone(),
            track_number: self.track_number,
            disc_number: self.disc_number,
            duration: TrackDuration::from_secs(self.duration_secs),
            quality: RESTORED_QUALITY,
            explicit: self.explicit,
            ai: self.ai,
            cover: self.cover.as_deref().map(ImageId::new),
        }
    }
}

/// How many entries a saved queue may hold. A queue is a convenience, not an archive: an
/// "add the whole 4000-track playlist" queue must not turn into a multi-megabyte file
/// rewritten every few seconds.
pub const MAX_SNAPSHOT_TRACKS: usize = 500;

/// The current snapshot format. v1 had no `context_title`/`user_queue`; both are
/// `#[serde(default)]` so a v1 file on disk still loads cleanly (an empty user queue
/// and no title, rather than a refused file — see `migrate_v1_keeps_loading`).
pub const CURRENT_VERSION: u32 = 2;

/// The queue to come back to at startup: what was in it, where the playhead was, what
/// it was started from (so play reporting still attributes the listen correctly), its
/// display title, and the user queue pending ahead of the rest of the context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueueSnapshot {
    pub version: u32,
    pub tracks: Vec<SnapshotTrack>,
    pub index: usize,
    pub position_secs: u64,
    /// The `PlayContext` as a short tag plus its id. `PlayContext` is a plain enum in
    /// `app-core` with no serde, and this file does not need it to grow one.
    pub context: String,
    #[serde(default)]
    pub context_id: Option<String>,
    /// Added in v2. A v1 file has none, so `None` — the restored queue just shows no
    /// "Next from <title>" heading until it plays and gets a fresh title.
    #[serde(default)]
    pub context_title: Option<String>,
    /// Added in v2. A v1 file predates the user queue entirely, so empty is the correct
    /// reading of it, not a loss of data.
    #[serde(default)]
    pub user_queue: Vec<SnapshotTrack>,
    /// Every field a newer build wrote that this one does not know, kept verbatim and
    /// written back out on the next save — same reasoning and mechanism as
    /// `app_settings::Settings::extra`.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl QueueSnapshot {
    /// Builds a snapshot, or `None` when there is nothing worth restoring (an empty
    /// queue and user queue both, or a context whose playhead is nowhere).
    pub fn capture(
        tracks: &[Track],
        index: Option<usize>,
        position: TrackDuration,
        context: &PlayContext,
        context_title: Option<&str>,
        user_queue: &[Track],
    ) -> Option<Self> {
        let index = index?;
        if tracks.is_empty() || index >= tracks.len() {
            return None;
        }
        // The window is centred on the playhead rather than taken from the front, so a
        // long queue restores where the user actually is.
        let start = index.saturating_sub(MAX_SNAPSHOT_TRACKS / 2);
        let end = (start + MAX_SNAPSHOT_TRACKS).min(tracks.len());
        let (context, context_id) = context_tag(context);
        Some(Self {
            version: CURRENT_VERSION,
            tracks: tracks[start..end]
                .iter()
                .map(SnapshotTrack::from_track)
                .collect(),
            index: index - start,
            position_secs: position.as_secs(),
            context,
            context_id,
            context_title: context_title.map(str::to_string),
            user_queue: user_queue.iter().map(SnapshotTrack::from_track).collect(),
            extra: Map::new(),
        })
    }

    pub fn to_tracks(&self) -> Vec<Track> {
        self.tracks.iter().map(SnapshotTrack::to_track).collect()
    }

    pub fn to_user_queue_tracks(&self) -> Vec<Track> {
        self.user_queue
            .iter()
            .map(SnapshotTrack::to_track)
            .collect()
    }

    /// The index to resume at, clamped into the tracks actually restored.
    pub fn safe_index(&self) -> usize {
        self.index.min(self.tracks.len().saturating_sub(1))
    }

    pub fn position(&self) -> TrackDuration {
        TrackDuration::from_secs(self.position_secs)
    }

    pub fn play_context(&self) -> PlayContext {
        match (self.context.as_str(), self.context_id.as_deref()) {
            ("album", Some(id)) => PlayContext::Album(AlbumId::new(id)),
            ("playlist", Some(id)) => PlayContext::Playlist(PlaylistId::new(id)),
            ("artist", Some(id)) => PlayContext::Artist(ArtistId::new(id)),
            ("mix", Some(id)) => PlayContext::Mix(id.to_string()),
            ("search", _) => PlayContext::Search,
            ("favorites", _) => PlayContext::Favorites,
            _ => PlayContext::None,
        }
    }
}

fn context_tag(context: &PlayContext) -> (String, Option<String>) {
    let tag = match context {
        PlayContext::Album(_) => "album",
        PlayContext::Playlist(_) => "playlist",
        PlayContext::Artist(_) => "artist",
        PlayContext::Mix(_) => "mix",
        PlayContext::Search => "search",
        PlayContext::Favorites => "favorites",
        PlayContext::None => "none",
    };
    (
        tag.to_string(),
        context.source_id().map(str::to_string).or(match context {
            PlayContext::Mix(id) => Some(id.clone()),
            _ => None,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(id),
            title: format!("Title {id}"),
            artist_id: ArtistId::new("artist-1"),
            artist_name: "Artist".to_string(),
            album_id: AlbumId::new("album-1"),
            album_title: "Album".to_string(),
            track_number: 3,
            disc_number: 1,
            duration: TrackDuration::from_secs(210),
            quality: Quality::Lossless,
            explicit: true,
            ai: true,
            cover: Some(ImageId::new("cover-uuid")),
        }
    }

    #[test]
    fn a_track_round_trips_through_the_snapshot_shape() {
        let original = track("t1");
        let restored = SnapshotTrack::from_track(&original).to_track();
        assert_eq!(restored.id, original.id);
        assert_eq!(restored.title, original.title);
        assert_eq!(restored.artist_id, original.artist_id);
        assert_eq!(restored.artist_name, original.artist_name);
        assert_eq!(restored.album_id, original.album_id);
        assert_eq!(restored.album_title, original.album_title);
        assert_eq!(restored.track_number, original.track_number);
        assert_eq!(restored.disc_number, original.disc_number);
        assert_eq!(restored.duration, original.duration);
        assert_eq!(restored.explicit, original.explicit);
        assert_eq!(restored.ai, original.ai);
        assert_eq!(restored.cover, original.cover);
        // The one field deliberately not carried over: see `RESTORED_QUALITY`.
        assert_eq!(restored.quality, RESTORED_QUALITY);
    }

    #[test]
    fn capture_keeps_the_playhead_its_context_and_the_user_queue() {
        let tracks = vec![track("t1"), track("t2"), track("t3")];
        let user_queue = vec![track("u1")];
        let snapshot = QueueSnapshot::capture(
            &tracks,
            Some(1),
            TrackDuration::from_secs(42),
            &PlayContext::Album(AlbumId::new("album-9")),
            Some("Battle Undertale"),
            &user_queue,
        )
        .unwrap();
        assert_eq!(snapshot.version, CURRENT_VERSION);
        assert_eq!(snapshot.tracks.len(), 3);
        assert_eq!(snapshot.safe_index(), 1);
        assert_eq!(snapshot.position().as_secs(), 42);
        assert_eq!(
            snapshot.play_context(),
            PlayContext::Album(AlbumId::new("album-9"))
        );
        assert_eq!(snapshot.context_title.as_deref(), Some("Battle Undertale"));
        assert_eq!(snapshot.to_tracks()[1].id, TrackId::new("t2"));
        assert_eq!(snapshot.to_user_queue_tracks()[0].id, TrackId::new("u1"));
    }

    #[test]
    fn nothing_is_captured_for_an_empty_or_unstarted_queue() {
        let position = TrackDuration::ZERO;
        assert!(
            QueueSnapshot::capture(&[], Some(0), position, &PlayContext::None, None, &[]).is_none()
        );
        assert!(
            QueueSnapshot::capture(
                &[track("t1")],
                None,
                position,
                &PlayContext::None,
                None,
                &[]
            )
            .is_none()
        );
        assert!(
            QueueSnapshot::capture(
                &[track("t1")],
                Some(9),
                position,
                &PlayContext::None,
                None,
                &[]
            )
            .is_none()
        );
    }

    #[test]
    fn a_long_queue_is_windowed_around_the_playhead() {
        let tracks: Vec<Track> = (0..1_200).map(|i| track(&format!("t{i}"))).collect();
        let snapshot = QueueSnapshot::capture(
            &tracks,
            Some(900),
            TrackDuration::ZERO,
            &PlayContext::Search,
            None,
            &[],
        )
        .unwrap();
        assert_eq!(snapshot.tracks.len(), MAX_SNAPSHOT_TRACKS);
        // The entry at the restored index is still the one that was playing.
        assert_eq!(
            snapshot.to_tracks()[snapshot.safe_index()].id,
            TrackId::new("t900")
        );
        assert_eq!(snapshot.play_context(), PlayContext::Search);
    }

    #[test]
    fn every_context_round_trips() {
        for context in [
            PlayContext::Album(AlbumId::new("a")),
            PlayContext::Playlist(PlaylistId::new("p")),
            PlayContext::Artist(ArtistId::new("r")),
            PlayContext::Mix("m".to_string()),
            PlayContext::Search,
            PlayContext::Favorites,
            PlayContext::None,
        ] {
            let snapshot = QueueSnapshot::capture(
                &[track("t1")],
                Some(0),
                TrackDuration::ZERO,
                &context,
                None,
                &[],
            )
            .unwrap();
            assert_eq!(snapshot.play_context(), context);
        }
    }

    #[test]
    fn the_snapshot_round_trips_through_json() {
        let snapshot = QueueSnapshot::capture(
            &[track("t1"), track("t2")],
            Some(1),
            TrackDuration::from_secs(7),
            &PlayContext::Playlist(PlaylistId::new("p1")),
            Some("Focus"),
            &[track("u1")],
        )
        .unwrap();
        let text = serde_json::to_string(&snapshot).unwrap();
        assert_eq!(
            serde_json::from_str::<QueueSnapshot>(&text).unwrap(),
            snapshot
        );
    }

    /// A v1 file (written before `context_title`/`user_queue` existed) must still load:
    /// the two new fields default to "nothing to restore" rather than refusing the file.
    #[test]
    fn migrate_v1_keeps_loading() {
        let v1_json = serde_json::json!({
            "version": 1,
            "tracks": [{
                "id": "t1",
                "title": "Title t1",
                "artist_id": "artist-1",
                "artist_name": "Artist",
                "album_id": "album-1",
                "album_title": "Album",
                "duration_secs": 210,
            }],
            "index": 0,
            "position_secs": 12,
            "context": "album",
            "context_id": "album-9",
        });
        let snapshot: QueueSnapshot = serde_json::from_value(v1_json).unwrap();
        assert_eq!(snapshot.version, 1);
        assert_eq!(snapshot.context_title, None);
        assert!(snapshot.user_queue.is_empty());
        assert_eq!(snapshot.to_tracks()[0].id, TrackId::new("t1"));
        assert!(
            !snapshot.to_tracks()[0].ai,
            "a file written before the AI flag existed must not show the badge"
        );
        assert_eq!(
            snapshot.play_context(),
            PlayContext::Album(AlbumId::new("album-9"))
        );
    }

    #[test]
    fn a_snapshot_whose_index_fell_off_the_end_still_resolves() {
        let snapshot = QueueSnapshot {
            version: 1,
            tracks: vec![SnapshotTrack::from_track(&track("t1"))],
            index: 9,
            position_secs: 0,
            context: "none".to_string(),
            context_id: None,
            context_title: None,
            user_queue: Vec::new(),
            extra: Map::new(),
        };
        assert_eq!(snapshot.safe_index(), 0);
    }

    /// F-4: a field a newer build wrote (and this one does not know) must survive a
    /// load — not just be tolerated (serde already does that with no
    /// `deny_unknown_fields`), but actually carried on the struct, which is what makes
    /// a later re-save of it possible without the field vanishing.
    #[test]
    fn an_unknown_field_is_kept_rather_than_discarded() {
        let document = serde_json::json!({
            "version": 99,
            "tracks": [],
            "index": 0,
            "position_secs": 0,
            "context": "none",
            "future_field": 1,
        });
        let snapshot: QueueSnapshot = serde_json::from_value(document).unwrap();
        assert_eq!(snapshot.extra.get("future_field"), Some(&Value::from(1)));

        let text = serde_json::to_string(&snapshot).unwrap();
        assert!(
            text.contains("\"future_field\":1"),
            "a re-save must write the unknown field back out: {text}"
        );
        let reloaded: QueueSnapshot = serde_json::from_str(&text).unwrap();
        assert_eq!(reloaded, snapshot);
    }
}
