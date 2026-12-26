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

impl AudioCacheLimit {
    /// The settings page's chip text (F-16), through `app_core`'s own `label()` so a
    /// shell cannot show a word the desktop does not.
    pub fn label(self) -> &'static str {
        app_core::AudioCacheLimit::from(self).label()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_limit_s_label_is_app_core_s_own() {
        for limit in [
            AudioCacheLimit::OneGb,
            AudioCacheLimit::FiveGb,
            AudioCacheLimit::TenGb,
            AudioCacheLimit::TwentyGb,
        ] {
            assert_eq!(
                limit.label(),
                app_core::AudioCacheLimit::from(limit).label()
            );
        }
    }
}
