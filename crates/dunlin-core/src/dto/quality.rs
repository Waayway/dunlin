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

impl Quality {
    /// The badge text, so every shell shows the same four words.
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "AAC",
            Self::High => "AAC+",
            Self::Lossless => "FLAC",
            Self::HiRes => "HI-RES",
        }
    }
}
