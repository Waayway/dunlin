/// 1:1 with [`app_core::OutputKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Speaker,
    Wired,
    Bluetooth,
    Usb,
    Car,
    Other,
}

impl From<app_core::OutputKind> for OutputKind {
    fn from(kind: app_core::OutputKind) -> Self {
        match kind {
            app_core::OutputKind::Speaker => Self::Speaker,
            app_core::OutputKind::Wired => Self::Wired,
            app_core::OutputKind::Bluetooth => Self::Bluetooth,
            app_core::OutputKind::Usb => Self::Usb,
            app_core::OutputKind::Car => Self::Car,
            app_core::OutputKind::Other => Self::Other,
        }
    }
}

impl From<OutputKind> for app_core::OutputKind {
    fn from(kind: OutputKind) -> Self {
        match kind {
            OutputKind::Speaker => Self::Speaker,
            OutputKind::Wired => Self::Wired,
            OutputKind::Bluetooth => Self::Bluetooth,
            OutputKind::Usb => Self::Usb,
            OutputKind::Car => Self::Car,
            OutputKind::Other => Self::Other,
        }
    }
}

impl OutputKind {
    /// The icon/text label (F-16), through `app_core`'s own `label()` so a shell cannot
    /// show a word the desktop does not.
    pub fn label(self) -> &'static str {
        app_core::OutputKind::from(self).label()
    }
}

/// The output in use right now, as the host describes it — what a shell passes to
/// [`crate::Core::set_active_output`] and [`crate::Core::create_output_profile`], and
/// what [`crate::Core::player_state`]'s snapshot echoes back once the engine (or the
/// host itself) has said. 1:1 with [`app_core::OutputInfo`].
#[derive(Debug, Clone, PartialEq)]
pub struct OutputInfo {
    pub key: String,
    pub label: String,
    pub kind: OutputKind,
}

impl From<app_core::OutputInfo> for OutputInfo {
    fn from(info: app_core::OutputInfo) -> Self {
        Self {
            key: info.key.as_str().to_string(),
            label: info.label,
            kind: info.kind.into(),
        }
    }
}

impl From<OutputInfo> for app_core::OutputInfo {
    fn from(info: OutputInfo) -> Self {
        Self::new(
            app_core::OutputKey::new(info.key),
            info.label,
            info.kind.into(),
        )
    }
}

/// One output that has its own equalizer — a row of [`crate::Core::output_profiles`],
/// the list a shell's "outputs with their own EQ" screen draws from.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputProfile {
    pub key: String,
    pub label: String,
    pub kind: OutputKind,
    pub settings: super::EqualizerSettings,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_s_label_is_app_core_s_own() {
        for kind in [
            OutputKind::Speaker,
            OutputKind::Wired,
            OutputKind::Bluetooth,
            OutputKind::Usb,
            OutputKind::Car,
            OutputKind::Other,
        ] {
            assert_eq!(kind.label(), app_core::OutputKind::from(kind).label());
        }
    }

    #[test]
    fn output_info_round_trips() {
        let info = app_core::OutputInfo::new(
            app_core::OutputKey::new("car"),
            "My Car",
            app_core::OutputKind::Car,
        );
        let dto: OutputInfo = info.clone().into();
        assert_eq!(app_core::OutputInfo::from(dto), info);
    }

    #[test]
    fn every_kind_round_trips() {
        for kind in [
            app_core::OutputKind::Speaker,
            app_core::OutputKind::Wired,
            app_core::OutputKind::Bluetooth,
            app_core::OutputKind::Usb,
            app_core::OutputKind::Car,
            app_core::OutputKind::Other,
        ] {
            let dto: OutputKind = kind.into();
            assert_eq!(app_core::OutputKind::from(dto), kind);
        }
    }
}
