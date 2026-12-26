use std::sync::Arc;
use std::sync::mpsc::{SyncSender, TrySendError};

use app_core::{Player, PlayerState};
use mpris_server::zbus::fdo;

use crate::art::ArtUrlSource;
use crate::mpris::MprisConfig;
use crate::mpris::command::MprisCommand;
use crate::mpris::snapshot::MprisSnapshot;
use crate::window::WindowControl;

/// The object served at `/org/mpris/MediaPlayer2`: it answers property reads from the
/// player's current state and hands incoming methods to the command thread.
///
/// Methods do not wait for the player. `mpris-server` requires the futures its interfaces
/// return to be `Send + Sync`, while `app_core::Player` returns `Send`-only boxed futures
/// (it has to, to stay object-safe for the UI), so awaiting one here would not compile.
/// Dispatching also keeps a slow player from blocking the bus: a media key press returns
/// immediately and `CommandRunner` applies it.
///
/// The two interface implementations live next to this type in `iface_root.rs` and
/// `iface_player.rs`.
pub struct MprisPlayer {
    player: Arc<dyn Player>,
    window: Arc<dyn WindowControl>,
    art: Arc<dyn ArtUrlSource>,
    config: MprisConfig,
    commands: SyncSender<MprisCommand>,
}

impl MprisPlayer {
    pub fn new(
        player: Arc<dyn Player>,
        window: Arc<dyn WindowControl>,
        art: Arc<dyn ArtUrlSource>,
        config: MprisConfig,
        commands: SyncSender<MprisCommand>,
    ) -> Self {
        Self {
            player,
            window,
            art,
            config,
            commands,
        }
    }

    /// The current state, as MPRIS clients should see it.
    pub fn snapshot(&self) -> MprisSnapshot {
        self.snapshot_of(&self.player.state())
    }

    /// The same mapping for a state that arrived on the player's subscription, so the
    /// server does not have to ask the player again.
    pub fn snapshot_of(&self, state: &PlayerState) -> MprisSnapshot {
        MprisSnapshot::from_state(state, self.art.as_ref())
    }

    pub(crate) fn config(&self) -> &MprisConfig {
        &self.config
    }

    pub(crate) fn window(&self) -> &dyn WindowControl {
        self.window.as_ref()
    }

    /// Queues a command for the command thread. A full queue means the player is wedged;
    /// dropping the command is better than blocking D-Bus, so it is logged and forgotten.
    pub(crate) fn dispatch(&self, command: MprisCommand) -> fdo::Result<()> {
        match self.commands.try_send(command) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(command)) => {
                tracing::warn!(?command, "dropping an MPRIS command: the queue is full");
                Ok(())
            }
            Err(TrySendError::Disconnected(command)) => {
                tracing::warn!(?command, "dropping an MPRIS command: the player stopped");
                Err(fdo::Error::Failed(
                    "the player is shutting down".to_string(),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::NoArtUrls;
    use crate::window::IgnoreWindowControl;
    use app_core::PlaybackStatus;
    use app_fakes::FakePlayer;
    use std::sync::mpsc::{Receiver, sync_channel};

    fn iface() -> (Arc<FakePlayer>, MprisPlayer, Receiver<MprisCommand>) {
        let player = Arc::new(FakePlayer::new());
        pollster::block_on(player.load_queue(
            app_fakes::build_tracks(),
            0,
            app_core::PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let (sender, receiver) = sync_channel(4);
        let iface = MprisPlayer::new(
            player.clone(),
            Arc::new(IgnoreWindowControl),
            Arc::new(NoArtUrls),
            MprisConfig::default(),
            sender,
        );
        (player, iface, receiver)
    }

    #[test]
    fn a_snapshot_reflects_the_injected_player() {
        let (player, iface, _commands) = iface();
        pollster::block_on(player.play()).unwrap();
        assert_eq!(iface.snapshot().status, PlaybackStatus::Playing);
    }

    /// F-6: the snapshot used to report `Shuffle=false`/`LoopStatus=None` no matter what
    /// the player was doing; this is the round-trip that was missing.
    #[test]
    fn a_snapshot_reflects_the_players_shuffle_and_repeat() {
        let (player, iface, _commands) = iface();
        pollster::block_on(player.set_shuffle(app_core::ShuffleMode::ArtistRuns)).unwrap();
        pollster::block_on(player.set_repeat(app_core::RepeatMode::One)).unwrap();
        let snapshot = iface.snapshot();
        assert_eq!(snapshot.shuffle, app_core::ShuffleMode::ArtistRuns);
        assert_eq!(snapshot.repeat, app_core::RepeatMode::One);
    }

    #[test]
    fn dispatch_queues_the_command() {
        let (_player, iface, commands) = iface();
        iface.dispatch(MprisCommand::Play).unwrap();
        assert_eq!(commands.recv().unwrap(), MprisCommand::Play);
    }

    #[test]
    fn a_full_queue_drops_the_command_instead_of_failing() {
        let (_player, iface, _commands) = iface();
        for _ in 0..4 {
            iface.dispatch(MprisCommand::Play).unwrap();
        }
        assert!(iface.dispatch(MprisCommand::Play).is_ok());
    }

    #[test]
    fn a_closed_queue_reports_a_dbus_error() {
        let (_player, iface, commands) = iface();
        drop(commands);
        assert!(iface.dispatch(MprisCommand::Play).is_err());
    }
}
