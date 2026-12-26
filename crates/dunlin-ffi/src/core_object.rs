use std::sync::Arc;

use dunlin_core::Core;
use dunlin_core::dto::{
    AlbumDetail, ArtistDetail, AudioCacheLimit, AudioCacheSettings, AudioCacheUsage, BandKind,
    BufferAhead, EqEditTarget, EqPoint, EqPreset, EqualizerSettings, HistoryEntry, HomeFeed,
    LibraryPage, LoginStatus, Lyrics, NetworkStats, OutputInfo, OutputKind, OutputProfile,
    PlaySource, PlayerSnapshot, PlaylistDetail, Quality, RepeatMode, SearchResults, ShuffleMode,
    SleepTimer,
};

use crate::callbacks::{ForeignListener, PlayerListener, SubscriptionHandle};
use crate::error::DunlinError;
use crate::foreign_sink::SinkCounters;
use crate::real_config::{CoreConfig, CoreInfo};
use crate::real_core;
use crate::runtime::CoreRuntime;
use crate::secrets::{ForeignSecretStore, SecretStoreCallback};
use crate::sink_callback::PcmSinkCallback;
use crate::sink_stats::SinkStats;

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
    /// The audio-output counters, shared with every sink the engine builds. `None` for a
    /// fake core: `FakePlayer` is a state machine with no engine and no sink behind it.
    sink: Option<Arc<SinkCounters>>,
    /// What the real wiring chose. `None` for a fake core.
    info: Option<CoreInfo>,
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
            sink: None,
            info: None,
        }))
    }

    /// The real app: a real TIDAL session restored from the platform's secret store, the
    /// real catalogue, library, lyrics, radio and stream resolver, the local play history
    /// and cover cache in the directories `config` names, and the audio engine writing
    /// PCM into `sink`.
    ///
    /// Three arguments and no more, because everything else is either in `config` (and
    /// non-secret) or behind one of the two callbacks. In particular **no TIDAL client id
    /// or secret**: those live inside the `tidlers` dependency, compiled in, exactly as
    /// they are on the desktop — there is nothing for an Android build to supply and
    /// nothing of TIDAL's in this repository.
    ///
    /// Fails only if the facade itself cannot be assembled. A missing or unwritable
    /// directory is **not** a failure: the core comes up with the affected feature off and
    /// says so in [`DunlinCore::info`], because a phone with a full disk should still
    /// play. A `files_dir` that is not a directory at all is the case
    /// `tests/real_core.rs` pins down.
    ///
    /// Call `restore_session()`/`login_status()` straight after to decide whether to show
    /// a login screen; the constructor has already restored whatever was saved (locally,
    /// with no network call).
    #[uniffi::constructor]
    pub fn real(
        config: CoreConfig,
        secrets: Arc<dyn SecretStoreCallback>,
        sink: Arc<dyn PcmSinkCallback>,
    ) -> Result<Arc<Self>, DunlinError> {
        let runtime = Arc::new(CoreRuntime::new()?);
        let counters = Arc::new(SinkCounters::default());
        let (core, info) =
            real_core::build(&config, secrets, sink, &runtime, Arc::clone(&counters))?;
        Ok(Arc::new(Self {
            core: Arc::new(core),
            runtime,
            sink: Some(counters),
            info: Some(info),
        }))
    }

    /// What the real wiring chose: the version and device name it was given, which of the
    /// three on-disk features came up, and which certificate authorities HTTPS trusts.
    /// `None` for a fake core, which chose none of it.
    pub fn info(&self) -> Option<CoreInfo> {
        self.info.clone()
    }

    /// What the foreign audio output has done so far. All zeroes for a fake core, which
    /// has no sink at all.
    pub fn audio_sink_stats(&self) -> SinkStats {
        match &self.sink {
            Some(counters) => counters.snapshot(),
            None => SinkStats {
                opens: 0,
                samples_accepted: 0,
                short_writes: 0,
                errors: 0,
                last_error: None,
            },
        }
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
            sink: None,
            info: None,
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

    /// Inserts ahead of the user queue's own order — "Play next" in the track menu.
    pub async fn enqueue_next(&self, track_ids: Vec<String>) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.enqueue_next(track_ids).await })
            .await
    }

    /// The track menu's "Add to playlist".
    pub async fn add_tracks_to_playlist(
        &self,
        playlist_id: String,
        track_ids: Vec<String>,
    ) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.add_tracks_to_playlist(playlist_id, track_ids).await })
            .await
    }

    pub async fn remove_from_queue(&self, entry_id: String) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.remove_from_queue(entry_id).await })
            .await
    }

    /// Starts playing the queue entry a shell named by its snapshot `entry_id`, keeping
    /// the rest of both queues intact.
    pub async fn jump_to(&self, entry_id: String) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.jump_to(entry_id).await })
            .await
    }

    /// Empties the user queue, leaving the context queue untouched.
    pub async fn clear_user_queue(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.clear_user_queue().await })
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

    /// How much the network side has had to wait since the player started — the
    /// counterpart to [`DunlinCore::audio_sink_stats`], for the other half of a
    /// diagnostics screen's buffering line. All zero for a fake core.
    pub fn network_stats(&self) -> NetworkStats {
        self.core.network_stats()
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

    // ---- equalizer ----

    /// The curve actually playing right now.
    pub fn effective_equalizer(&self) -> EqualizerSettings {
        self.core.effective_equalizer()
    }

    /// `Settings::equalizer`, whatever is or is not currently overridden.
    pub fn default_equalizer(&self) -> EqualizerSettings {
        self.core.default_equalizer()
    }

    /// Every output with its own profile — the "outputs with their own EQ" list, and
    /// (with `Default`, always valid) the full set of editable targets.
    pub fn output_profiles(&self) -> Vec<OutputProfile> {
        self.core.output_profiles()
    }

    /// What an editor open on `target` should show.
    pub fn target_equalizer(&self, target: EqEditTarget) -> EqualizerSettings {
        self.core.target_equalizer(target)
    }

    pub async fn set_target_equalizer(
        &self,
        target: EqEditTarget,
        settings: EqualizerSettings,
    ) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_target_equalizer(target, settings).await })
            .await
    }

    /// "Use a separate EQ for \<output\>".
    pub async fn create_output_profile(&self, output: OutputInfo) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.create_output_profile(output).await })
            .await
    }

    /// "Use the default EQ for \<output\>".
    pub async fn remove_output_profile(&self, key: String) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.remove_output_profile(key).await })
            .await
    }

    /// Called from the platform's output-route callback (Android's `AudioManager`).
    /// Synchronous: live state, nothing to persist.
    pub fn set_active_output(&self, output: Option<OutputInfo>) {
        self.core.set_active_output(output);
    }

    /// The response curve `settings` draws, at `count` log-spaced frequencies across the
    /// audible range, at `sample_rate`.
    pub fn eq_response_curve(
        &self,
        settings: EqualizerSettings,
        sample_rate: u32,
        count: u32,
    ) -> Vec<f64> {
        self.core.eq_response_curve(settings, sample_rate, count)
    }

    /// The points `settings` resolves to — a named preset's own, or the custom curve.
    /// What a graph draws one handle per.
    pub fn eq_points(&self, settings: EqualizerSettings) -> Vec<EqPoint> {
        self.core.eq_points(settings)
    }

    /// The bands' own loudest point, in dB.
    pub fn eq_peak_boost_db(&self, settings: EqualizerSettings) -> f64 {
        self.core.eq_peak_boost_db(settings)
    }

    /// The one-click "auto preamp" answer for `settings`.
    pub fn eq_auto_preamp_db(&self, settings: EqualizerSettings) -> f32 {
        self.core.eq_auto_preamp_db(settings)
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

    /// Phase 25/D18. On out of the box.
    pub fn autoplay(&self) -> bool {
        self.core.autoplay()
    }

    /// Takes effect from the next queue end on.
    pub async fn set_autoplay(&self, enabled: bool) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_autoplay(enabled).await })
            .await
    }

    /// D17/phase 22a. `Long` out of the box.
    pub fn buffer_ahead(&self) -> BufferAhead {
        self.core.buffer_ahead()
    }

    /// Takes effect from the next track resolved on.
    pub async fn set_buffer_ahead(&self, ahead: BufferAhead) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_buffer_ahead(ahead).await })
            .await
    }

    /// F-2. `Max` out of the box.
    pub fn quality(&self) -> Quality {
        self.core.quality()
    }

    /// Applies from the next stream resolve on.
    pub async fn set_quality(&self, quality: Quality) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_quality(quality).await })
            .await
    }

    /// D17/phase 22b. Off out of the box.
    pub fn audio_cache(&self) -> AudioCacheSettings {
        self.core.audio_cache()
    }

    /// Takes effect immediately: lowering the limit evicts straight away.
    pub async fn set_audio_cache(&self, settings: AudioCacheSettings) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_audio_cache(settings).await })
            .await
    }

    /// How much the local track cache currently holds, for the Storage row and
    /// Diagnostics. All zero for a fake core.
    pub fn audio_cache_usage(&self) -> AudioCacheUsage {
        self.core.audio_cache_usage()
    }

    /// Empties the local track cache. Tracks are cached again the next time they play
    /// through.
    pub async fn clear_audio_cache(&self) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.clear_audio_cache().await })
            .await
    }

    /// F-24. How long the next track overlaps the one playing, in seconds. Off (`0`)
    /// out of the box.
    pub fn crossfade_secs(&self) -> u8 {
        self.core.crossfade_secs()
    }

    /// Applies from the next track boundary on. Out-of-range values are clamped.
    pub async fn set_crossfade_secs(&self, secs: u8) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_crossfade_secs(secs).await })
            .await
    }

    /// F-24. Changes playback speed immediately; not persisted, so there is no getter —
    /// the current speed is in every [`PlayerSnapshot::speed`]. Out-of-range values are
    /// clamped.
    pub async fn set_speed(&self, speed: f32) -> Result<(), DunlinError> {
        let core = self.core.clone();
        self.runtime
            .run(async move { core.set_speed(speed).await })
            .await
    }

    // ---- labels and formatting (F-12/F-16) ----
    //
    // Pure functions of their argument — methods rather than free functions so a
    // `FakeCore` on the JVM side can answer them with no native library loaded, the same
    // as everything else `DunlinCore` exports.

    /// The stream-quality badge: AAC / AAC+ / FLAC / HI-RES, the same four words every
    /// shell shows.
    pub fn quality_label(&self, quality: Quality) -> String {
        quality.label().to_string()
    }

    /// The audio-cache settings page's chip text.
    pub fn audio_cache_limit_label(&self, limit: AudioCacheLimit) -> String {
        limit.label().to_string()
    }

    /// The read-ahead settings page's chip text.
    pub fn buffer_ahead_label(&self, ahead: BufferAhead) -> String {
        ahead.label().to_string()
    }

    /// The equalizer's band-kind segmented control text.
    pub fn band_kind_label(&self, kind: BandKind) -> String {
        kind.label().to_string()
    }

    /// Whether a band's `gain_db` means anything — a low/high-pass cutoff has no "how
    /// far up or down", only how sharp its knee is.
    pub fn band_kind_uses_gain(&self, kind: BandKind) -> bool {
        kind.uses_gain()
    }

    /// The equalizer preset picker's text.
    pub fn eq_preset_label(&self, preset: EqPreset) -> String {
        preset.label().to_string()
    }

    /// The output route's icon/text label.
    pub fn output_kind_label(&self, kind: OutputKind) -> String {
        kind.label().to_string()
    }

    /// "4:07", or "1:02:33" once there is an hour to carry — the one clock a track
    /// position or length is shown with everywhere.
    pub fn format_duration_secs(&self, seconds: u64) -> String {
        app_core::TrackDuration::from_secs(seconds).label()
    }

    /// "5 MB", "2.0 GB" — the Storage section's scale, shared so neither app can drift
    /// from the other's idea of "human readable".
    pub fn format_bytes(&self, bytes: u64) -> String {
        app_core::human_bytes(bytes)
    }
}
