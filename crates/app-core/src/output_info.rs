use crate::output_key::OutputKey;
use crate::output_kind::OutputKind;

/// The output currently in use, as the host (desktop or Android) describes it: the
/// stable key resolution keys off, a human label for the settings page, and a kind for
/// its icon/text. Not persisted on its own — see [`crate::OutputEq`] for the shape that
/// is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputInfo {
    pub key: OutputKey,
    pub label: String,
    pub kind: OutputKind,
}

impl OutputInfo {
    pub fn new(key: OutputKey, label: impl Into<String>, kind: OutputKind) -> Self {
        Self {
            key,
            label: label.into(),
            kind,
        }
    }
}
