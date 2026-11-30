use std::sync::Arc;

use dunlin_core::Core;
use dunlin_core::dto::{
    AlbumDetail, ArtistDetail, HistoryEntry, HomeFeed, LibraryPage, LoginStatus, Lyrics,
    PlaySource, PlayerSnapshot, PlaylistDetail, RepeatMode, SearchResults, ShuffleMode, SleepTimer,
};

use crate::callbacks::{ForeignListener, PlayerListener, SubscriptionHandle};
use crate::error::DunlinError;
use crate::runtime::CoreRuntime;
use crate::secrets::{ForeignSecretStore, SecretStoreCallback};

/// The whole app, behind one object.
///
/// Every method maps onto exactly one member of the Android `Backend` interface (see the
/// phase 8c report's surface table), so a Kotlin `RustBackend : Backend` is a one-line
/// adapter per method. Nothing here holds logic of its own: it spawns the facade's call
/// onto the runtime it owns and converts the error.
#[derive(uniffi::Object)]
pub struct DunlinCore {
    core: Arc<Core>,
    runtime: Arc<CoreRuntime>,
}

#[uniffi::export]
impl DunlinCore {
    /// A core wired entirely from fakes: no network, no TIDAL account, no audio device.
    ///
    /// `seed` fixes the world (it is the Unix second the sample play history is laid out
    /// from), so two cores built with the same seed hold identical data. This is what an
    /// Android or iOS shell is developed and UI-tested against before there is a login —
    /// the same thing `dunlin --fake` is on the desktop.
    #[uniffi::constructor]
    pub fn fake(seed: u64) -> Result<Arc<Self>, DunlinError> {
        Ok(Arc::new(Self {
            core: Arc::new(Core::fake(seed)),
            runtime: Arc::new(CoreRuntime::new()?),
        }))
    }

    /// [`DunlinCore::fake`] with the platform's secret store wired in, which is the
    /// whole of phase 8e's Rust side: the shared core reads its tokens through
    /// `app_core::SecretStore` and on mobile the answers come out of the Keystore or the
    /// Keychain. Separate constructor because a fake core does not need one, and because
    /// this is the call that proves the callback works end to end.
    #[uniffi::constructor]
    pub fn fake_with_secret_store(
        seed: u64,
        secrets: Arc<dyn SecretStoreCallback>,
    ) -> Result<Arc<Self>, DunlinError> {
        let store = ForeignSecretStore::wrap(secrets);
        Ok(Arc::new(Self {
            core: Arc::new(Core::fake_with_secret_store(seed, store)),
            runtime: Arc::new(CoreRuntime::new()?),
        }))
    }

    // ---- catalogue ----

    pub async fn home(&self) -> Result<HomeFeed, DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.home().await }).await
    }

    pub async fn search(&self, query: String) -> Result<SearchResults, DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.search(query).await })
            .await
    }

    pub async fn album(&self, id: String) -> Result<AlbumDetail, DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.album(id).await }).await
    }

    pub async fn artist(&self, id: String) -> Result<ArtistDetail, DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.artist(id).await }).await
    }

    pub async fn playlist(&self, id: String) -> Result<PlaylistDetail, DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.playlist(id).await })
            .await
    }

    pub async fn library(&self) -> Result<LibraryPage, DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.library().await }).await
    }

    pub async fn history(&self) -> Result<Vec<HistoryEntry>, DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.history().await }).await
    }

    pub async fn lyrics(&self, track_id: String) -> Result<Lyrics, DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.lyrics(track_id).await })
            .await
    }

    pub async fn set_favorite(&self, track_id: String, favorite: bool) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_favorite(track_id, favorite).await })
            .await
    }

    // ---- playback ----

    /// The current snapshot, without waiting for the next push. Synchronous on purpose:
    /// it reads state the core already holds, and a shell needs it to render its first
    /// frame.
    pub fn player_state(&self) -> PlayerSnapshot {
        self.core.player_state()
    }

    /// Starts pushing snapshots to `listener` and returns the handle that stops it. The
    /// first snapshot arrives immediately, so a `Flow` built on this always emits once.
    pub fn subscribe(
        &self,
        listener: Arc<dyn PlayerListener>,
    ) -> Result<Arc<SubscriptionHandle>, DunlinError> {
        Core::subscribe(self.core.clone(), ForeignListener::wrap(listener))
            .map(SubscriptionHandle::new)
            .map_err(|error| DunlinError::Other {
                message: format!("could not start the player subscription: {error}"),
            })
    }

    pub async fn play(&self, source: PlaySource) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.play(source).await })
            .await
    }

    pub async fn resume(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.resume().await }).await
    }

    pub async fn pause(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.pause().await }).await
    }

    pub async fn seek(&self, position_ms: u64) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.seek(position_ms).await })
            .await
    }

    pub async fn next(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.next().await }).await
    }

    pub async fn previous(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.previous().await }).await
    }

    /// Appends to the user queue, which plays before the context continues.
    pub async fn enqueue(&self, track_ids: Vec<String>) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.enqueue(track_ids).await })
            .await
    }

    pub async fn remove_from_queue(&self, entry_id: String) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.remove_from_queue(entry_id).await })
            .await
    }

    pub async fn set_shuffle(&self, mode: ShuffleMode) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_shuffle(mode).await })
            .await
    }

    pub async fn set_repeat(&self, mode: RepeatMode) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_repeat(mode).await })
            .await
    }

    /// `position` is `0..1` along the volume curve, not a decibel value and not a gain.
    pub async fn set_volume_position(&self, position: f32) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_volume_position(position).await })
            .await
    }

    pub async fn set_sleep_timer(&self, timer: SleepTimer) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_sleep_timer(timer).await })
            .await
    }

    /// One step of the core's own clock, for a shell that does not hold a subscription
    /// (a `MediaSessionService` ticking its notification, say). A subscription drives
    /// this itself, so a shell that has one never needs to call it.
    pub fn tick(&self) -> PlayerSnapshot {
        self.core.pump(std::time::Instant::now()).snapshot
    }

    // ---- login ----

    pub fn login_status(&self) -> LoginStatus {
        self.core.login_status()
    }

    pub async fn start_login(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.start_login().await })
            .await
    }

    pub async fn start_device_login(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.start_device_login().await })
            .await
    }

    pub async fn finish_login(&self, redirect_url: String) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.finish_login(redirect_url).await })
            .await
    }

    pub async fn poll_device_login(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.poll_device_login().await })
            .await
    }

    pub async fn logout(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime.run(async move { core.logout().await }).await
    }

    pub async fn restore_session(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.restore_session().await })
            .await
    }

    // ---- settings that change what the backend returns ----

    pub fn allow_ai_tracks(&self) -> bool {
        self.core.allow_ai_tracks()
    }

    /// Decision D4. Changing it re-filters home, radio and every playable list from the
    /// next call on, with nothing to reload.
    pub async fn set_allow_ai_tracks(&self, allow: bool) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_allow_ai_tracks(allow).await })
            .await
    }
}
