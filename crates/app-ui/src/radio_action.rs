use app_core::{BoxFuture, PlayerState, Track};
use app_radio::{RadioSeed, StationLimits, station};
use gpui::Context;

use crate::app::AppShell;

/// How many of the queue's tracks are offered to the [`app_core::RadioSource`] as seeds.
/// The source decides how many of them it actually asks TIDAL about (`TidalRadio` takes
/// three); handing it a few more costs nothing and lets a different source be broader.
const SEED_TRACKS: usize = 5;

impl AppShell {
    /// "Start radio": seeds a station from the **whole queue** (`app-radio`), fetches
    /// candidates from `services.radio`, ranks them here and appends the result to the
    /// user queue.
    ///
    /// Appended rather than loaded as a new context: nothing that is playing is
    /// interrupted, nothing already queued is thrown away, and the station appears right
    /// where the user is looking (the queue page's "Next in queue"). The filter is read
    /// *inside* the step, so a block or an AI-filter change made while TIDAL was
    /// answering still applies to what gets queued.
    pub(crate) fn start_radio(&mut self, cx: &mut Context<Self>) {
        let seed_tracks = radio_seed_tracks(&self.services.player.state());
        if seed_tracks.is_empty() {
            return;
        }
        self.player_error_dismissed = None;
        let seed = RadioSeed::from_queue(&seed_tracks);
        let source = self.services.radio.clone();
        let filter = self.services.filter.clone();
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let candidates = match source.candidates(seed.seed_tracks(SEED_TRACKS)).await {
                Ok(candidates) => candidates,
                Err(error) => {
                    tracing::warn!(error = %error, "no radio candidates for this queue");
                    return;
                }
            };
            let tracks = station(
                &seed,
                candidates,
                &filter.current(),
                StationLimits::default(),
            );
            if tracks.is_empty() {
                tracing::info!("every radio candidate was already queued or filtered out");
                return;
            }
            let _ = player.enqueue_last(tracks).await;
        });
        self.run_background_steps(vec![step], cx);
    }
}

/// The queue as one list for the seed, ending at the playhead: the tracks still to come
/// first, then everything up to and including the track playing now.
///
/// `app_radio::RadioSeed` weighs the *end* of the list most, so this is what makes the
/// track playing now and the ones just before it steer the station while the rest of the
/// queue still tints it — a playlist-aware seed rather than a last-track-only one. A
/// user-queue track that is playing is included (it is what the user is hearing); the
/// pending user queue is not (those are already queued, and the station must not simply
/// mirror them).
pub(crate) fn radio_seed_tracks(state: &PlayerState) -> Vec<Track> {
    let mut tracks = Vec::new();
    match state.queue_index {
        Some(index) if index < state.queue.len() => {
            tracks.extend(state.queue[index + 1..].iter().cloned());
            tracks.extend(state.queue[..=index].iter().cloned());
        }
        _ => tracks.extend(state.queue.iter().cloned()),
    }
    if let Some(playing) = &state.current_user_track {
        tracks.push(playing.clone());
    }
    tracks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracks(count: usize) -> Vec<Track> {
        app_fakes::build_tracks().into_iter().take(count).collect()
    }

    fn state_with(queue: Vec<Track>, index: Option<usize>) -> PlayerState {
        PlayerState {
            queue,
            queue_index: index,
            ..PlayerState::default()
        }
    }

    #[test]
    fn an_empty_queue_seeds_nothing() {
        assert!(radio_seed_tracks(&PlayerState::default()).is_empty());
    }

    #[test]
    fn the_track_playing_now_is_the_last_of_the_seed() {
        let queue = tracks(5);
        let state = state_with(queue.clone(), Some(2));
        let seed = radio_seed_tracks(&state);
        assert_eq!(seed.len(), 5, "the whole queue seeds the station");
        assert_eq!(
            seed.last().map(|track| track.id.clone()),
            Some(queue[2].id.clone())
        );
        let ids: Vec<&str> = seed.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                queue[3].id.as_str(),
                queue[4].id.as_str(),
                queue[0].id.as_str(),
                queue[1].id.as_str(),
                queue[2].id.as_str(),
            ],
            "what is still to come first, then up to the playhead"
        );
    }

    #[test]
    fn a_queue_with_no_playhead_seeds_in_its_own_order() {
        let queue = tracks(3);
        let seed = radio_seed_tracks(&state_with(queue.clone(), None));
        let ids: Vec<&str> = seed.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(
            ids,
            queue
                .iter()
                .map(|track| track.id.as_str())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_playing_user_queue_track_ends_the_seed() {
        let queue = tracks(3);
        let mut state = state_with(queue.clone(), Some(0));
        let playing = app_fakes::build_tracks()[6].clone();
        state.current_user_track = Some(playing.clone());
        let seed = radio_seed_tracks(&state);
        assert_eq!(seed.last().map(|track| track.id.clone()), Some(playing.id));
    }

    #[test]
    fn a_stale_playhead_past_the_end_still_seeds_the_whole_queue() {
        let queue = tracks(3);
        let seed = radio_seed_tracks(&state_with(queue.clone(), Some(9)));
        assert_eq!(seed.len(), queue.len());
    }
}
