use std::sync::Arc;
use std::sync::mpsc::Receiver;

use app_core::Player;

use crate::mpris::apply::apply;
use crate::mpris::command::{MprisCommand, plan};

/// Applies queued MPRIS commands to the player, on a thread of its own.
///
/// Each command is planned against the state at the moment it runs, not the state when it
/// was queued, so a command that raced a track change is ignored rather than applied to
/// the wrong track.
pub struct CommandRunner {
    player: Arc<dyn Player>,
}

impl CommandRunner {
    pub fn new(player: Arc<dyn Player>) -> Self {
        Self { player }
    }

    /// Runs until the sending side (the D-Bus interface) is dropped.
    pub fn run_until_closed(&self, commands: Receiver<MprisCommand>) {
        while let Ok(command) = commands.recv() {
            self.run_one(&command);
        }
        tracing::debug!("the MPRIS command queue closed");
    }

    /// Runs one command. Logs and swallows a player error: an MPRIS client cannot do
    /// anything useful with it, and the app must keep running.
    pub fn run_one(&self, command: &MprisCommand) {
        let actions = plan(command, &self.player.state());
        if actions.is_empty() {
            tracing::debug!(?command, "mpris command does not apply in this state");
            return;
        }
        if let Err(err) = pollster::block_on(apply(&actions, self.player.as_ref())) {
            tracing::warn!(?command, %err, "mpris command failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{PlaybackStatus, TrackDuration};
    use app_fakes::FakePlayer;
    use std::sync::mpsc::sync_channel;
    use std::thread;

    fn player() -> Arc<FakePlayer> {
        let player = Arc::new(FakePlayer::new());
        pollster::block_on(player.load_queue(
            app_fakes::build_tracks(),
            0,
            app_core::PlayContext::None,
            String::new(),
        ))
        .unwrap();
        player
    }

    #[test]
    fn a_command_lands_on_the_player() {
        let player = player();
        let runner = CommandRunner::new(player.clone());
        runner.run_one(&MprisCommand::Play);
        assert_eq!(player.state().status, PlaybackStatus::Playing);
    }

    #[test]
    fn a_command_that_does_not_apply_leaves_the_player_alone() {
        let player = player();
        let runner = CommandRunner::new(player.clone());
        let before = player.state();
        runner.run_one(&MprisCommand::Pause);
        assert_eq!(player.state(), before);
    }

    #[test]
    fn a_player_error_is_swallowed() {
        // An empty queue makes `FakePlayer::play` fail; the runner must not panic.
        let player = Arc::new(FakePlayer::new());
        let runner = CommandRunner::new(player);
        runner.run_one(&MprisCommand::SetVolume(0.5));
    }

    #[test]
    fn queued_commands_run_in_order_and_the_thread_ends_when_the_queue_closes() {
        let player = player();
        let runner = CommandRunner::new(player.clone());
        let (sender, receiver) = sync_channel(8);
        let worker = thread::spawn(move || runner.run_until_closed(receiver));

        sender.send(MprisCommand::Play).unwrap();
        sender.send(MprisCommand::SeekBy(30_000_000)).unwrap();
        sender.send(MprisCommand::Next).unwrap();
        drop(sender);
        worker.join().unwrap();

        let state = player.state();
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert_eq!(state.queue_index, Some(1));
        assert_eq!(state.position, TrackDuration::ZERO);
    }
}
