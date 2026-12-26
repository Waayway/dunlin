/// Stream quality, 1:1 with [`app_core::Quality`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quality {
    Normal,
    High,
    Lossless,
    HiRes,
}

impl From<app_core::Quality> for Quality {
    fn from(quality: app_core::Quality) -> Self {
        match quality {
            app_core::Quality::Normal => Self::Normal,
            app_core::Quality::High => Self::High,
            app_core::Quality::Lossless => Self::Lossless,
            app_core::Quality::HiRes => Self::HiRes,
        }
    }
}

/// The streaming-quality *preference* (F-2), reusing this DTO rather than exposing
/// [`app_core::QualityPreference`]'s own `Max`/`Low` names over the FFI: the two enums
/// name the same four tiers, and the phone already has a `Quality` setting (and its
/// Kotlin mapping) from the per-track badge.
impl From<app_core::QualityPreference> for Quality {
    fn from(preference: app_core::QualityPreference) -> Self {
        match preference {
            app_core::QualityPreference::Low => Self::Normal,
            app_core::QualityPreference::High => Self::High,
            app_core::QualityPreference::Lossless => Self::Lossless,
            app_core::QualityPreference::Max => Self::HiRes,
        }
    }
}

impl From<Quality> for app_core::Quality {
    fn from(quality: Quality) -> Self {
        match quality {
            Quality::Normal => Self::Normal,
            Quality::High => Self::High,
            Quality::Lossless => Self::Lossless,
            Quality::HiRes => Self::HiRes,
        }
    }
}

impl From<Quality> for app_core::QualityPreference {
    fn from(quality: Quality) -> Self {
        match quality {
            Quality::Normal => Self::Low,
            Quality::High => Self::High,
            Quality::Lossless => Self::Lossless,
            Quality::HiRes => Self::Max,
        }
    }
}

impl Quality {
    /// The badge text, through `app_core::Quality::badge_label()` (F-12) so every shell
    /// shows the same four words.
    pub fn label(self) -> &'static str {
        app_core::Quality::from(self).badge_label()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tier_s_label_is_app_core_s_own() {
        for quality in [
            Quality::Normal,
            Quality::High,
            Quality::Lossless,
            Quality::HiRes,
        ] {
            assert_eq!(
                quality.label(),
                app_core::Quality::from(quality).badge_label()
            );
        }
    }
}
