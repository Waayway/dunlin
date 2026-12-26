use mpris_server::zbus::{Result, fdo};
use mpris_server::{
    LoopStatus, Metadata, PlaybackRate, PlaybackStatus, PlayerInterface, Time, TrackId, Volume,
};

use crate::mpris::command::MprisCommand;
use crate::mpris::iface::MprisPlayer;
use crate::mpris::metadata::{loop_status, metadata, playback_status, position, repeat_mode};

/// `org.mpris.MediaPlayer2.Player`: the transport and the properties behind it.
///
/// Every method is a `MprisCommand` planned against the live player state; every property
/// is a field of the current `MprisSnapshot`, including `Shuffle` and `LoopStatus` —
/// both readable, writable and announced, the same as `Rate`, over the player's own
/// `ShuffleMode`/`RepeatMode`.
impl PlayerInterface for MprisPlayer {
    async fn next(&self) -> fdo::Result<()> {
        self.dispatch(MprisCommand::Next)
    }

    async fn previous(&self) -> fdo::Result<()> {
        self.dispatch(MprisCommand::Previous)
    }

    async fn pause(&self) -> fdo::Result<()> {
        self.dispatch(MprisCommand::Pause)
    }

    async fn play_pause(&self) -> fdo::Result<()> {
        self.dispatch(MprisCommand::PlayPause)
    }

    async fn stop(&self) -> fdo::Result<()> {
        self.dispatch(MprisCommand::Stop)
    }

    async fn play(&self) -> fdo::Result<()> {
        self.dispatch(MprisCommand::Play)
    }

    async fn seek(&self, offset: Time) -> fdo::Result<()> {
        self.dispatch(MprisCommand::SeekBy(offset.as_micros()))
    }

    async fn set_position(&self, track_id: TrackId, position: Time) -> fdo::Result<()> {
        self.dispatch(MprisCommand::SetPosition {
            track_path: track_id.to_string(),
            micros: position.as_micros(),
        })
    }

    async fn open_uri(&self, _uri: String) -> fdo::Result<()> {
        Err(fdo::Error::NotSupported(
            "the app plays from its own queue; OpenUri is not supported".to_string(),
        ))
    }

    async fn playback_status(&self) -> fdo::Result<PlaybackStatus> {
        Ok(playback_status(self.snapshot().status))
    }

    async fn loop_status(&self) -> fdo::Result<LoopStatus> {
        Ok(loop_status(self.snapshot().repeat))
    }

    async fn set_loop_status(&self, value: LoopStatus) -> Result<()> {
        if let Err(err) = self.dispatch(MprisCommand::SetLoopStatus(repeat_mode(value))) {
            tracing::warn!(%err, "setting the loop status over MPRIS failed");
        }
        Ok(())
    }

    async fn rate(&self) -> fdo::Result<PlaybackRate> {
        Ok(self.snapshot().rate)
    }

    /// The spec's own note applies: a client may send anything between `MinimumRate` and
    /// `MaximumRate`, and `app_core::PlaybackSpeed` rounds it onto the 0.05 grid the
    /// player bar's control uses rather than refusing it.
    async fn set_rate(&self, rate: PlaybackRate) -> Result<()> {
        if let Err(err) = self.dispatch(MprisCommand::SetRate(rate)) {
            tracing::warn!(%err, "setting the rate over MPRIS failed");
        }
        Ok(())
    }

    async fn shuffle(&self) -> fdo::Result<bool> {
        Ok(self.snapshot().shuffle.is_on())
    }

    async fn set_shuffle(&self, shuffle: bool) -> Result<()> {
        if let Err(err) = self.dispatch(MprisCommand::SetShuffle(shuffle)) {
            tracing::warn!(%err, "setting shuffle over MPRIS failed");
        }
        Ok(())
    }

    async fn metadata(&self) -> fdo::Result<Metadata> {
        Ok(metadata(&self.snapshot()))
    }

    async fn volume(&self) -> fdo::Result<Volume> {
        Ok(self.snapshot().volume)
    }

    async fn set_volume(&self, volume: Volume) -> Result<()> {
        if let Err(err) = self.dispatch(MprisCommand::SetVolume(volume)) {
            tracing::warn!(%err, "setting the volume over MPRIS failed");
        }
        Ok(())
    }

    async fn position(&self) -> fdo::Result<Time> {
        Ok(position(&self.snapshot()))
    }

    async fn minimum_rate(&self) -> fdo::Result<PlaybackRate> {
        Ok(f64::from(app_core::PlaybackSpeed::MIN.as_f32()))
    }

    async fn maximum_rate(&self) -> fdo::Result<PlaybackRate> {
        Ok(f64::from(app_core::PlaybackSpeed::MAX.as_f32()))
    }

    async fn can_go_next(&self) -> fdo::Result<bool> {
        Ok(self.snapshot().can_go_next)
    }

    async fn can_go_previous(&self) -> fdo::Result<bool> {
        Ok(self.snapshot().can_go_previous)
    }

    async fn can_play(&self) -> fdo::Result<bool> {
        Ok(self.snapshot().can_play)
    }

    async fn can_pause(&self) -> fdo::Result<bool> {
        Ok(self.snapshot().can_pause)
    }

    async fn can_seek(&self) -> fdo::Result<bool> {
        Ok(self.snapshot().can_seek)
    }

    async fn can_control(&self) -> fdo::Result<bool> {
        Ok(true)
    }
}
