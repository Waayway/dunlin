use std::sync::Arc;

use app_core::{FilterState, FilteredCatalog, LoginState, PlayReporter, Services};
use app_fakes::{
    FakeCatalog, FakeDevices, FakeIntegrations, FakeLibrary, FakeLyrics, FakePlayer,
    FakePlayerSettings, FakeRadio, FakeSession, FakeStreamResolver, ImmediateRuntime,
    NoopPlayReporter, fake_history, image_loader,
};
use app_settings::{MemoryStore, SettingsHub};

use crate::config::CoreConfig;
use crate::core::Core;

impl Core {
    /// A whole app wired entirely from `app-fakes`: no network, no TIDAL account, no
    /// audio device and no disk.
    ///
    /// `seed` is the fake clock: it is the Unix second the sample play history is laid
    /// out relative to, so two `Core::fake(7)` instances hold byte-identical data. (The
    /// fakes read no clock of their own once that is supplied, and the fake catalog,
    /// library and lyrics are fixtures.) Picking a seed is therefore picking a world,
    /// which is what makes the headless suite in `tests/` deterministic.
    ///
    /// Not `#[cfg(test)]`: the FFI exports it (`DunlinCore.fake(seed)`) so an Android or
    /// iOS shell can be developed, screenshotted and UI-tested against a real Rust core
    /// with no account at all — the same thing `dunlin --fake` does on the desktop.
    ///
    /// There is no `AudioSink` here at all, not even a `NullSink`: `FakePlayer` is a
    /// state machine with no engine behind it. A headless *real* wiring (one that
    /// actually decodes) is [`Core::new`] with `audio_engine`'s null sink in the
    /// `sink_factory`, which is a different thing and not what the tests need.
    pub fn fake(seed: u64) -> Self {
        Self::fake_parts(seed, Arc::new(NoopPlayReporter), memory_secrets())
    }

    /// [`Core::fake`] with the host's secret store wired in. The one constructor a
    /// mobile shell needs before it can log in: everything else about the fake world is
    /// unchanged, but a token written during the session really goes to the Keystore or
    /// the Keychain through the FFI's callback (phase 8e).
    pub fn fake_with_secret_store(seed: u64, secrets: Arc<dyn app_core::SecretStore>) -> Self {
        Self::fake_parts(seed, Arc::new(NoopPlayReporter), secrets)
    }

    /// [`Core::fake`] with the play reporter supplied, so a test can watch the scrobble
    /// hook being called. The only reason this is separate: the reporter is the one
    /// service a fake cannot usefully stand in for, because *being called* is the whole
    /// observable behaviour.
    pub fn fake_with_reporter(seed: u64, reporter: Arc<dyn PlayReporter>) -> Self {
        Self::fake_parts(seed, reporter, memory_secrets())
    }

    /// The one place the fake wiring is built; the three public constructors differ only
    /// in the reporter and the secret store they hand it.
    fn fake_parts(
        seed: u64,
        reporter: Arc<dyn PlayReporter>,
        secrets: Arc<dyn app_core::SecretStore>,
    ) -> Self {
        let filter = Arc::new(FilterState::default());
        let services = Services {
            catalog: FilteredCatalog::wrap(Arc::new(FakeCatalog::new()), filter.clone()),
            library: Arc::new(FakeLibrary::new()),
            player: Arc::new(FakePlayer::new()),
            session: Arc::new(FakeSession::with_state(LoginState::LoggedOut)),
            background: Arc::new(ImmediateRuntime),
            resolver: Arc::new(FakeStreamResolver::new()),
            images: image_loader(),
            lyrics: Arc::new(FakeLyrics::new()),
            history: fake_history(seed),
            player_settings: Arc::new(FakePlayerSettings::new()),
            devices: Arc::new(FakeDevices::new()),
            integrations: Arc::new(FakeIntegrations::default()),
            radio: Arc::new(FakeRadio::new()),
            filter,
        };
        let config = CoreConfig {
            // `MemoryStore`, so a fake core touches no settings file: the defaults
            // (AI tracks off, D4) are what it starts from, every time.
            settings: Arc::new(SettingsHub::load(Box::new(MemoryStore::new()))),
            secrets,
            reporter,
        };
        Self::new(config, services)
    }
}

/// An in-memory secret store: a fake core keeps no secret anywhere a later run (or
/// another process) could read.
fn memory_secrets() -> Arc<dyn app_core::SecretStore> {
    Arc::new(app_core::MemorySecretStore::default())
}
