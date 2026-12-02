use super::{NowPlaying, OsMediaControls, PlaybackReport};

/// Records every call it gets, so a test can assert what [`super::Publisher`] decided to
/// publish without any OS backend — the same role `FakePlayer`/`FakeIntegrations` play
/// elsewhere in this workspace.
#[derive(Default)]
pub(crate) struct FakeOsMediaControls {
    pub now_playing_calls: Vec<Option<NowPlaying>>,
    pub playback_calls: Vec<PlaybackReport>,
}

impl OsMediaControls for FakeOsMediaControls {
    fn set_now_playing(&mut self, now_playing: Option<NowPlaying>) {
        self.now_playing_calls.push(now_playing);
    }

    fn set_playback(&mut self, playback: PlaybackReport) {
        self.playback_calls.push(playback);
    }
}
