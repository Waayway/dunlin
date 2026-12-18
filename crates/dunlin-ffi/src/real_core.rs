//! Building a real core: the TIDAL half, the platform half, and what the two defaults do.
//!
//! The desktop's `real_services` (`crates/dunlin/src/main.rs`) is the template and this is
//! the same wiring with four substitutions, listed in the phase 9g report. Everything that
//! is not platform-specific lives in `dunlin_core::Core::real`.

use std::path::PathBuf;
use std::sync::Arc;

use app_core::{LoginState, PlayReporter, Session};
use dunlin_core::dto::Quality;
use dunlin_core::{CatalogServices, Core, RealDirs, RealParts, RealReport};

use crate::error::DunlinError;
use crate::foreign_sink::{ForeignPcmSink, SinkCounters};
use crate::real_config::{CoreConfig, CoreInfo};
use crate::runtime::CoreRuntime;
use crate::sink_callback::PcmSinkCallback;

/// The secret-store key the TIDAL session blob lives under.
///
/// Stable by contract: changing it signs every user out. It is the same string the
/// desktop's keyring entry uses (`open_default_store("dunlin", "tidal-session", …)`), so a
/// future "move a session between devices" feature has one name to look for.
const SESSION_KEY: &str = "tidal-session";

/// Assembles everything and hands back the facade plus what it chose.
pub(crate) fn build(
    config: &CoreConfig,
    secrets: Arc<dyn crate::SecretStoreCallback>,
    sink: Arc<dyn PcmSinkCallback>,
    runtime: &Arc<CoreRuntime>,
    counters: Arc<SinkCounters>,
) -> Result<(Core, CoreInfo), DunlinError> {
    let secrets = crate::secrets::ForeignSecretStore::wrap(secrets);
    // The session blob goes into the platform's secret store, not into a file of ours and
    // not into a keyring (there is none on a phone). `app_store` owns that adapter.
    let store = Arc::new(app_store::SecretSessionStore::new(
        secrets.clone(),
        SESSION_KEY,
    ));
    // Kotlin opens the sign-in page (a Custom Tab) from the login state's URL: the core must not
    // try to launch a browser, Android has no `xdg-open` and `SystemBrowserOpener` fails with ENOENT.
    let session = Arc::new(tidal_api::TidalSession::with_browser_opener(
        store,
        Box::new(tidal_api::HostOpensBrowser),
    ));
    // Local only — `tidal-api`'s `restore` makes no network call — so doing it here,
    // before the first frame, cannot block on a socket. A restored session then needs its
    // country code, which *is* a network call, so that one is detached exactly as the
    // desktop detaches it.
    let _ = pollster::block_on(session.restore());
    if matches!(session.state(), LoginState::LoggedIn { .. }) {
        let session = session.clone();
        runtime.spawn_detached(Box::pin(async move {
            let _ = session.refresh_country_code().await;
        }));
    }

    let handle = session.handle();
    let catalog = CatalogServices {
        catalog: Arc::new(tidal_api::TidalCatalog::new(handle.clone())),
        library: Arc::new(tidal_api::CachedLibrary::new(Arc::new(
            tidal_api::TidalLibrary::new(handle.clone()),
        ))),
        lyrics: Arc::new(tidal_api::TidalLyrics::new(handle.clone())),
        radio: Arc::new(tidal_api::TidalRadio::new(handle.clone())),
        resolver: Arc::new(tidal_api::TidalStreamResolver::new(handle.clone())),
    };
    // TIDAL's own play reporting needs a runtime handle of its own: it fires a report from
    // the engine's event thread, where nothing would poll a `BackgroundRuntime::run`
    // future. The scrobblers (Last.fm, ListenBrainz) stay off — see `RealParts::reporter`.
    let Some(handle_for_reports) = runtime.handle() else {
        // Unreachable: the runtime is only emptied by its own `Drop`, and this runs while
        // the constructor still owns it.
        return Err(DunlinError::Other {
            message: "the async runtime has shut down".to_string(),
        });
    };
    let reporter: Arc<dyn PlayReporter> = Arc::new(tidal_api::TidalPlayReporter::new(
        handle,
        handle_for_reports,
    ));

    let parts = RealParts {
        dirs: RealDirs {
            files_dir: PathBuf::from(&config.files_dir),
            cache_dir: PathBuf::from(&config.cache_dir),
            audio_cache_dir: PathBuf::from(&config.audio_cache_dir),
        },
        secrets,
        background: Arc::clone(runtime) as Arc<dyn app_core::BackgroundRuntime>,
        sink_factory: Box::new(ForeignPcmSink::factory(sink, counters)),
        reporter,
        session,
        catalog,
        defaults: dunlin_core::RealDefaults {
            quality: quality_preference(config.default_quality),
            allow_ai_tracks: config.allow_ai_tracks,
        },
    };
    let (core, report) = Core::real(parts).map_err(DunlinError::from)?;
    Ok((core, info(config, &report)))
}

/// The exported `Quality` is a *track's* quality; what the settings hold is the user's
/// preference. The four line up one for one, with `HiRes` meaning "whatever this track
/// offers, up to hi-res" — which is what `QualityPreference::Max` is.
fn quality_preference(quality: Quality) -> app_core::QualityPreference {
    match quality {
        Quality::HiRes => app_core::QualityPreference::Max,
        Quality::Lossless => app_core::QualityPreference::Lossless,
        Quality::High => app_core::QualityPreference::High,
        Quality::Normal => app_core::QualityPreference::Low,
    }
}

fn info(config: &CoreConfig, report: &RealReport) -> CoreInfo {
    CoreInfo {
        app_version: config.app_version.clone(),
        device_name: config.device_name.clone(),
        settings_persisted: report.settings_persisted,
        history_persisted: report.history_persisted,
        images_cached: report.images_cached,
        tls_root_store: match app_http::RootStore::platform_default() {
            app_http::RootStore::Bundled => "bundled".to_string(),
            app_http::RootStore::Platform => "platform".to_string(),
        },
        tls_root_count: match app_http::RootStore::platform_default() {
            app_http::RootStore::Bundled => app_http::bundled_root_count() as u32,
            // The platform store is the OS's and cannot be counted from here without
            // loading it; 0 means "not ours to count", which is why the store name is
            // reported beside it rather than the number alone.
            app_http::RootStore::Platform => 0,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    use app_core::{
        BoxFuture, CoreError, LoginState, QualityPreference, ResolvedStream, StreamSource, TrackId,
    };
    use dunlin_core::RealDefaults;
    use dunlin_core::dto::PlaySource;

    use super::*;
    use crate::sink_callback::SinkError;

    /// The fixture every `audio-engine` test plays, reached through this crate because the
    /// point here is the *sink*, and a synthetic tone is the cheapest decodable input that
    /// makes the engine write one.
    fn tone_url() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../audio-engine/tests/fixtures/tone_mono_44100.wav")
            .canonicalize()
            .expect("the audio-engine tone fixture");
        format!("file://{}", path.display())
    }

    /// Resolves every track to the tone fixture, so the engine really decodes and really
    /// writes. `app_fakes`' resolver answers a URL nothing can open, which would make the
    /// engine fail before it ever reached a sink.
    struct ToneResolver;

    impl app_core::StreamResolver for ToneResolver {
        fn resolve(
            &self,
            _track: TrackId,
            _preference: QualityPreference,
        ) -> BoxFuture<'_, Result<ResolvedStream, CoreError>> {
            Box::pin(async {
                Ok(ResolvedStream {
                    source: StreamSource::Url(tone_url()),
                    quality: app_core::Quality::Lossless,
                    codec: "pcm".to_string(),
                    sample_rate: Some(44_100),
                    bit_depth: Some(16),
                    replay_gain: None,
                })
            })
        }
    }

    /// A foreign sink that throws on its very first write, the way a Kotlin
    /// `AudioTrack.write` on a released track does.
    struct ThrowingSink {
        writes: AtomicU64,
    }

    impl PcmSinkCallback for ThrowingSink {
        fn open(&self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
            Ok(())
        }

        fn write(&self, _samples: Vec<f32>) -> Result<u32, SinkError> {
            self.writes.fetch_add(1, Ordering::Relaxed);
            // Exactly what UniFFI's generated scaffolding hands Rust when the foreign
            // implementation throws something that is not a `SinkError`.
            Err(SinkError::from(uniffi::UnexpectedUniFFICallbackError::new(
                "java.lang.IllegalStateException: AudioTrack write failed",
            )))
        }

        fn latency_ms(&self) -> Result<u32, SinkError> {
            Ok(0)
        }

        fn release(&self) -> Result<(), SinkError> {
            Ok(())
        }
    }

    fn core_with_sink(
        dir: &std::path::Path,
        sink: Arc<dyn PcmSinkCallback>,
        counters: Arc<SinkCounters>,
    ) -> Core {
        let parts = RealParts {
            dirs: RealDirs {
                files_dir: dir.join("files"),
                cache_dir: dir.join("cache"),
                audio_cache_dir: dir.join("audio-cache-dir"),
            },
            secrets: Arc::new(app_core::MemorySecretStore::default()),
            background: Arc::new(app_fakes::ImmediateRuntime),
            sink_factory: Box::new(ForeignPcmSink::factory(sink, counters)),
            reporter: Arc::new(app_fakes::NoopPlayReporter),
            session: Arc::new(app_fakes::FakeSession::with_state(LoginState::LoggedIn {
                user: "Test User".to_string(),
            })),
            catalog: CatalogServices {
                catalog: Arc::new(app_fakes::FakeCatalog::new()),
                library: Arc::new(app_fakes::FakeLibrary::new()),
                lyrics: Arc::new(app_fakes::FakeLyrics::new()),
                radio: Arc::new(app_fakes::FakeRadio::new()),
                resolver: Arc::new(ToneResolver),
            },
            defaults: RealDefaults {
                quality: QualityPreference::Max,
                allow_ai_tracks: false,
            },
        };
        let (core, _report) = Core::real(parts).expect("the real wiring assembles");
        core
    }

    /// The case the whole `SinkError::Callback` variant exists for: a foreign exception on
    /// the engine's playback thread must stop playback with a typed error in
    /// `PlayerSnapshot.error`, and must not panic, abort, or take the thread down.
    ///
    /// This is the full chain in one test — `ForeignPcmSink::write` → `EngineSinkError` →
    /// `EngineEvent::Error` → `PlayerState.error` → `PlayerSnapshot.error`.
    #[test]
    fn a_throwing_foreign_sink_stops_playback_with_an_error_in_the_snapshot() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let sink = Arc::new(ThrowingSink {
            writes: AtomicU64::new(0),
        });
        let counters = Arc::new(SinkCounters::default());
        let core = core_with_sink(dir.path(), sink.clone(), Arc::clone(&counters));

        let album = pollster::block_on(core.album("album-amber-static".to_string()))
            .expect("the fake album");
        pollster::block_on(core.play(PlaySource::Album {
            id: album.album.id.clone(),
            start_at: None,
        }))
        .expect("play is accepted: the failure happens on the audio thread, later");

        let deadline = Instant::now() + Duration::from_secs(5);
        let snapshot = loop {
            let snapshot = core.player_state();
            if snapshot.error.is_some() || Instant::now() >= deadline {
                break snapshot;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let message = snapshot
            .error
            .expect("the sink failure reached the snapshot");
        assert!(
            message.contains("AudioTrack write failed"),
            "the snapshot does not say what failed: {message}"
        );
        assert!(
            sink.writes.load(Ordering::Relaxed) >= 1,
            "the engine never wrote to the sink"
        );
        // Counted for the diagnostics screen, and the core is still answering: the engine
        // thread survived its sink throwing.
        assert!(counters.snapshot().errors >= 1);
        assert!(pollster::block_on(core.home()).is_ok());
    }

    /// A sink that accepts everything plays the tone through and the counters say so,
    /// which is the same path with the failure taken out — proof that the test above is
    /// failing for the reason it claims.
    #[test]
    fn an_accepting_foreign_sink_is_written_to_and_counted() {
        struct Accepting;

        impl PcmSinkCallback for Accepting {
            fn open(&self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
                Ok(())
            }

            fn write(&self, samples: Vec<f32>) -> Result<u32, SinkError> {
                Ok(samples.len() as u32)
            }

            fn latency_ms(&self) -> Result<u32, SinkError> {
                Ok(5)
            }

            fn release(&self) -> Result<(), SinkError> {
                Ok(())
            }
        }

        let dir = tempfile::tempdir().expect("a temp dir");
        let counters = Arc::new(SinkCounters::default());
        let core = core_with_sink(dir.path(), Arc::new(Accepting), Arc::clone(&counters));
        let album = pollster::block_on(core.album("album-amber-static".to_string()))
            .expect("the fake album");
        pollster::block_on(core.play(PlaySource::Album {
            id: album.album.id.clone(),
            start_at: None,
        }))
        .expect("play is accepted");

        let deadline = Instant::now() + Duration::from_secs(5);
        while counters.snapshot().samples_accepted == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let stats = counters.snapshot();
        assert!(stats.opens >= 1, "the sink was never opened");
        assert!(stats.samples_accepted > 0, "no samples reached the sink");
        assert_eq!(stats.errors, 0);
        assert_eq!(core.player_state().error, None);
    }
}
