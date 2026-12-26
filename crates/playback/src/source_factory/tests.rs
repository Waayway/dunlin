use super::*;

fn no_spool() -> Spool<'static> {
    Spool {
        dir: Path::new("/tmp/dunlin-source-factory-tests-unused"),
        ahead: BufferAhead::Standard,
    }
}

#[test]
fn an_unsupported_scheme_is_a_core_error_not_a_panic() {
    let result = build_source(
        &StreamSource::Url("ftp://example.com/track".to_string()),
        None,
        &no_spool(),
        None,
    );
    assert!(result.is_err());
}

#[test]
fn a_missing_file_is_a_core_error_not_a_panic() {
    let result = build_source(
        &StreamSource::Url("file:///no/such/file-ever.flac".to_string()),
        None,
        &no_spool(),
        None,
    );
    assert!(result.is_err());
}

fn fixture_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "playback-source-factory-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `BufferAhead::Standard` is specified to be byte-for-byte today's behaviour: this
/// proves the source factory builds the plain (non-spooling) source and nothing is
/// ever written to the spool directory at all.
#[test]
fn standard_buffer_ahead_spools_nothing() {
    let dir = fixture_dir("standard");
    let server = crate::dash_fixture::DashFixtureServer::start();
    let spool = Spool {
        dir: &dir,
        ahead: BufferAhead::Standard,
    };

    let (mut source, should_keep) =
        build_source(&StreamSource::Dash(server.stream()), None, &spool, None)
            .expect("open the dash fixture");
    assert!(should_keep.is_none(), "no cache write was requested");
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut source, &mut out).expect("read the fixture");
    assert!(
        !dir.exists() || std::fs::read_dir(&dir).unwrap().next().is_none(),
        "Standard must never create a spool file"
    );
}

/// `BufferAhead::Long` spools a DASH source the same way it does an HTTP one: a file
/// appears while it plays and disappears once the source is dropped.
#[test]
fn long_buffer_ahead_spools_a_dash_source_to_the_configured_directory() {
    let dir = fixture_dir("long");
    let server = crate::dash_fixture::DashFixtureServer::start();
    let spool = Spool {
        dir: &dir,
        ahead: BufferAhead::Long,
    };

    let (mut source, _should_keep) =
        build_source(&StreamSource::Dash(server.stream()), None, &spool, None)
            .expect("open the dash fixture");
    let mut head = [0u8; 16];
    std::io::Read::read_exact(&mut source, &mut head).expect("read a little");
    assert!(
        std::fs::read_dir(&dir).unwrap().next().is_some(),
        "Long must have created a spool file"
    );

    drop(source);
    assert!(
        std::fs::read_dir(&dir).unwrap().next().is_none(),
        "dropping the source must remove its spool file"
    );
}

/// `cache_write` forces full spooling even under `BufferAhead::Standard`, since there
/// is otherwise never a complete file to promote; reading the whole track through and
/// flipping `should_keep` before dropping it promotes it into the given cache instead
/// of deleting it.
#[test]
fn a_cache_write_request_spools_under_standard_and_promotes_on_drop_once_kept() {
    let dir = fixture_dir("cache-write");
    let server = crate::dash_fixture::DashFixtureServer::start();
    let spool = Spool {
        dir: &dir.join("spool"),
        ahead: BufferAhead::Standard,
    };
    let cache = Arc::new(audio_cache::AudioCache::open(dir.join("cache"), 1_000_000));

    let (mut source, should_keep) = build_source(
        &StreamSource::Dash(server.stream()),
        None,
        &spool,
        Some(CacheWrite {
            cache: &cache,
            track_id: "t1",
            quality: "lossless",
        }),
    )
    .expect("open the dash fixture");
    let should_keep = should_keep.expect("a cache write was requested");

    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut source, &mut out).expect("read the whole fixture");
    assert!(
        std::fs::read_dir(spool.dir).unwrap().next().is_some(),
        "cache_write must force spooling even under Standard"
    );

    should_keep.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(source);

    assert!(
        std::fs::read_dir(spool.dir).unwrap().next().is_none(),
        "the spool file is gone from the spool dir once promoted"
    );
    let hit = cache
        .lookup("t1")
        .expect("the track was promoted into the cache");
    assert_eq!(hit.quality, "lossless");
}

#[test]
fn a_dash_stream_maps_field_for_field_into_the_engines_own_type() {
    let stream = DashStream {
        init_url: "https://cdn.example/init.mp4".to_string(),
        segments: DashSegments::Template {
            template: "https://cdn.example/seg-$Number$.m4s".to_string(),
            start_number: 2,
            count: 3,
        },
        segment_durations: vec![std::time::Duration::from_millis(500)],
        total_duration: Some(std::time::Duration::from_millis(500)),
        sample_rate: Some(96_000),
    };
    let engine = to_engine_dash(&stream);
    assert_eq!(engine.init_url, stream.init_url);
    assert_eq!(
        engine.segments,
        EngineSegments::Template {
            template: "https://cdn.example/seg-$Number$.m4s".to_string(),
            start_number: 2,
            count: 3,
        }
    );
    assert_eq!(engine.segment_durations, stream.segment_durations);
    assert_eq!(engine.total_duration, stream.total_duration);
    assert_eq!(engine.sample_rate, Some(96_000));
}

#[test]
fn explicit_dash_segment_urls_survive_the_mapping() {
    let stream = DashStream {
        init_url: "https://cdn.example/init.mp4".to_string(),
        segments: DashSegments::Urls(vec!["https://cdn.example/a.m4s".to_string()]),
        segment_durations: vec![],
        total_duration: None,
        sample_rate: None,
    };
    assert_eq!(
        to_engine_dash(&stream).segments,
        EngineSegments::Urls(vec!["https://cdn.example/a.m4s".to_string()])
    );
}

#[test]
fn a_measurement_maps_both_ways_without_losing_anything() {
    let stored = app_core::TrackLoudness::new(-9.03, 0.5);
    let engine = to_engine_loudness(stored);
    assert_eq!(engine.integrated_lufs, -9.03);
    assert_eq!(engine.peak, 0.5);
    assert_eq!(to_core_loudness(engine), stored);
}

#[test]
fn a_track_gain_carries_the_tags_and_the_measurement_together() {
    let resolved = app_core::ResolvedStream {
        source: StreamSource::Url("file:///tone.flac".to_string()),
        quality: app_core::Quality::Lossless,
        codec: "flac".to_string(),
        sample_rate: Some(44_100),
        bit_depth: Some(16),
        replay_gain: Some(ReplayGainTags {
            track_gain_db: Some(-4.59),
            track_peak: Some(0.94),
            album_gain_db: None,
            album_peak: None,
        }),
    };
    let gain = to_track_gain(&resolved, Some(app_core::TrackLoudness::new(-9.0, 0.5)));
    assert_eq!(gain.tags.and_then(|tags| tags.track_gain_db), Some(-4.59));
    assert_eq!(gain.measured.map(|m| m.integrated_lufs), Some(-9.0));

    // An untagged track with nothing measured is the engine's "know nothing" case.
    let bare = app_core::ResolvedStream {
        replay_gain: None,
        ..resolved
    };
    assert_eq!(to_track_gain(&bare, None), TrackGain::default());
}

#[test]
fn gain_tags_map_field_for_field() {
    let tags = ReplayGainTags {
        track_gain_db: Some(-4.59),
        track_peak: Some(0.94),
        album_gain_db: None,
        album_peak: None,
    };
    let gain = to_engine_gain(tags);
    assert_eq!(gain.track_gain_db, Some(-4.59));
    assert_eq!(gain.track_peak, Some(0.94));
    assert_eq!(gain.album_gain_db, None);
    assert_eq!(gain.album_peak, None);
}
