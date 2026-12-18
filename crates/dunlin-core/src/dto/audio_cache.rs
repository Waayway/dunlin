/// How much disk the local track cache (D17/phase 22b) may use, 1:1 with
/// [`app_core::AudioCacheLimit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioCacheLimit {
    OneGb,
    #[default]
    FiveGb,
    TenGb,
    TwentyGb,
}

impl From<app_core::AudioCacheLimit> for AudioCacheLimit {
    fn from(limit: app_core::AudioCacheLimit) -> Self {
        match limit {
            app_core::AudioCacheLimit::OneGb => Self::OneGb,
            app_core::AudioCacheLimit::FiveGb => Self::FiveGb,
            app_core::AudioCacheLimit::TenGb => Self::TenGb,
            app_core::AudioCacheLimit::TwentyGb => Self::TwentyGb,
        }
    }
}

impl From<AudioCacheLimit> for app_core::AudioCacheLimit {
    fn from(limit: AudioCacheLimit) -> Self {
        match limit {
            AudioCacheLimit::OneGb => Self::OneGb,
            AudioCacheLimit::FiveGb => Self::FiveGb,
            AudioCacheLimit::TenGb => Self::TenGb,
            AudioCacheLimit::TwentyGb => Self::TwentyGb,
        }
    }
}

/// The local track cache setting (D17/phase 22b), 1:1 with [`app_core::AudioCacheSettings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioCacheSettings {
    pub enabled: bool,
    pub limit: AudioCacheLimit,
}

impl From<app_core::AudioCacheSettings> for AudioCacheSettings {
    fn from(settings: app_core::AudioCacheSettings) -> Self {
        Self {
            enabled: settings.enabled,
            limit: settings.limit.into(),
        }
    }
}

impl From<AudioCacheSettings> for app_core::AudioCacheSettings {
    fn from(settings: AudioCacheSettings) -> Self {
        Self {
            enabled: settings.enabled,
            limit: settings.limit.into(),
        }
    }
}

/// How much the local track cache currently holds, for the Storage row and a diagnostics
/// screen — the counterpart to [`crate::dto::NetworkStats`]. All zero for a fake player,
/// which has no cache of its own. `entry_count` is widened from `usize` to `u64` because
/// that is what crosses FFI unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioCacheUsage {
    pub usage_bytes: u64,
    pub entry_count: u64,
    pub hits: u64,
    pub misses: u64,
}
