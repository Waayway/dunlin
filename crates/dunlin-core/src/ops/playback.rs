use app_core::volume::position_to_gain;
use app_core::{AlbumId, ArtistId, PlayContext, PlaylistId, Track, TrackDuration};

use crate::Core;
use crate::dto::{PlaySource, QueueSlot, RepeatMode, ShuffleMode, SleepTimer};
use crate::error::FacadeError;

/// A resolved request: the queue to load, what it was started from, and its display name.
struct Loaded {
    tracks: Vec<Track>,
    context: PlayContext,
    label: String,
}

impl Core {
    /// Plays what the user asked for: resolve the source into a queue, refuse it if the
    /// track they pressed may not be played, filter the rest, load and start.
    ///
    /// The refusal is the point of decision D4. A track found by an exact-title search
    /// while AI tracks are off is *returned* by [`Core::search`] and refused here, with
    /// [`FacadeError::AiTrackBlocked`] naming it — so a shell can offer the setting
    /// instead of pretending the track does not exist.
    pub async fn play(&self, source: PlaySource) -> Result<(), FacadeError> {
        let pressed = source.start_at().map(str::to_string);
        if let Some(id) = pressed.as_deref() {
            self.refuse_unplayable(id)?;
        }
        let loaded = self.resolve(&source).await?;
        let tracks = self.playable(loaded.tracks);
        if tracks.is_empty() {
            return Err(FacadeError::NothingPlayable {
                what: source.describe(),
            });
        }
        let start_index = pressed
            .as_deref()
            .and_then(|id| tracks.iter().position(|track| track.id.as_str() == id))
            .unwrap_or(0);
        self.services
            .player
            .load_queue(tracks, start_index, loaded.context, loaded.label)
            .await?;
        self.lock_sleep().on_manual_play();
        self.services.player.play().await?;
        Ok(())
    }

    pub async fn resume(&self) -> Result<(), FacadeError> {
        // Bound before the await: the sleep timer's guard must not be held across one.
        let restore = self.lock_sleep().on_manual_play();
        if let Some(position) = restore {
            self.services
                .player
                .set_volume(position_to_gain(position))
                .await?;
        }
        self.services.player.play().await?;
        Ok(())
    }

    pub async fn pause(&self) -> Result<(), FacadeError> {
        self.services.player.pause().await?;
        Ok(())
    }

    pub async fn seek(&self, position_ms: u64) -> Result<(), FacadeError> {
        self.services
            .player
            .seek(TrackDuration::from_secs(position_ms / 1_000))
            .await?;
        Ok(())
    }

    pub async fn next(&self) -> Result<(), FacadeError> {
        self.services.player.next().await?;
        Ok(())
    }

    pub async fn previous(&self) -> Result<(), FacadeError> {
        self.services.player.previous().await?;
        Ok(())
    }

    /// Appends to the user queue, which plays before the context continues. Tracks that
    /// may not be played are dropped; a request where *none* survive is an error rather
    /// than a silent no-op.
    pub async fn enqueue(&self, track_ids: Vec<String>) -> Result<(), FacadeError> {
        let tracks = self.playable_tracks(&track_ids)?;
        self.services.player.enqueue_last(tracks).await?;
        Ok(())
    }

    /// Inserts ahead of whatever the user queue already holds, so these tracks play
    /// before anything already queued — "Play next", as opposed to [`Core::enqueue`]'s
    /// "Add to queue".
    pub async fn enqueue_next(&self, track_ids: Vec<String>) -> Result<(), FacadeError> {
        let tracks = self.playable_tracks(&track_ids)?;
        self.services.player.enqueue_next(tracks).await?;
        Ok(())
    }

    /// Resolves `track_ids` and drops whatever the AI filter or block list refuses.
    /// Shared by [`Core::enqueue`] and [`Core::enqueue_next`]: a request where *none*
    /// survive is an error rather than a silent no-op.
    fn playable_tracks(&self, track_ids: &[String]) -> Result<Vec<Track>, FacadeError> {
        let mut tracks = Vec::with_capacity(track_ids.len());
        for id in track_ids {
            tracks.push(self.track(id)?);
        }
        let tracks = self.playable(tracks);
        if tracks.is_empty() {
            return Err(FacadeError::NothingPlayable {
                what: "those tracks".to_string(),
            });
        }
        Ok(tracks)
    }

    /// Drops one queue entry, by the `entry_id` the snapshot gave it.
    pub async fn remove_from_queue(&self, entry_id: String) -> Result<(), FacadeError> {
        match QueueSlot::parse(&entry_id) {
            Some(QueueSlot::User(index)) => {
                self.services.player.remove_from_user_queue(index).await?;
            }
            Some(QueueSlot::Context(index)) => {
                self.services.player.remove_from_queue(index).await?;
            }
            None => return Err(FacadeError::NoQueueEntry { entry_id }),
        }
        Ok(())
    }

    /// Empties the user queue (the "Clear" on "Next in queue"), leaving the context
    /// queue untouched.
    pub async fn clear_user_queue(&self) -> Result<(), FacadeError> {
        self.services.player.clear_user_queue().await?;
        Ok(())
    }

    /// Starts playing the queue entry the snapshot named `entry_id`, in whichever of the
    /// two queues it names, keeping the rest of both intact — unlike [`Core::play`] with
    /// [`PlaySource::SingleTrack`], which loads a fresh one-track queue and drops
    /// everything else.
    pub async fn jump_to(&self, entry_id: String) -> Result<(), FacadeError> {
        match QueueSlot::parse(&entry_id) {
            Some(QueueSlot::User(index)) => {
                self.services.player.jump_to_user_queue(index).await?;
            }
            Some(QueueSlot::Context(index)) => {
                self.services.player.jump_to(index).await?;
            }
            None => return Err(FacadeError::NoQueueEntry { entry_id }),
        }
        Ok(())
    }

    pub async fn set_shuffle(&self, mode: ShuffleMode) -> Result<(), FacadeError> {
        self.services.player.set_shuffle(mode.into()).await?;
        Ok(())
    }

    pub async fn set_repeat(&self, mode: RepeatMode) -> Result<(), FacadeError> {
        self.services.player.set_repeat(mode.into()).await?;
        Ok(())
    }

    /// `position` is a point on the volume *curve* (`0.0..=1.0`), not a gain:
    /// `app_core::volume` owns the conversion so every shell gets the same
    /// equal-distance-is-equal-dB slider.
    pub async fn set_volume_position(&self, position: f32) -> Result<(), FacadeError> {
        self.services
            .player
            .set_volume(position_to_gain(position))
            .await?;
        Ok(())
    }

    /// F-24. Changes playback speed, audibly and immediately, with the pitch following
    /// it. Transport rather than a setting: not persisted, same as the desktop's speed
    /// menu — see `app_core::PlayerState::speed`'s own doc for why. Out-of-range values
    /// are clamped rather than refused; the current speed is in every snapshot's
    /// `PlayerSnapshot::speed`, so there is no separate getter.
    pub async fn set_speed(&self, speed: f32) -> Result<(), FacadeError> {
        self.services
            .player
            .set_speed(app_core::PlaybackSpeed::from_f32(speed))
            .await?;
        Ok(())
    }

    /// Arms, re-arms or cancels the sleep timer. Cancelling (or re-arming) mid-fade puts
    /// the volume back where the fade started, which is why this can touch the player.
    pub async fn set_sleep_timer(&self, timer: SleepTimer) -> Result<(), FacadeError> {
        let now = std::time::Instant::now();
        let restore = {
            let mut sleep = self.lock_sleep();
            match timer.to_mode() {
                Some(mode) => sleep.arm(mode, now),
                None => sleep.cancel(),
            }
        };
        if let Some(position) = restore {
            self.services
                .player
                .set_volume(position_to_gain(position))
                .await?;
        }
        Ok(())
    }

    /// The typed refusal for a track the user pressed. Block list first: a blocked track
    /// is blocked whatever its AI label says.
    fn refuse_unplayable(&self, id: &str) -> Result<(), FacadeError> {
        let track = self.track(id)?;
        let filter = self.filter();
        if !filter.allows_track(&track) {
            return Err(FacadeError::TrackBlocked { title: track.title });
        }
        if !filter.allows_playing(&track) {
            return Err(FacadeError::AiTrackBlocked { title: track.title });
        }
        Ok(())
    }

    async fn resolve(&self, source: &PlaySource) -> Result<Loaded, FacadeError> {
        match source {
            PlaySource::SingleTrack { id } => {
                let track = self.track(id)?;
                Ok(Loaded {
                    label: track.title.clone(),
                    tracks: vec![track],
                    context: PlayContext::None,
                })
            }
            PlaySource::Album { id, .. } => {
                let detail = self
                    .services
                    .catalog
                    .album(AlbumId::new(id.clone()))
                    .await?;
                Ok(Loaded {
                    tracks: detail.tracks,
                    context: PlayContext::Album(detail.album.id),
                    label: detail.album.title,
                })
            }
            PlaySource::Playlist { id, .. } => {
                let detail = self
                    .services
                    .catalog
                    .playlist(PlaylistId::new(id.clone()))
                    .await?;
                Ok(Loaded {
                    tracks: detail.tracks,
                    context: PlayContext::Playlist(detail.playlist.id),
                    label: detail.playlist.name,
                })
            }
            PlaySource::ArtistTopTracks { id, .. } => {
                let detail = self
                    .services
                    .catalog
                    .artist(ArtistId::new(id.clone()))
                    .await?;
                Ok(Loaded {
                    tracks: detail.top_tracks,
                    context: PlayContext::Artist(detail.artist.id),
                    label: detail.artist.name,
                })
            }
            PlaySource::Tracks { ids, label, .. } => {
                let mut tracks = Vec::with_capacity(ids.len());
                for id in ids {
                    tracks.push(self.track(id)?);
                }
                Ok(Loaded {
                    tracks,
                    context: PlayContext::Search,
                    label: label.clone(),
                })
            }
        }
    }
}
