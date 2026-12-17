/// How far ahead of the speaker the current and next track are kept fetched
/// (D17/phase 22a), 1:1 with [`app_core::BufferAhead`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BufferAhead {
    Standard,
    #[default]
    Long,
}

impl From<app_core::BufferAhead> for BufferAhead {
    fn from(ahead: app_core::BufferAhead) -> Self {
        match ahead {
            app_core::BufferAhead::Standard => Self::Standard,
            app_core::BufferAhead::Long => Self::Long,
        }
    }
}

impl From<BufferAhead> for app_core::BufferAhead {
    fn from(ahead: BufferAhead) -> Self {
        match ahead {
            BufferAhead::Standard => Self::Standard,
            BufferAhead::Long => Self::Long,
        }
    }
}
