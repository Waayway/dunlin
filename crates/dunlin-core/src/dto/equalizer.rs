/// One point on the graphic equalizer, 1:1 with [`app_core::EqPoint`]/[`app_core::BandKind`]
/// flattened into plain fields so it crosses FFI unchanged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqPoint {
    pub kind: BandKind,
    pub frequency_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandKind {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

impl From<app_core::BandKind> for BandKind {
    fn from(kind: app_core::BandKind) -> Self {
        match kind {
            app_core::BandKind::Peak => Self::Peak,
            app_core::BandKind::LowShelf => Self::LowShelf,
            app_core::BandKind::HighShelf => Self::HighShelf,
            app_core::BandKind::LowPass => Self::LowPass,
            app_core::BandKind::HighPass => Self::HighPass,
        }
    }
}

impl From<BandKind> for app_core::BandKind {
    fn from(kind: BandKind) -> Self {
        match kind {
            BandKind::Peak => Self::Peak,
            BandKind::LowShelf => Self::LowShelf,
            BandKind::HighShelf => Self::HighShelf,
            BandKind::LowPass => Self::LowPass,
            BandKind::HighPass => Self::HighPass,
        }
    }
}

impl BandKind {
    /// The segmented control's label (F-16), through `app_core`'s own (which is
    /// `eq_design`'s own) `label()` so a shell cannot show a word the desktop does not.
    pub fn label(self) -> &'static str {
        app_core::BandKind::from(self).label()
    }

    /// Whether this kind's `gain_db` means anything — see `eq_design::BandKind::uses_gain`.
    pub fn uses_gain(self) -> bool {
        app_core::BandKind::from(self).uses_gain()
    }
}

impl From<app_core::EqPoint> for EqPoint {
    fn from(point: app_core::EqPoint) -> Self {
        Self {
            kind: point.kind.into(),
            frequency_hz: point.frequency_hz,
            gain_db: point.gain_db,
            q: point.q,
            enabled: point.enabled,
        }
    }
}

impl From<EqPoint> for app_core::EqPoint {
    /// Through [`app_core::EqPoint::new`], so a point a shell hands over is clamped into
    /// range the same as one dragged on the desktop graph.
    fn from(point: EqPoint) -> Self {
        Self::new(
            point.kind.into(),
            point.frequency_hz,
            point.gain_db,
            point.q,
            point.enabled,
        )
    }
}

/// 1:1 with [`app_core::EqPreset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    Flat,
    Bass,
    Vocal,
    Acoustic,
    Rock,
    Classical,
    Custom,
}

impl From<app_core::EqPreset> for EqPreset {
    fn from(preset: app_core::EqPreset) -> Self {
        match preset {
            app_core::EqPreset::Flat => Self::Flat,
            app_core::EqPreset::Bass => Self::Bass,
            app_core::EqPreset::Vocal => Self::Vocal,
            app_core::EqPreset::Acoustic => Self::Acoustic,
            app_core::EqPreset::Rock => Self::Rock,
            app_core::EqPreset::Classical => Self::Classical,
            app_core::EqPreset::Custom => Self::Custom,
        }
    }
}

impl From<EqPreset> for app_core::EqPreset {
    fn from(preset: EqPreset) -> Self {
        match preset {
            EqPreset::Flat => Self::Flat,
            EqPreset::Bass => Self::Bass,
            EqPreset::Vocal => Self::Vocal,
            EqPreset::Acoustic => Self::Acoustic,
            EqPreset::Rock => Self::Rock,
            EqPreset::Classical => Self::Classical,
            EqPreset::Custom => Self::Custom,
        }
    }
}

impl EqPreset {
    /// The preset picker's label (F-16), through `app_core`'s own `label()` so a shell
    /// cannot show a word the desktop does not.
    pub fn label(self) -> &'static str {
        app_core::EqPreset::from(self).label()
    }
}

/// One equalizer profile — either `Settings::equalizer` (the default) or one output's own
/// — 1:1 with [`app_core::EqualizerSettings`], with the custom curve flattened from
/// [`app_core::ParametricEq`] to a plain point list.
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerSettings {
    pub preset: EqPreset,
    pub custom_points: Vec<EqPoint>,
    pub preamp_db: f32,
    pub auto_headroom: bool,
}

impl From<app_core::EqualizerSettings> for EqualizerSettings {
    fn from(settings: app_core::EqualizerSettings) -> Self {
        Self {
            preset: settings.preset.into(),
            custom_points: settings.custom.points.into_iter().map(Into::into).collect(),
            preamp_db: settings.preamp_db,
            auto_headroom: settings.auto_headroom,
        }
    }
}

impl From<EqualizerSettings> for app_core::EqualizerSettings {
    fn from(settings: EqualizerSettings) -> Self {
        Self {
            preset: settings.preset.into(),
            custom: app_core::ParametricEq::new(
                settings
                    .custom_points
                    .into_iter()
                    .map(app_core::EqPoint::from),
            ),
            preamp_db: settings.preamp_db,
            auto_headroom: settings.auto_headroom,
        }
        .clamped()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_band_kind_s_label_and_uses_gain_are_app_core_s_own() {
        for kind in [
            BandKind::Peak,
            BandKind::LowShelf,
            BandKind::HighShelf,
            BandKind::LowPass,
            BandKind::HighPass,
        ] {
            let original = app_core::BandKind::from(kind);
            assert_eq!(kind.label(), original.label());
            assert_eq!(kind.uses_gain(), original.uses_gain());
        }
    }

    #[test]
    fn every_preset_s_label_is_app_core_s_own() {
        for preset in [
            EqPreset::Flat,
            EqPreset::Bass,
            EqPreset::Vocal,
            EqPreset::Acoustic,
            EqPreset::Rock,
            EqPreset::Classical,
            EqPreset::Custom,
        ] {
            assert_eq!(preset.label(), app_core::EqPreset::from(preset).label());
        }
    }

    #[test]
    fn a_point_round_trips_through_every_band_kind() {
        for kind in [
            app_core::BandKind::Peak,
            app_core::BandKind::LowShelf,
            app_core::BandKind::HighShelf,
            app_core::BandKind::LowPass,
            app_core::BandKind::HighPass,
        ] {
            let point = app_core::EqPoint::new(kind, 1_000.0, 3.0, 1.41, true);
            let dto: EqPoint = point.into();
            assert_eq!(app_core::EqPoint::from(dto), point);
        }
    }

    #[test]
    fn settings_round_trip_with_a_custom_curve() {
        let point = app_core::EqPoint::new(app_core::BandKind::Peak, 1_000.0, 6.0, 1.41, true);
        let settings = app_core::EqualizerSettings::flat()
            .with_point_updated(0, point)
            .with_preamp_db(-2.0)
            .with_auto_headroom(true);
        let dto: EqualizerSettings = settings.clone().into();
        assert_eq!(app_core::EqualizerSettings::from(dto), settings);
    }

    #[test]
    fn a_named_preset_round_trips_without_losing_the_drawn_curve_underneath_it() {
        let settings = app_core::EqualizerSettings::flat().with_preset(app_core::EqPreset::Rock);
        let dto: EqualizerSettings = settings.clone().into();
        assert_eq!(dto.preset, EqPreset::Rock);
        assert_eq!(app_core::EqualizerSettings::from(dto), settings);
    }
}
