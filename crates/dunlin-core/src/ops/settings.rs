use crate::Core;
use crate::dto::{AudioCacheSettings, BufferAhead, Quality};
use crate::error::FacadeError;

/// The settings that change what the backend returns. Deliberately a short list: the
/// facade exports the ones a *shell* needs to toggle, not the whole document (which
/// [`Core::settings`] hands over in one piece).
impl Core {
    /// Decision D4's toggle. Off out of the box.
    pub fn allow_ai_tracks(&self) -> bool {
        self.settings.current().allow_ai_tracks
    }

    /// Changing it re-filters home, radio and every playable list from the next call on:
    /// the new filter is pushed into `Services::filter`, which the catalog reads live, so
    /// nothing has to be reloaded for the change to take effect.
    pub async fn set_allow_ai_tracks(&self, allow: bool) -> Result<(), FacadeError> {
        self.settings.update(|settings| {
            settings.allow_ai_tracks = allow;
        });
        self.apply_filter();
        self.persist_settings()
    }

    /// D17/phase 22a. `Long` out of the box, on every platform — see
    /// `app_settings::migrate`'s v16 note for why an existing install is not an
    /// exception here.
    pub fn buffer_ahead(&self) -> BufferAhead {
        self.settings.current().buffer_ahead.into()
    }

    /// Takes effect from the next track resolved on: a track already spooling, or
    /// already not spooling, finishes exactly as it started (same as the desktop's
    /// `set_buffer_ahead` on `app_core::PlayerSettings`, which this just reaches).
    pub async fn set_buffer_ahead(&self, ahead: BufferAhead) -> Result<(), FacadeError> {
        let ahead: app_core::BufferAhead = ahead.into();
        self.settings.update(|settings| {
            settings.buffer_ahead = ahead;
        });
        self.services.player_settings.set_buffer_ahead(ahead);
        self.persist_settings()
    }

    /// Phase 25/D18. On out of the box, same as every platform: when the queue runs
    /// out (repeat off, nothing queued after the current track) it keeps playing
    /// recommendations seeded from it instead of stopping.
    pub fn autoplay(&self) -> bool {
        self.settings.current().autoplay
    }

    /// Takes effect from the next queue end on, same as the desktop's `set_autoplay`
    /// on `app_core::PlayerSettings`, which this just reaches.
    pub async fn set_autoplay(&self, enabled: bool) -> Result<(), FacadeError> {
        self.settings.update(|settings| {
            settings.autoplay = enabled;
        });
        self.services.player_settings.set_autoplay(enabled);
        self.persist_settings()
    }

    /// F-2. `Max` out of the box, same as every platform.
    pub fn quality(&self) -> Quality {
        self.settings.current().quality.into()
    }

    /// Applies from the next stream resolve on — the track already playing keeps the
    /// quality it was resolved at, same as the desktop's `set_quality_preference` on
    /// `app_core::PlayerSettings`, which this just reaches.
    pub async fn set_quality(&self, quality: Quality) -> Result<(), FacadeError> {
        let preference: app_core::QualityPreference = quality.into();
        self.settings.update(|settings| {
            settings.quality = preference;
        });
        self.services
            .player_settings
            .set_quality_preference(preference);
        self.persist_settings()
    }

    /// D17/phase 22b. Off out of the box, same as every platform.
    pub fn audio_cache(&self) -> AudioCacheSettings {
        self.settings.current().audio_cache.into()
    }

    /// Takes effect immediately: lowering the limit evicts straight away, and turning
    /// the cache off stops the cache-first lookup and any further promotion — it does
    /// not clear what is already on disk, see [`Core::clear_audio_cache`] for that.
    pub async fn set_audio_cache(&self, settings: AudioCacheSettings) -> Result<(), FacadeError> {
        let settings: app_core::AudioCacheSettings = settings.into();
        self.settings.update(|current| {
            current.audio_cache = settings;
        });
        self.services.player_settings.set_audio_cache(settings);
        self.persist_settings()
    }

    /// Empties the local track cache. Tracks are cached again the next time they play
    /// through.
    pub async fn clear_audio_cache(&self) -> Result<(), FacadeError> {
        self.services.player_settings.clear_audio_cache()?;
        Ok(())
    }

    /// F-24. How long the next track overlaps the one playing, in seconds. Off (`0`)
    /// out of the box.
    pub fn crossfade_secs(&self) -> u8 {
        self.settings.current().crossfade_secs.secs()
    }

    /// Applies from the next track boundary on — an overlap already running plays out
    /// as it started, same as the desktop's `set_crossfade` on `app_core::PlayerSettings`,
    /// which this just reaches. Out-of-range values are clamped rather than refused.
    pub async fn set_crossfade_secs(&self, secs: u8) -> Result<(), FacadeError> {
        let crossfade = app_core::CrossfadeSecs::new(secs);
        self.settings.update(|settings| {
            settings.crossfade_secs = crossfade;
        });
        self.services.player_settings.set_crossfade(crossfade)?;
        self.persist_settings()
    }

    /// Writes the settings through whatever store the host supplied. Separate from the
    /// setters because a shell that changes three things at once should write once.
    pub fn persist_settings(&self) -> Result<(), FacadeError> {
        self.settings.persist()?;
        Ok(())
    }
}
