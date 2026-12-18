//! `DunlinCore::real` from the outside — the constructor Kotlin calls.
//!
//! Over the *real* TIDAL services, which is safe and deliberate: nothing here is signed
//! in, `tidal-api`'s `restore` makes no network call, and every call that would need one
//! comes back as `NotSignedIn`. So these tests prove the three things this host can prove
//! about the real constructor — it assembles, it writes where it was told to, and it
//! degrades instead of failing — and claim nothing about TIDAL.
//!
//! The end-to-end audio path (a throwing foreign sink arriving in `PlayerSnapshot.error`)
//! is a unit test in `src/real_core.rs`, where the TIDAL half can be swapped for fakes.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dunlin_ffi::{
    CoreConfig, DunlinCore, DunlinError, PcmSinkCallback, SecretStoreCallback, SinkError,
};

/// A secret store with nothing in it, which is what a fresh install has.
struct EmptySecrets;

impl SecretStoreCallback for EmptySecrets {
    fn get(&self, _key: String) -> Result<Option<String>, DunlinError> {
        Ok(None)
    }

    fn set(&self, _key: String, _value: String) -> Result<(), DunlinError> {
        Ok(())
    }

    fn delete(&self, _key: String) -> Result<(), DunlinError> {
        Ok(())
    }
}

/// A sink that counts what it is asked to do, so a test can assert it is asked for
/// *nothing* until something plays.
#[derive(Default)]
struct CountingSink {
    calls: AtomicU64,
}

impl PcmSinkCallback for CountingSink {
    fn open(&self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn write(&self, _samples: Vec<f32>) -> Result<u32, SinkError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(0)
    }

    fn latency_ms(&self) -> Result<u32, SinkError> {
        Ok(0)
    }

    fn release(&self) -> Result<(), SinkError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

fn config(dir: &std::path::Path) -> CoreConfig {
    CoreConfig {
        files_dir: dir.join("files").to_string_lossy().to_string(),
        cache_dir: dir.join("cache").to_string_lossy().to_string(),
        audio_cache_dir: dir.join("audio-cache-dir").to_string_lossy().to_string(),
        app_version: "0.0.0-test".to_string(),
        device_name: "a build host with no phone".to_string(),
        default_quality: dunlin_core::dto::Quality::Lossless,
        allow_ai_tracks: false,
    }
}

#[test]
fn a_real_core_assembles_and_reports_what_it_chose() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let sink = Arc::new(CountingSink::default());
    let core = DunlinCore::real(config(dir.path()), Arc::new(EmptySecrets), sink.clone())
        .expect("the real core assembles");

    let info = core.info().expect("a real core has an info block");
    assert_eq!(info.app_version, "0.0.0-test");
    assert_eq!(info.device_name, "a build host with no phone");
    assert!(info.settings_persisted);
    assert!(info.history_persisted);
    assert!(info.images_cached);
    // This host is not Android, so the platform store is the right answer here. The
    // bundled set is what an Android build gets — see `app_http`'s own tests, which
    // exercise that policy on this same host.
    assert_eq!(info.tls_root_store, "platform");

    assert!(dir.path().join("files/settings.json").is_file());
    assert!(dir.path().join("files/history.sqlite3").is_file());
    assert!(dir.path().join("cache/images").is_dir());

    // Nothing is signed in and nothing was asked of the audio output.
    assert!(matches!(
        core.login_status(),
        dunlin_core::dto::LoginStatus::LoggedOut
    ));
    assert_eq!(sink.calls.load(Ordering::Relaxed), 0);
    let stats = core.audio_sink_stats();
    assert_eq!(stats.opens, 0);
    assert_eq!(stats.samples_accepted, 0);
    assert_eq!(stats.errors, 0);
    assert_eq!(stats.last_error, None);
}

/// A catalogue call with no session is a typed error, not a hang and not a panic. That is
/// the whole of what can be said about the real TIDAL services on a host with no account:
/// the wiring is there and it answers.
///
/// **It is not `NotSignedIn`**, and that is worth pinning down rather than wishing away.
/// `tidal-api`'s client handle tries a token refresh first, so what comes back is
/// `Other("No refresh token available, cannot refresh access token.")` — `tidlers`' own
/// sentence. A shell must therefore decide "is there a session?" from `login_status()`,
/// never from an error variant. Mapping it properly belongs in `tidal-api`, which this
/// phase does not own; see the phase 9g report.
#[test]
fn a_catalogue_call_without_a_session_is_a_typed_error() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let core = DunlinCore::real(
        config(dir.path()),
        Arc::new(EmptySecrets),
        Arc::new(CountingSink::default()),
    )
    .expect("the real core assembles");

    let error = pollster::block_on(core.home()).expect_err("there is no session");
    assert!(
        matches!(
            error,
            DunlinError::NotSignedIn { .. } | DunlinError::Other { .. }
        ),
        "unexpected error: {error:?}"
    );
    assert!(
        !error.to_string().is_empty(),
        "an error with no message has nothing for a shell to show"
    );
}

/// The brief's "fails cleanly with a bad dir" case. It does not fail: it comes up with
/// the affected features off and says so, which is the behaviour a phone needs. The
/// *constructor* only fails if the facade itself cannot be built.
#[test]
fn a_files_dir_that_is_a_file_comes_up_degraded_and_says_so() {
    let dir = tempfile::tempdir().expect("a temp dir");
    std::fs::write(dir.path().join("files"), b"not a directory").expect("a file");

    let core = DunlinCore::real(
        config(dir.path()),
        Arc::new(EmptySecrets),
        Arc::new(CountingSink::default()),
    )
    .expect("a bad directory is not a reason to refuse to start");
    let info = core.info().expect("an info block");
    assert!(!info.settings_persisted);
    assert!(!info.history_persisted);
    assert!(info.images_cached);
    // Still answering, still typed.
    assert!(
        pollster::block_on(core.history())
            .expect("an empty history")
            .is_empty()
    );
}

/// A fake core has no sink and no real wiring, and says so rather than inventing numbers.
#[test]
fn a_fake_core_has_no_info_and_no_sink() {
    let core = DunlinCore::fake(9).expect("a fake core");
    assert!(core.info().is_none());
    assert_eq!(core.audio_sink_stats().opens, 0);
    assert_eq!(
        core.network_stats().stalls,
        0,
        "a fake player reads no network at all"
    );
    assert_eq!(core.network_stats().waited_ms, 0);
}
