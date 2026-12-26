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

impl BufferAhead {
    /// The settings page's chip text (F-16), through `app_core`'s own `label()` so a
    /// shell cannot show a word the desktop does not.
    pub fn label(self) -> &'static str {
        app_core::BufferAhead::from(self).label()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_s_label_is_app_core_s_own() {
        for ahead in [BufferAhead::Standard, BufferAhead::Long] {
            assert_eq!(ahead.label(), app_core::BufferAhead::from(ahead).label());
        }
    }
}
