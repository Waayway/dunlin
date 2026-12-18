//! `Core::real` — the wiring every shell but the desktop uses.
//!
//! Driven over `app-fakes` for the TIDAL half and `audio_engine::NullSink` for the audio
//! half, because `cargo test` may not touch the network, an account or a sound card. What
//! is real here is everything the phase 9g brief is actually about: the directories, the
//! settings file, the history database, the cover cache, the filter, the engine-backed
//! player and the first-run defaults.

use std::sync::Arc;

use app_core::{LoginState, QualityPreference};
use dunlin_core::{CatalogServices, Core, RealDefaults, RealDirs, RealParts, RealReport};

fn parts(dir: &std::path::Path, defaults: RealDefaults) -> RealParts {
    RealParts {
        dirs: RealDirs {
            files_dir: dir.join("files"),
            cache_dir: dir.join("cache"),
            audio_cache_dir: dir.join("audio-cache-dir"),
        },
        secrets: Arc::new(app_core::MemorySecretStore::default()),
        background: Arc::new(app_fakes::ImmediateRuntime),
        // A real engine with nowhere to put the audio: it decodes, it levels, it reports
        // positions, and nothing comes out. The closest thing to a phone this host has.
        sink_factory: Box::new(|_device| Box::new(audio_engine::sink::NullSink::new())),
        reporter: Arc::new(app_fakes::NoopPlayReporter),
        session: Arc::new(app_fakes::FakeSession::with_state(LoginState::LoggedIn {
            user: "Test User".to_string(),
        })),
        catalog: CatalogServices {
            catalog: Arc::new(app_fakes::FakeCatalog::new()),
            library: Arc::new(app_fakes::FakeLibrary::new()),
            lyrics: Arc::new(app_fakes::FakeLyrics::new()),
            radio: Arc::new(app_fakes::FakeRadio::new()),
            resolver: Arc::new(app_fakes::FakeStreamResolver::new()),
        },
        defaults,
    }
}

fn build(dir: &std::path::Path, defaults: RealDefaults) -> (Core, RealReport) {
    Core::real(parts(dir, defaults)).expect("the real wiring assembles")
}

fn defaults(quality: QualityPreference, allow_ai_tracks: bool) -> RealDefaults {
    RealDefaults {
        quality,
        allow_ai_tracks,
    }
}

#[test]
fn everything_lands_in_the_directories_it_was_given() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let (core, report) = build(dir.path(), defaults(QualityPreference::Max, false));

    assert!(report.settings_persisted);
    assert!(report.history_persisted);
    assert!(report.images_cached);
    assert!(matches!(report.login, LoginState::LoggedIn { .. }));

    assert!(dir.path().join("files/settings.json").is_file());
    assert!(dir.path().join("files/history.sqlite3").is_file());
    assert!(dir.path().join("cache/images").is_dir());
    // Nothing of the app's is written outside the two directories it was handed.
    let mut entries: Vec<_> = std::fs::read_dir(dir.path())
        .expect("the temp dir")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    entries.sort();
    assert_eq!(entries, vec!["cache".to_string(), "files".to_string()]);

    // And the whole app answers through it.
    assert!(
        !pollster::block_on(core.home())
            .expect("home")
            .shelves
            .is_empty()
    );
    assert!(pollster::block_on(core.library()).is_ok());
    assert!(pollster::block_on(core.history()).is_ok());
}

/// The defaults are defaults. A first run takes them; every run after it takes the
/// settings file, or a shell would silently reset the user's quality on every start.
#[test]
fn the_first_run_takes_the_defaults_and_later_runs_take_the_settings_file() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let (first, _) = build(dir.path(), defaults(QualityPreference::Low, true));
    assert_eq!(first.settings().quality, QualityPreference::Low);
    assert!(first.allow_ai_tracks());
    drop(first);

    let (second, _) = build(dir.path(), defaults(QualityPreference::Max, false));
    assert_eq!(
        second.settings().quality,
        QualityPreference::Low,
        "the second run overwrote the saved quality with its default"
    );
    assert!(
        second.allow_ai_tracks(),
        "the second run overwrote the saved AI choice with its default"
    );
}

/// Decision D4 is applied before the first catalogue call, exactly as on the desktop: a
/// core started with AI tracks off never hands one out as playable.
#[test]
fn the_ai_filter_is_live_from_the_first_call() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let (core, _) = build(dir.path(), defaults(QualityPreference::Max, false));
    assert!(!core.allow_ai_tracks());
    let album = pollster::block_on(core.album("album-analog-ghosts".to_string()))
        .expect("the AI-flagged fixture album");
    assert!(
        album.tracks.iter().all(|track| !track.ai),
        "an AI-tagged track survived the filter"
    );
}

/// A phone with no writable storage still has to play. Every on-disk feature degrades on
/// its own and the report says which one did.
#[test]
fn a_files_dir_that_is_a_file_degrades_instead_of_failing() {
    let dir = tempfile::tempdir().expect("a temp dir");
    std::fs::write(dir.path().join("files"), b"not a directory").expect("a file");

    let (core, report) = build(dir.path(), defaults(QualityPreference::Max, false));
    assert!(
        !report.settings_persisted,
        "settings cannot be written here"
    );
    assert!(
        !report.history_persisted,
        "no history database can be opened"
    );
    // The cache directory is fine, so covers still work: the three are independent.
    assert!(report.images_cached);

    // And the app is usable: the settings live in memory for this run, the history page
    // is empty, nothing panicked.
    assert!(pollster::block_on(core.home()).is_ok());
    assert_eq!(
        pollster::block_on(core.history())
            .expect("an empty history")
            .len(),
        0
    );
    assert!(pollster::block_on(core.set_allow_ai_tracks(true)).is_err());
}

#[test]
fn a_cache_dir_that_is_a_file_costs_covers_and_nothing_else() {
    let dir = tempfile::tempdir().expect("a temp dir");
    std::fs::write(dir.path().join("cache"), b"not a directory").expect("a file");

    let (core, report) = build(dir.path(), defaults(QualityPreference::Max, false));
    assert!(!report.images_cached);
    assert!(report.settings_persisted);
    assert!(report.history_persisted);
    assert!(pollster::block_on(core.home()).is_ok());
}

/// The player is the real engine, not `FakePlayer`: it starts idle, it takes a volume
/// position, and it answers a snapshot with no error on it.
#[test]
fn the_player_is_the_real_engine_and_starts_idle() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let (core, _) = build(dir.path(), defaults(QualityPreference::Max, false));
    let snapshot = core.player_state();
    assert_eq!(snapshot.error, None);
    assert_eq!(snapshot.position_ms, 0);
    assert!(pollster::block_on(core.set_volume_position(0.4)).is_ok());
}
