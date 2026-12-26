//! The settings that change what the backend returns, and the round trip through the
//! store the host supplied.

mod support;

use dunlin_core::dto::{BufferAhead, PlaySource, PlaybackStatus, Quality};
use dunlin_core::{Core, FacadeError};
use support::{AI_ALBUM, AI_TRACK_TITLE, SEED, run};

#[test]
fn the_ai_toggle_round_trips_and_changes_what_plays() {
    let core = Core::fake(SEED);
    assert!(!core.allow_ai_tracks(), "off out of the box (D4)");

    // Off: the track is findable and refused.
    let ai_track = run(core.search(AI_TRACK_TITLE.to_string()))
        .expect("search")
        .tracks
        .into_iter()
        .find(|track| track.title == AI_TRACK_TITLE)
        .expect("search still returns AI tracks");
    assert!(matches!(
        run(core.play(PlaySource::SingleTrack {
            id: ai_track.id.clone()
        })),
        Err(FacadeError::AiTrackBlocked { .. })
    ));

    // On: the setting is readable, persisted, and the very same call now plays.
    run(core.set_allow_ai_tracks(true)).expect("saved");
    assert!(core.allow_ai_tracks());
    assert!(core.settings().allow_ai_tracks, "and it is in the document");
    run(core.play(PlaySource::SingleTrack {
        id: ai_track.id.clone(),
    }))
    .expect("an AI track plays once the user asks for it");
    assert_eq!(core.player_state().status, PlaybackStatus::Playing);

    // And the album page, which was empty before, now has its tracks.
    assert_eq!(
        run(core.album(AI_ALBUM.to_string()))
            .expect("the page")
            .tracks
            .len(),
        5
    );

    // Off again: refused again, with no reload in between.
    run(core.set_allow_ai_tracks(false)).expect("saved");
    assert!(!core.allow_ai_tracks());
    assert!(matches!(
        run(core.play(PlaySource::SingleTrack { id: ai_track.id })),
        Err(FacadeError::AiTrackBlocked { .. })
    ));
    assert!(
        run(core.album(AI_ALBUM.to_string()))
            .expect("the page")
            .tracks
            .is_empty()
    );
}

#[test]
fn the_buffer_ahead_setting_round_trips_and_reaches_the_player() {
    let core = Core::fake(SEED);
    assert_eq!(core.buffer_ahead(), BufferAhead::Long, "D17: on by default");
    assert_eq!(core.settings().buffer_ahead, app_core::BufferAhead::Long);

    run(core.set_buffer_ahead(BufferAhead::Standard)).expect("saved");
    assert_eq!(core.buffer_ahead(), BufferAhead::Standard);
    assert_eq!(
        core.settings().buffer_ahead,
        app_core::BufferAhead::Standard,
        "and it is in the document"
    );

    run(core.set_buffer_ahead(BufferAhead::Long)).expect("saved");
    assert_eq!(core.buffer_ahead(), BufferAhead::Long);
}

#[test]
fn the_autoplay_setting_round_trips_and_reaches_the_player() {
    let core = Core::fake(SEED);
    assert!(core.autoplay(), "phase 25/D18: on by default");
    assert!(core.settings().autoplay);

    run(core.set_autoplay(false)).expect("saved");
    assert!(!core.autoplay());
    assert!(!core.settings().autoplay, "and it is in the document");

    run(core.set_autoplay(true)).expect("saved");
    assert!(core.autoplay());
}

#[test]
fn the_quality_setting_round_trips_and_reaches_the_player() {
    let core = Core::fake(SEED);
    assert_eq!(core.quality(), Quality::HiRes, "F-2: Max by default");
    assert_eq!(core.settings().quality, app_core::QualityPreference::Max);

    run(core.set_quality(Quality::Lossless)).expect("saved");
    assert_eq!(core.quality(), Quality::Lossless);
    assert_eq!(
        core.settings().quality,
        app_core::QualityPreference::Lossless,
        "and it is in the document"
    );

    run(core.set_quality(Quality::HiRes)).expect("saved");
    assert_eq!(core.quality(), Quality::HiRes);
}

#[test]
fn the_crossfade_setting_round_trips_and_reaches_the_player() {
    let core = Core::fake(SEED);
    assert_eq!(core.crossfade_secs(), 0, "F-24: off by default");

    run(core.set_crossfade_secs(6)).expect("saved");
    assert_eq!(core.crossfade_secs(), 6);
    assert_eq!(
        core.settings().crossfade_secs,
        app_core::CrossfadeSecs::new(6),
        "and it is in the document"
    );

    run(core.set_crossfade_secs(0)).expect("saved");
    assert_eq!(core.crossfade_secs(), 0);
}

#[test]
fn persisting_the_settings_is_not_an_error_against_the_hosts_store() {
    let core = Core::fake(SEED);
    core.persist_settings()
        .expect("the memory store accepts a save");
}

#[test]
fn the_defaults_the_facade_starts_from_are_the_apps_own() {
    let settings = Core::fake(SEED).settings();
    assert!(!settings.allow_ai_tracks, "D4");
    assert!(!settings.prefer_clean);
    assert!(settings.blocked_artists.is_empty());
    assert!(settings.blocked_tracks.is_empty());
}
