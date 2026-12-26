use app_core::{CoreError, Player};

use crate::mpris::command::PlayerAction;

/// Runs planned actions against the app's player, in order, stopping at the first error.
pub async fn apply(actions: &[PlayerAction], player: &dyn Player) -> Result<(), CoreError> {
    for action in actions {
        match action {
            PlayerAction::Play => player.play().await?,
            PlayerAction::Pause => player.pause().await?,
            PlayerAction::Next => player.next().await?,
            PlayerAction::Previous => player.previous().await?,
            PlayerAction::Seek(position) => player.seek(*position).await?,
            PlayerAction::SetVolume(volume) => player.set_volume(*volume).await?,
            PlayerAction::SetSpeed(speed) => player.set_speed(*speed).await?,
            PlayerAction::SetShuffle(mode) => player.set_shuffle(*mode).await?,
            PlayerAction::SetRepeat(repeat) => player.set_repeat(*repeat).await?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpris::command::{MprisCommand, plan};
    use app_core::{PlaybackStatus, TrackDuration};
    use app_fakes::FakePlayer;

    fn player_at(index: usize) -> FakePlayer {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(
            app_fakes::build_tracks(),
            index,
            app_core::PlayContext::None,
            String::new(),
        ))
        .unwrap();
        player
    }

    fn run(command: MprisCommand, player: &FakePlayer) {
        let actions = plan(&command, &player.state());
        pollster::block_on(apply(&actions, player)).unwrap();
    }

    #[test]
    fn play_pause_drives_the_real_player_both_ways() {
        let player = player_at(0);
        run(MprisCommand::PlayPause, &player);
        assert_eq!(player.state().status, PlaybackStatus::Playing);
        run(MprisCommand::PlayPause, &player);
        assert_eq!(player.state().status, PlaybackStatus::Paused);
    }

    #[test]
    fn stop_pauses_and_rewinds_the_real_player() {
        let player = player_at(0);
        run(MprisCommand::Play, &player);
        pollster::block_on(player.seek(TrackDuration::from_secs(30))).unwrap();

        run(MprisCommand::Stop, &player);
        let state = player.state();
        assert_eq!(state.status, PlaybackStatus::Paused);
        assert_eq!(state.position, TrackDuration::ZERO);
    }

    #[test]
    fn next_and_previous_move_the_queue() {
        let player = player_at(0);
        run(MprisCommand::Next, &player);
        assert_eq!(player.state().queue_index, Some(1));
        run(MprisCommand::Previous, &player);
        assert_eq!(player.state().queue_index, Some(0));
    }

    #[test]
    fn a_relative_seek_lands_on_the_player() {
        let player = player_at(0);
        pollster::block_on(player.seek(TrackDuration::from_secs(20))).unwrap();
        run(MprisCommand::SeekBy(5_000_000), &player);
        assert_eq!(player.state().position, TrackDuration::from_secs(25));
    }

    #[test]
    fn setting_the_volume_lands_on_the_player() {
        let player = player_at(0);
        run(MprisCommand::SetVolume(0.3), &player);
        assert!((player.state().volume - 0.3).abs() < f32::EPSILON);
    }

    #[test]
    fn setting_the_rate_lands_on_the_player_as_a_speed() {
        let player = player_at(0);
        run(MprisCommand::SetRate(1.5), &player);
        assert_eq!(player.state().speed, app_core::PlaybackSpeed::from_f32(1.5));
    }

    #[test]
    fn setting_shuffle_and_loop_status_lands_on_the_player() {
        let player = player_at(0);
        run(MprisCommand::SetShuffle(true), &player);
        assert_eq!(player.state().shuffle, app_core::ShuffleMode::Tracks);

        run(
            MprisCommand::SetLoopStatus(app_core::RepeatMode::All),
            &player,
        );
        assert_eq!(player.state().repeat, app_core::RepeatMode::All);
    }

    #[test]
    fn an_empty_plan_leaves_the_player_untouched() {
        let player = player_at(0);
        let before = player.state();
        run(MprisCommand::Pause, &player);
        assert_eq!(player.state(), before);
    }
}
