//! Every exported function, called from Rust through the same types the generated
//! bindings use.
//!
//! This is the test the master plan asks for ("a Rust test calls every exported function
//! through the generated surface where possible"). It cannot run *Kotlin* — that needs a
//! JVM and the generated bindings, which `scripts/gen-bindings.sh` produces and
//! `docs/android-core-build.md` documents — but it does exercise the exact object,
//! records, enums, error and callback interfaces UniFFI exports, so a signature that
//! would not work from Kotlin does not compile here either.

use std::sync::{Arc, Mutex};

use dunlin_core::dto::{
    AudioCacheLimit, AudioCacheSettings, BufferAhead, EqEditTarget, EqPreset, EqualizerSettings,
    LoginStatus, OutputInfo, OutputKind, PlaySource, PlaybackStatus, PlayerSnapshot, Quality,
    RepeatMode, ShuffleMode, SleepTimer,
};
use dunlin_ffi::{DunlinCore, DunlinError, PlayerListener, SecretStoreCallback};

const SEED: u64 = 1_700_000_000;
const ALBUM: &str = "album-amber-static";
const AI_TRACK_TITLE: &str = "Tape Hiss";

/// A listener that keeps what it was pushed, which is all a `Flow` on the Kotlin side
/// does with it.
#[derive(Default)]
struct Collector {
    seen: Mutex<Vec<PlayerSnapshot>>,
}

impl PlayerListener for Collector {
    fn on_state(&self, snapshot: PlayerSnapshot) {
        self.seen.lock().expect("test mutex").push(snapshot);
    }
}

/// An in-memory stand-in for the Android Keystore / Apple Keychain.
#[derive(Default)]
struct MemoryKeystore {
    held: Mutex<Vec<(String, String)>>,
}

impl SecretStoreCallback for MemoryKeystore {
    fn get(&self, key: String) -> Result<Option<String>, DunlinError> {
        Ok(self
            .held
            .lock()
            .expect("test mutex")
            .iter()
            .find(|(held, _)| held == &key)
            .map(|(_, value)| value.clone()))
    }

    fn set(&self, key: String, value: String) -> Result<(), DunlinError> {
        self.held.lock().expect("test mutex").push((key, value));
        Ok(())
    }

    fn delete(&self, key: String) -> Result<(), DunlinError> {
        self.held
            .lock()
            .expect("test mutex")
            .retain(|(held, _)| held != &key);
        Ok(())
    }
}

#[tokio::test]
async fn every_exported_catalogue_call_answers() {
    let core = DunlinCore::fake(SEED).expect("the fake core starts");

    let home = core.home().await.expect("home");
    assert!(!home.shelves.is_empty());

    let results = core
        .search(AI_TRACK_TITLE.to_string())
        .await
        .expect("search");
    assert_eq!(results.query, AI_TRACK_TITLE);
    assert!(results.tracks.iter().any(|track| track.ai));

    let album = core.album(ALBUM.to_string()).await.expect("album");
    assert_eq!(album.tracks.len(), 5);

    let artist = core
        .artist(album.album.artist_id.clone())
        .await
        .expect("artist");
    assert!(!artist.top_tracks.is_empty());

    let library = core.library().await.expect("library");
    let playlist = core
        .playlist(library.playlists[0].id.clone())
        .await
        .expect("playlist");
    assert!(!playlist.tracks.is_empty());

    assert!(!core.history().await.expect("history").is_empty());

    let lyrics = core
        .lyrics(album.tracks[0].id.clone())
        .await
        .expect("lyrics");
    assert_eq!(lyrics.track_id, album.tracks[0].id);

    core.set_favorite(album.tracks[0].id.clone(), true)
        .await
        .expect("set_favorite");
}

#[tokio::test]
async fn every_exported_transport_call_answers() {
    let core = DunlinCore::fake(SEED).expect("the fake core starts");
    let album = core.album(ALBUM.to_string()).await.expect("album");

    core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    })
    .await
    .expect("play");
    assert_eq!(core.player_state().status, PlaybackStatus::Playing);

    core.pause().await.expect("pause");
    core.resume().await.expect("resume");
    core.seek(10_000).await.expect("seek");
    core.next().await.expect("next");
    core.previous().await.expect("previous");

    let entry = core.player_state().context_queue[0].entry_id.clone();
    core.jump_to(entry).await.expect("jump_to");

    core.enqueue(vec![album.tracks[4].id.clone()])
        .await
        .expect("enqueue");
    let entry = core.player_state().user_queue[0].entry_id.clone();
    core.remove_from_queue(entry)
        .await
        .expect("remove_from_queue");

    core.enqueue(vec![album.tracks[3].id.clone()])
        .await
        .expect("enqueue");
    core.clear_user_queue().await.expect("clear_user_queue");

    core.enqueue_next(vec![album.tracks[2].id.clone()])
        .await
        .expect("enqueue_next");

    let library = core.library().await.expect("library");
    core.add_tracks_to_playlist(
        library.playlists[0].id.clone(),
        vec![album.tracks[1].id.clone()],
    )
    .await
    .expect("add_tracks_to_playlist");

    for mode in [
        ShuffleMode::Tracks,
        ShuffleMode::AlbumRuns,
        ShuffleMode::ArtistRuns,
        ShuffleMode::Off,
    ] {
        core.set_shuffle(mode).await.expect("set_shuffle");
    }
    for mode in [RepeatMode::All, RepeatMode::One, RepeatMode::Off] {
        core.set_repeat(mode).await.expect("set_repeat");
    }

    core.set_volume_position(0.4)
        .await
        .expect("set_volume_position");
    assert!((core.player_state().volume_position - 0.4).abs() < 1e-3);

    for timer in SleepTimer::PRESETS {
        core.set_sleep_timer(timer).await.expect("set_sleep_timer");
    }
    core.set_sleep_timer(SleepTimer::Off)
        .await
        .expect("cancels");

    // `tick` is what a shell without a subscription drives the core with.
    assert_eq!(core.tick().status, core.player_state().status);

    assert_eq!(
        core.player_state().speed,
        1.0,
        "F-24: normal out of the box"
    );
    core.set_speed(1.25).await.expect("set_speed");
    assert_eq!(core.player_state().speed, 1.25);

    assert_eq!(
        core.player_state().context_queue[0].origin,
        dunlin_core::dto::QueueOrigin::Context,
        "F-17: the fixture album has no autoplay tail"
    );
}

#[tokio::test]
async fn every_exported_login_and_settings_call_answers() {
    let core = DunlinCore::fake(SEED).expect("the fake core starts");

    assert_eq!(core.login_status(), LoginStatus::LoggedOut);
    core.restore_session().await.expect("restore_session");
    core.start_login().await.expect("start_login");
    core.finish_login("dunlin://callback?code=fake".to_string())
        .await
        .expect("finish_login");
    core.logout().await.expect("logout");
    core.start_device_login().await.expect("start_device_login");
    core.poll_device_login().await.expect("poll_device_login");
    assert!(matches!(core.login_status(), LoginStatus::LoggedIn { .. }));

    assert!(!core.allow_ai_tracks(), "off out of the box (D4)");
    core.set_allow_ai_tracks(true)
        .await
        .expect("set_allow_ai_tracks");
    assert!(core.allow_ai_tracks());

    assert_eq!(core.buffer_ahead(), BufferAhead::Long, "D17: on by default");
    core.set_buffer_ahead(BufferAhead::Standard)
        .await
        .expect("set_buffer_ahead");
    assert_eq!(core.buffer_ahead(), BufferAhead::Standard);

    assert_eq!(core.quality(), Quality::HiRes, "F-2: Max by default");
    core.set_quality(Quality::Lossless)
        .await
        .expect("set_quality");
    assert_eq!(core.quality(), Quality::Lossless);

    let off = core.audio_cache();
    assert!(!off.enabled, "D17/phase 22b: off by default");
    let on = AudioCacheSettings {
        enabled: true,
        limit: AudioCacheLimit::TenGb,
    };
    core.set_audio_cache(on).await.expect("set_audio_cache");
    assert_eq!(core.audio_cache(), on);

    let usage = core.audio_cache_usage();
    assert_eq!(usage.usage_bytes, 0, "a fake core has no cache on disk");
    assert_eq!(usage.entry_count, 0);
    core.clear_audio_cache().await.expect("clear_audio_cache");

    assert_eq!(core.crossfade_secs(), 0, "F-24: off by default");
    core.set_crossfade_secs(6)
        .await
        .expect("set_crossfade_secs");
    assert_eq!(core.crossfade_secs(), 6);
}

#[tokio::test]
async fn the_player_listener_is_pushed_snapshots_until_it_is_cancelled() {
    let core = DunlinCore::fake(SEED).expect("the fake core starts");
    let collector = Arc::new(Collector::default());
    let handle = core
        .subscribe(collector.clone())
        .expect("a thread is available");

    core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    })
    .await
    .expect("play");

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if collector
            .seen
            .lock()
            .expect("test mutex")
            .iter()
            .any(|snapshot| snapshot.status == PlaybackStatus::Playing)
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(
        collector
            .seen
            .lock()
            .expect("test mutex")
            .iter()
            .any(|snapshot| snapshot.status == PlaybackStatus::Playing),
        "a subscription pushes the playing snapshot"
    );

    handle.cancel();
    handle.cancel();
}

/// The AI refusal, as it reads across the FFI: a typed error whose message is what
/// `BackendResult.Failed(message)` shows.
#[tokio::test]
async fn an_ai_track_is_refused_with_a_typed_error_that_names_it() {
    let core = DunlinCore::fake(SEED).expect("the fake core starts");
    let track = core
        .search(AI_TRACK_TITLE.to_string())
        .await
        .expect("search")
        .tracks
        .into_iter()
        .find(|track| track.title == AI_TRACK_TITLE)
        .expect("search still returns AI tracks (D4)");

    let error = core
        .play(PlaySource::SingleTrack { id: track.id })
        .await
        .expect_err("an AI track does not play while they are off");
    assert!(matches!(error, DunlinError::AiTrackBlocked { .. }));
    assert!(
        error.to_string().contains(AI_TRACK_TITLE),
        "the message names the track: {error}"
    );
}

#[tokio::test]
async fn every_exported_equalizer_call_answers() {
    let core = DunlinCore::fake(SEED).expect("the fake core starts");

    assert!(core.output_profiles().is_empty(), "none out of the box");
    let default = core.default_equalizer();
    assert_eq!(core.effective_equalizer(), default, "no output known yet");

    let car = OutputInfo {
        key: "car".to_string(),
        label: "My Car".to_string(),
        kind: OutputKind::Car,
    };
    core.create_output_profile(car.clone())
        .await
        .expect("create_output_profile");
    let profiles = core.output_profiles();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].key, "car");
    assert_eq!(
        profiles[0].settings, default,
        "a fresh profile starts as a copy of the default"
    );

    let target = EqEditTarget::Output {
        key: "car".to_string(),
    };
    let edited = EqualizerSettings {
        preset: EqPreset::Rock,
        ..core.target_equalizer(target.clone())
    };
    core.set_target_equalizer(target.clone(), edited.clone())
        .await
        .expect("set_target_equalizer");
    assert_eq!(core.target_equalizer(target).preset, EqPreset::Rock);
    assert_eq!(
        core.default_equalizer(),
        default,
        "editing the output's profile must not touch the default"
    );

    core.set_active_output(Some(car));
    assert_eq!(
        core.effective_equalizer().preset,
        EqPreset::Rock,
        "the current output's own profile is now what plays"
    );

    core.set_active_output(None);
    assert_eq!(core.effective_equalizer(), default);

    core.remove_output_profile("car".to_string())
        .await
        .expect("remove_output_profile");
    assert!(core.output_profiles().is_empty());

    let curve = core.eq_response_curve(default.clone(), 48_000, 32);
    assert_eq!(curve.len(), 32);
    assert!(curve.iter().all(|db| *db == 0.0), "a flat curve is flat");
    assert_eq!(core.eq_peak_boost_db(default.clone()), 0.0);
    assert_eq!(core.eq_auto_preamp_db(default), 0.0);
}

/// F-12/F-16: every label/format method, which (unlike a free function) a `FakeCore` on
/// the JVM side can answer with no native library loaded, the same as everything else.
#[tokio::test]
async fn every_label_and_format_call_answers() {
    use dunlin_core::dto::{AudioCacheLimit, BandKind, BufferAhead, EqPreset, OutputKind, Quality};

    let core = DunlinCore::fake(SEED).expect("the fake core starts");

    assert_eq!(core.quality_label(Quality::HiRes), "HI-RES");
    assert_eq!(
        core.audio_cache_limit_label(AudioCacheLimit::FiveGb),
        "5 GB"
    );
    assert_eq!(core.buffer_ahead_label(BufferAhead::Long), "Long");
    assert_eq!(core.band_kind_label(BandKind::LowShelf), "Low shelf");
    assert!(core.band_kind_uses_gain(BandKind::Peak));
    assert!(!core.band_kind_uses_gain(BandKind::LowPass));
    assert_eq!(core.eq_preset_label(EqPreset::Rock), "Rock");
    assert_eq!(core.output_kind_label(OutputKind::Bluetooth), "Bluetooth");
    assert_eq!(core.format_duration_secs(3_753), "1:02:33");
    assert_eq!(core.format_bytes(5 * 1024 * 1024), "5 MB");
}

#[tokio::test]
async fn the_secret_store_callback_is_adapted_to_the_cores_own_trait() {
    let keystore = Arc::new(MemoryKeystore::default());
    let core =
        DunlinCore::fake_with_secret_store(SEED, keystore.clone()).expect("the fake core starts");

    // The core works the same way with a foreign store behind it.
    assert!(!core.home().await.expect("home").shelves.is_empty());

    // And the adapter really reaches the foreign side.
    keystore
        .set("integrations.listenbrainz".to_string(), "token".to_string())
        .expect("set");
    assert_eq!(
        keystore
            .get("integrations.listenbrainz".to_string())
            .expect("get"),
        Some("token".to_string())
    );
    keystore
        .delete("integrations.listenbrainz".to_string())
        .expect("delete");
    assert_eq!(
        keystore
            .get("integrations.listenbrainz".to_string())
            .expect("get"),
        None
    );
}
